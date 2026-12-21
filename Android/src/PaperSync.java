package app.folioquest.reader;

import android.content.SharedPreferences;
import android.graphics.pdf.PdfRenderer;
import android.os.Handler;
import android.os.Looper;
import java.io.*;
import java.security.*;
import java.util.*;
import java.util.concurrent.*;
import org.json.*;

/** One foreground poller, one transfer at a time. Screen changes never wait on a transfer. */
final class PaperSync {
    private final Reader r;
    private final Handler ui=new Handler(Looper.getMainLooper());
    private final ExecutorService worker=Executors.newSingleThreadExecutor();
    private final Runnable scheduled=this::start;
    private boolean active,running,again;
    private volatile boolean closed;
    private String rendered="";

    PaperSync(Reader reader){r=reader;}

    void resume(){active=true;request();}
    void pause(){
        active=false;
        ui.removeCallbacks(scheduled);
        if(!running)start();
    }
    void close(){closed=true;ui.removeCallbacks(scheduled);worker.shutdownNow();}
    void request(){
        if(!active||closed)return;
        ui.removeCallbacks(scheduled);
        ui.postDelayed(scheduled,700);
    }
    // Read the PC bookmark before the first paint can publish Android's default location.
    SyncState initial(Library pc,String key,String id,PdfRenderer pdf){
        if(r.prefs.contains(key+"page"))return null;
        try{
            JSONObject remote=pc.sync(id,new SyncState(key,null,null).json());
            if(remote.getJSONObject("progress").getLong("at")<=0)return null;
            int page=remote.getJSONObject("progress").getInt("page");
            if(page<0||page>=pdf.getPageCount())return null;
            return new SyncState(key,remote,n->{
                if(n!=page)return Collections.emptyList();
                try(PdfRenderer.Page p=pdf.openPage(n)){
                    return Passages.parsePage(PageQuality.extract(p),n+1);
                }
            });
        }catch(IOException|JSONException|RuntimeException unavailable){return null;}
    }
    void opened(Library pc,String key,String id,SyncState initial){
        SharedPreferences.Editor e=r.prefs.edit().putString(key+"pcPaper",id).putString(key+"origin",pc.pairingId())
            .remove(key+"removed").remove(key+"seen");
        if(initial!=null&&!r.prefs.contains(key+"page"))
            e.putInt(key+"page",initial.page()).putInt(key+"pos",initial.pos());
        if(!r.prefs.contains(key+"sync"))e.putBoolean(key+"firstSync",true);
        e.apply();
        request();
    }
    void edited(String key){
        if(!r.prefs.contains(key+"pcPaper"))return;
        r.prefs.edit().putLong(key+"changed",System.currentTimeMillis()).apply();
        request();
    }
    void position(){
        String key=r.key;
        int pos=r.passages.isEmpty()?-2:r.pos;
        String stamp=key+"/"+r.page+"/"+pos;
        // Passive repaints must not undo an incoming position saved for next resume.
        if(stamp.equals(rendered)&&r.prefs.contains(key+"pcPaper")&&
            (r.page!=r.prefs.getInt(key+"page",0)||pos!=r.prefs.getInt(key+"pos",-2)))return;
        boolean moved=!stamp.equals(rendered);
        rendered=stamp;
        SharedPreferences.Editor edit=r.prefs.edit().putInt(key+"page",r.page)
            .putInt(key+"count",r.count).putInt(key+"pos",pos)
            .putBoolean(key+"source",r.source).putInt(key+"part",r.part);
        if(moved&&r.prefs.contains(key+"pcPaper")){
            edit.putString(key+"syncText",pos<0?"":r.passages.get(pos))
                .putLong(key+"changed",r.prefs.getBoolean(key+"firstSync",false)?1:System.currentTimeMillis())
                .remove(key+"firstSync");
            request();
        }
        edit.apply();
    }
    private void start(){
        if(closed||!r.prefs.contains("pair"))return;
        if(running){again=true;return;}
        Library pc;
        try{pc=r.paired();}catch(IOException bad){return;}
        running=true;
        worker.execute(()->{
            try{refresh(pc);}
            catch(Exception unavailable){/* Paused, offline or old bridge. Local changes stay pending. */}
            finally{ui.post(()->{
                running=false;
                if(active&&!closed){
                    ui.removeCallbacks(scheduled);
                    ui.postDelayed(scheduled,again?700:15000);
                }
                again=false;
            });}
        });
    }
    private boolean current(Library pc){
        if(closed||!r.prefs.contains("pair"))return false;
        try{return pc.pairingId().equals(r.paired().pairingId());}
        catch(IOException e){return false;}
    }
    private void refresh(Library pc)throws Exception{
        JSONObject index=pc.syncIndex();
        String library=index.getString("library");
        if(!library.matches("[0-9a-f]{64}")||!current(pc))return;
        SharedPreferences prefs=r.prefs;
        Map<String,JSONObject> papers=new HashMap<>();
        JSONArray entries=index.getJSONArray("papers");
        for(int i=0;i<entries.length();i++){
            JSONObject item=entries.getJSONObject(i);
            String key=item.getString("key");
            if(RecentPapers.valid(key)&&item.getString("id").matches("[a-f0-9]{64}"))papers.put(key,item);
        }
        RecentPapers history=r.history();
        long used=0;
        for(String key:history.keys){
            used+=history.pdf(key).length();
            String id=prefs.getString(key+"pcPaper","");
            if(id.isEmpty()||prefs.getBoolean(key+"removed",false))continue;
            if(!library.equals(prefs.getString(key+"library",""))&&
                    !pc.pairingId().equals(prefs.getString(key+"origin","")))continue;
            JSONObject entry=papers.remove(key);
            long updated=entry==null?0:entry.getLong("updated");
            if(prefs.getLong(key+"seen",-1)>=updated&&!prefs.contains(key+"changed"))continue;
            if(!current(pc))return;
            try{
                exchange(pc,library,key,entry==null?id:entry.getString("id"),updated,history.pdf(key),null);
            }catch(IOException|JSONException|RuntimeException failure){/* Retry this paper independently. */}
        }
        // Respect explicit removal, the reader's cache cap and existing phone-only files.
        List<JSONObject> sorted=new ArrayList<>(papers.values());
        sorted.sort((a,b)->Long.compare(b.optLong("updated"),a.optLong("updated")));
        int slots=RecentPapers.LIMIT-history.keys.size();
        for(JSONObject item:sorted){
            if(slots<=0||used>=RecentPapers.MAX_BYTES||!current(pc))return;
            String key=item.getString("key"),id=item.getString("id");
            if(history.pdf(key).exists()||prefs.getBoolean(key+"removed",false))continue;
            // An evicted phone import can still have private notes. Only an explicit library
            // open can associate those with this PC for the first time.
            if(prefs.contains(key+"page")&&!library.equals(prefs.getString(key+"library","")))continue;
            File tmp=File.createTempFile("sync",".tmp",r.getFilesDir());
            try{
                MessageDigest hash=MessageDigest.getInstance("SHA-256");
                try(OutputStream out=new DigestOutputStream(new FileOutputStream(tmp),hash)){pc.pdf(id,out);}
                if(!key.equals(Base64.getUrlEncoder().withoutPadding().encodeToString(hash.digest())))continue;
                if(used+tmp.length()>RecentPapers.MAX_BYTES)continue;
                used+=tmp.length();slots--;
                exchange(pc,library,key,id,item.getLong("updated"),tmp,item.getString("title"));
                tmp=null;
            }catch(IOException|JSONException|RuntimeException failure){/* Try again later. */}
            finally{if(tmp!=null)tmp.delete();}
        }
    }
    private void exchange(Library pc,String library,String key,String id,long updated,File file,String title)throws Exception{
        SharedPreferences prefs=r.prefs;
        long changed=prefs.getLong(key+"changed",0);
        String saved=prefs.getString(key+"sync",null);
        try(PdfRenderer pdf=r.renderer(file)){
            int total=pdf.getPageCount();
            if(total<1)throw new IOException("Empty PDF.");
            Map<Integer,List<String>> cache=new HashMap<>();
            SyncState state=new SyncState(key,saved==null?null:new JSONObject(saved),page->{
                if(page<0||page>=total)return Collections.emptyList();
                if(!cache.containsKey(page)){
                    try(PdfRenderer.Page p=pdf.openPage(page)){
                        cache.put(page,Passages.parsePage(PageQuality.extract(p),page+1));
                    }
                }
                return cache.get(page);
            });
            JSONObject out=state.capture(changed,prefs.getInt(key+"page",-1),
                prefs.getInt(key+"pos",0),prefs.getString(key+"syncText",null),
                prefs.getString(key+"annotations","[]"),prefs.getString(key+"learned","[]"));
            if(!current(pc)||changed!=prefs.getLong(key+"changed",0))throw new IOException("Sync superseded.");
            // Keep newly assigned IDs if a local edit or lost reply interrupts this exchange.
            if(title==null)prefs.edit().putString(key+"sync",out.toString()).apply();
            JSONObject response=pc.sync(id,out);
            if(!key.equals(response.getString("key")))throw new IOException("PDF changed.");
            state.merge(response);
            String snapshot=state.json().toString(),annotations=state.annotations(),learned=state.learned();
            int page=state.page(),pos=state.pos();
            ui.post(()->{
                boolean fresh=title!=null;
                try{
                    if(!current(pc)||prefs.getBoolean(key+"removed",false)||
                            changed!=prefs.getLong(key+"changed",0))return;
                    SharedPreferences.Editor e=prefs.edit();
                    if(fresh){
                        RecentPapers h=r.history();
                        if(h.pdf(key).exists()||h.keys.size()>=RecentPapers.LIMIT)return;
                        long bytes=file.length();
                        for(String k:h.keys)bytes+=h.pdf(k).length();
                        if(bytes>RecentPapers.MAX_BYTES||!file.renameTo(h.pdf(key)))return;
                        h.keys.add(key);
                        e.putString(key+"title",title).putString("recent",h.order()).putInt(key+"count",total);
                        if(h.keys.size()==1)e.putString("key",key).putString("title",title);
                    }else if(!file.exists())return;
                    boolean marks=!annotations.equals(prefs.getString(key+"annotations","[]"))||
                        !learned.equals(prefs.getString(key+"learned","[]"));
                    boolean move=page>=0&&page<total&&(page!=prefs.getInt(key+"page",-1)||
                        pos!=Math.max(0,prefs.getInt(key+"pos",0)));
                    if(move)e.putInt(key+"page",page).putInt(key+"pos",pos)
                        .putInt(key+"part",-1).putBoolean(key+"source",false).remove(key+"syncText");
                    e.putString(key+"annotations",annotations).putString(key+"learned",learned)
                        .putString(key+"sync",snapshot).putString(key+"library",library)
                        .putString(key+"pcPaper",id).putLong(key+"seen",updated).remove(key+"changed").apply();
                    if(marks)r.remoteMarks(key);
                    if((fresh||move)&&"home".equals(r.screen))r.home();
                }finally{if(fresh)file.delete();}
            });
        }
    }
}
