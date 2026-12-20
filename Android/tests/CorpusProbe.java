package app.folioquest.reader;

import android.app.*;
import android.os.*;
import android.content.Intent;
import android.graphics.*;
import android.graphics.pdf.PdfRenderer;
import android.widget.TextView;
import java.io.*;
import java.nio.charset.StandardCharsets;
import java.util.*;
import java.util.regex.*;
import java.security.MessageDigest;
import org.json.*;

/** Offline corpus probe in a separate APK. Reports only IDs, counts, and error categories. */
public final class CorpusProbe extends Activity {
    // The reader exposes only the first reference per passage. Reuse its
    // exact pattern in the probe so every subsequent label is checked too.
    private static Pattern references(){
        try{
            java.lang.reflect.Field field=Figures.class.getDeclaredField("REFERENCE");
            field.setAccessible(true);
            return (Pattern)field.get(null);
        }catch(ReflectiveOperationException e){throw new IllegalStateException(e);}
    }
    private static final Pattern REFERENCE=references();
    private static String digest(File file)throws Exception{
        MessageDigest sha=MessageDigest.getInstance("SHA-256");
        byte[] chunk=new byte[65536];
        try(InputStream input=new FileInputStream(file)){
            for(int n;(n=input.read(chunk))!=-1;)sha.update(chunk,0,n);
        }
        StringBuilder hex=new StringBuilder();
        for(byte b:sha.digest())hex.append(String.format(Locale.ROOT,"%02x",b&255));
        return hex.toString();
    }
    private static boolean blank(Bitmap bitmap,Rect clip,int[] pixels){
        bitmap.getPixels(pixels,0,clip.width(),0,0,clip.width(),clip.height());
        for(int i=0;i<clip.width()*clip.height();i++){
            int rgb=pixels[i];
            if(Color.red(rgb)<235||Color.green(rgb)<235||Color.blue(rgb)<235)return false;
        }
        return true;
    }
    private static void labels(Set<String> targets,CharSequence text){
        Matcher match=REFERENCE.matcher(text);
        while(match.find())targets.add(Figures.label(match));
    }
    @Override protected void onCreate(Bundle state){
        super.onCreate(state);
        TextView status=new TextView(this);
        status.setGravity(android.view.Gravity.CENTER);
        status.setText("FolioQuest · Offline PDF checks");
        setContentView(status);
        getWindow().addFlags(android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        startService(new Intent(this,Second.class));
        startService(new Intent(this,Third.class));
        new Thread(()->worker(getFilesDir()),"PDF-1").start();
    }
    public static class Second extends Service {
        @Override public void onCreate(){
            super.onCreate();new Thread(()->worker(getFilesDir()),"PDF-worker").start();
        }
        @Override public int onStartCommand(Intent intent,int flags,int startId){return START_STICKY;}
        @Override public IBinder onBind(Intent intent){return null;}
    }
    public static final class Third extends Second {}

    private static void worker(File dir){
        while(true){
            File[] jobs=dir.listFiles((folder,name)->name.endsWith(".ready"));
            if(jobs==null||jobs.length==0){SystemClock.sleep(120);continue;}
            Arrays.sort(jobs);
            for(File job:jobs){
                String id=job.getName().split("[.]")[0];
                File lock=new File(dir,id+".busy");
                if(!job.renameTo(lock))continue;
                File pdf=new File(dir,id+".pdf");
                File temp=new File(dir,id+".tmp");
                try{
                    JSONObject result=check(pdf,Integer.parseInt(id));
                    try(FileOutputStream out=new FileOutputStream(temp)){
                        out.write((result.toString()+"\n").getBytes(StandardCharsets.UTF_8));
                    }
                    pdf.delete();
                    if(temp.renameTo(new File(dir,id+".json")))lock.delete();
                }catch(Exception ignored){ /* Host retries jobs without a completed record. */ }
            }
        }
    }
    private static void error(JSONArray errors,int page,String stage,Exception e)throws JSONException{
        errors.put(new JSONObject().put("page",page).put("stage",stage).put("type",e.getClass().getSimpleName()));
    }
    static JSONObject check(File file,int id)throws JSONException{
        long start=SystemClock.elapsedRealtime();
        JSONArray errors=new JSONArray();
        JSONArray damaged=new JSONArray(),quality=new JSONArray(),blankPages=new JSONArray(),nonspace=new JSONArray(),pageFigures=new JSONArray();
        String hash="";
        int labelsChecked=0,labelsWithCaption=0,labelsWithDescription=0;
        int pages=0,rendered=0,extracted=0,parsed=0,empty=0,characters=0,passages=0,links=0,figures=0,captions=0,descriptions=0;
        int side=224;
        Bitmap bitmap=Bitmap.createBitmap(side,side,Bitmap.Config.ARGB_8888);
        int[] pixels=new int[side*side];
        Rect clip=new Rect();
        Matrix transform=new Matrix();
        try(ParcelFileDescriptor fd=ParcelFileDescriptor.open(file,ParcelFileDescriptor.MODE_READ_ONLY);
            PdfRenderer renderer=new PdfRenderer(fd)){
            hash=digest(file);
            pages=renderer.getPageCount();
            for(int i=0;i<pages;i++){
                nonspace.put(JSONObject.NULL);quality.put(JSONObject.NULL);
                try(PdfRenderer.Page page=renderer.openPage(i)){
                    try{
                        int w=page.getWidth(),h=page.getHeight();
                        if(w<=0||h<=0)throw new IllegalArgumentException();
                        float scale=side/(float)Math.max(w,h);
                        transform.setScale(scale,scale);
                        clip.set(0,0,Math.max(1,Math.round(w*scale)),Math.max(1,Math.round(h*scale)));
                        bitmap.eraseColor(Color.WHITE);
                        page.render(bitmap,clip,transform,PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY);
                        if(blank(bitmap,clip,pixels))blankPages.put(i+1);
                        rendered++;
                    }catch(Exception e){error(errors,i+1,"render",e);}
                    StringBuilder raw=new StringBuilder();
                    try{
                        raw.append(PageQuality.extract(page));
                        int chars=0;
                        for(int j=0;j<raw.length();){
                            int cp=raw.codePointAt(j);j+=Character.charCount(cp);
                            if(!Character.isWhitespace(cp)&&!Character.isSpaceChar(cp))chars++;
                        }
                        nonspace.put(i,chars);
                        characters+=raw.length();extracted++;
                    }catch(Exception e){error(errors,i+1,"extract",e);continue;}
                    List<String> parts;
                    try{
                        parts=Passages.parsePage(raw.toString(),i+1);
                        if(parts.isEmpty())empty++;
                        for(String part:parts)if(Passages.needsOriginal(part)){damaged.put(i+1);break;}
                        quality.put(i,(parts.isEmpty()?PageQuality.ORIGINAL:PageQuality.inspect(page,raw)).name());
                        passages+=parts.size();parsed++;
                    }catch(Exception e){error(errors,i+1,"parse",e);continue;}
                    try{
                        Set<String> targets=new TreeSet<>(String.CASE_INSENSITIVE_ORDER);
                        labels(targets,raw);
                        for(String part:parts){
                            if(part.trim().isEmpty())throw new IllegalStateException();
                            if(Figures.link(part)!=null){links++;labels(targets,part);}
                        }
                        if(!targets.isEmpty()){
                            int caption=0,description=0;
                            String pageText=raw.toString();
                            for(String target:targets){
                                Figures item=new Figures(target,i);
                                item.inspect(i,pageText);labelsChecked++;
                                if(!item.caption.isEmpty())caption++;
                                if(!item.description.isEmpty())description++;
                            }
                            figures++;
                            if(caption>0)captions++;
                            if(description>0)descriptions++;
                            labelsWithCaption+=caption;labelsWithDescription+=description;
                            pageFigures.put(new JSONArray().put(i+1).put(targets.size()).put(caption).put(description));
                        }
                    }catch(Exception e){error(errors,i+1,"figures",e);}
                }catch(Exception e){error(errors,i+1,"page",e);}
            }
        }catch(Exception e){error(errors,0,"document",e);}
        finally{bitmap.recycle();}
        return new JSONObject().put("id",id).put("pages",pages).put("rendered",rendered)
            .put("sha256",hash).put("blankPages",blankPages).put("nonspace",nonspace).put("quality",quality).put("damaged",damaged)
            .put("labelsChecked",labelsChecked).put("labelsWithCaption",labelsWithCaption)
            .put("labelsWithDescription",labelsWithDescription).put("pageFigures",pageFigures)
            .put("extracted",extracted).put("parsed",parsed).put("empty",empty).put("characters",characters)
            .put("passages",passages).put("links",links).put("figurePages",figures)
            .put("captionPages",captions).put("descriptionPages",descriptions)
            .put("errors",errors).put("ms",SystemClock.elapsedRealtime()-start);
    }
}
