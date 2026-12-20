package app.folioquest.reader;
import android.app.*;
import android.view.*;
import android.graphics.*;
import android.widget.*;
import java.io.*;
import java.util.*;
import android.os.*;
import java.util.function.BooleanSupplier;

// Bundled only in the QA application with a separate application ID.
public class MatrixReader extends Reader {
    static final boolean COUNTERS_ONLY=false;
    final Handler main=new Handler(Looper.getMainLooper());
    final ArrayDeque<Runnable> jobs=new ArrayDeque<>();
    File evidence;
    StringBuilder log=new StringBuilder();
    void later(){if(!jobs.isEmpty())main.postDelayed(jobs.removeFirst(),160);}
    void job(Runnable action){jobs.add(()->{action.run();later();});}
    void waitUntil(BooleanSupplier condition){
        jobs.add(new Runnable(){int tries;
            public void run(){
                if(condition.getAsBoolean()){later();return;}
                if(++tries>50){log.append("TIMEOUT\n");later();return;}
                main.postDelayed(this,80);
            }});
    }
    View find(View v,String desc){
        if(desc.equals(v.getContentDescription()))return v;
        if(v instanceof ViewGroup){
            ViewGroup group=(ViewGroup)v;
            for(int i=0;i<group.getChildCount();i++){
                View match=find(group.getChildAt(i),desc);
                if(match!=null)return match;
            }
        }
        return null;
    }
    void tap(String name){
        job(()->{
            View button=find(menuWindow!=null&&menuWindow.isShowing()?menuWindow.getWindow().getDecorView():root,name);
            if(button==null){log.append("MISSING "+name+"\n");return;}
            button.performClick();
        });
    }
    TextView selectedBody(View view){
        if(view instanceof TextView&&((TextView)view).isTextSelectable())return (TextView)view;
        if(view instanceof ViewGroup){
            ViewGroup group=(ViewGroup)view;
            for(int i=0;i<group.getChildCount();i++){
                TextView result=selectedBody(group.getChildAt(i));
                if(result!=null)return result;
            }
        }
        return null;
    }
    void checkPassageMotion(){
        int initial=pos;
        View nav=find(root,"Next"),viewport=root.getChildAt(1);
        TextView before=selectedBody(root);
        android.text.Selection.setSelection((android.text.Spannable)before.getText(),0,1);
        for(int i=0;i<5;i++){move(1);move(-1);}
        TextView body=selectedBody(root);
        boolean motion=android.animation.ValueAnimator.areAnimatorsEnabled();
        if(nav!=find(root,"Next")||viewport!=root.getChildAt(1)||pos!=initial||body!=before||body.hasSelection()||
            !passages.get(initial).contentEquals(body.getText())||body.getCustomSelectionActionModeCallback()==null||
            (motion?body.getAlpha()>=1f:body.getAlpha()!=1f))
            log.append("MISSING passage motion or selected text after rapid moves\n");
        else log.append("Rapid passage changes: shell retained, initial alpha="+body.getAlpha()+"\n");
    }
    void mouse(View view,int action,float x,float wheel,long down){
        MotionEvent.PointerProperties pointer=new MotionEvent.PointerProperties();
        pointer.toolType=MotionEvent.TOOL_TYPE_MOUSE;pointer.id=0;
        MotionEvent.PointerCoords pos=new MotionEvent.PointerCoords();
        pos.x=x;pos.y=view.getHeight()/2f;pos.setAxisValue(MotionEvent.AXIS_VSCROLL,wheel);
        int buttons=action==MotionEvent.ACTION_DOWN||action==MotionEvent.ACTION_MOVE?MotionEvent.BUTTON_PRIMARY:0;
        MotionEvent e=MotionEvent.obtain(down,SystemClock.uptimeMillis(),action,1,
            new MotionEvent.PointerProperties[]{pointer},new MotionEvent.PointerCoords[]{pos},
            0,buttons,1,1,0,0,InputDevice.SOURCE_MOUSE,0);
        if(action==MotionEvent.ACTION_SCROLL)view.dispatchGenericMotionEvent(e);
        else view.dispatchTouchEvent(e);
        e.recycle();
    }
    void testMouse(){
        Lightbox.Page p=(Lightbox.Page)find(menuWindow.getWindow().getDecorView(),"Original page. Tap to zoom or pinch and drag.");
        long now=SystemClock.uptimeMillis();
        float x=p.getWidth()*.4f;
        mouse(p,MotionEvent.ACTION_SCROLL,x,3,now);
        float before=p.dx;
        mouse(p,MotionEvent.ACTION_DOWN,x,0,now);
        mouse(p,MotionEvent.ACTION_MOVE,x-180,0,now);
        mouse(p,MotionEvent.ACTION_UP,x-180,0,now);
        log.append("Mouse zoom="+p.scale+" offset before="+before+" after="+p.dx+"\n");
        if(p.scale<=1||before<=0||p.dx>=before)log.append("MISSING mouse zoom/pan\n");
    }
    void shot(String name){
        waitUntil(()->screen.equals("read")||screen.equals("recall")||screen.equals("guide")&&find(root,"Tap to zoom the original page")!=null);
        job(()->{
            boolean menu=menuWindow!=null&&menuWindow.isShowing();
            View v=menu?menuWindow.getWindow().getDecorView():root;
            int w=360,h=Math.round(v.getHeight()*360f/v.getWidth());
            Bitmap capture=Bitmap.createBitmap(w,h,Bitmap.Config.ARGB_8888);
            Canvas c=new Canvas(capture);c.scale(w/(float)v.getWidth(),h/(float)v.getHeight());v.draw(c);
            try(FileOutputStream out=new FileOutputStream(new File(evidence,name+".png"))){
                capture.compress(Bitmap.CompressFormat.PNG,100,out);
            }catch(Exception e){throw new RuntimeException(e);}
            log.append(name+" "+page+"/"+count+" pos="+pos+" font="+size+" source="+source+" parts="+part);
            if(!passages.isEmpty())log.append(" "+passages.get(pos).substring(0,Math.min(80,passages.get(pos).length())));
            log.append("\n");
        });
    }
    @Override public void onCreate(Bundle saved){
        super.onCreate(saved);
        evidence=new File(getFilesDir(),"evidence");evidence.mkdirs();
        prefs.edit().clear().apply();
        job(()->{
            passages=Collections.emptyList();start("read","FolioQuest");
            LinearLayout box=area();
            for(int width:new int[]{230,310}){
                LinearLayout sample=stack(12);sample.setBackground(shape(palette.tint,20));
                sample.addView(metadata("Page 123 of 456 · Passage 12 of 18",palette.accent));
                sample.addView(metadata("Page 3 of 4 · Part 2 of 3",palette.accent));
                sample.addView(metadata("Step 2 of 6",palette.accent));
                LinearLayout.LayoutParams lp=new LinearLayout.LayoutParams(dp(width),WRAP);
                lp.gravity=Gravity.CENTER_HORIZONTAL;lp.topMargin=dp(12);box.addView(sample,lp);
            }
        });
        shot("counters");
        try{
            for(String item:getAssets().list("samples")){
                if(COUNTERS_ONLY)break;
                String name=item.substring(0,2);
                job(()->{
                    try{
                        File f=new File(getFilesDir(),name+".pdf");
                        try(InputStream in=getAssets().open("samples/"+item); OutputStream out=new FileOutputStream(f)){Library.copy(in,out,100000000);}
                        prefs.edit().putString("key",name).putString("title",item).putInt("size",22).apply();
                        size=22;resumePaper();
                    }catch(Exception e){throw new RuntimeException(e);}
                });
                waitUntil(()->screen.equals("read"));
                if(name.equals("02"))job(()->log.append("Columns "+passages+"\n"));
                job(()->{
                    String token=name.equals("03")?"sqrt":name.equals("06")?"doi.org":name.equals("07")?"steepest":name.equals("02")?"LeftBeta":null;
                    if(token!=null)for(int j=0;j<passages.size();j++)if(passages.get(j).contains(token)){pos=j;break;}
                    if(name.equals("04"))source=true;
                    read();
                });
                shot(name+"-22");
                for(int sp:new int[]{16,36}){
                    job(()->{size=sp;read();});
                    shot(name+"-"+sp);
                }
                if(name.equals("01")){
                    job(()->{size=22;read();});
                    job(this::checkPassageMotion);
                    waitUntil(()->selectedBody(root)!=null&&selectedBody(root).getAlpha()==1f);
                    job(()->{
                        prefs.edit().putString("askBase","https://example.invalid/v1").putString("askModel","offline-test").apply();
                        Ask.forSelection(this,"pedaling rhythm").show();
                    });
                    shot("selection-only");
                    job(()->{
                        View view=find(menuWindow.getWindow().getDecorView(),"Question (optional)");
                        if(view instanceof EditText)((EditText)view).setText("How is rhythm measured?");
                        else log.append("MISSING selection question\n");
                    });
                    tap("Options");tap("Context");shot("selection-scopes");tap("Full passage");shot("selection-context");
                    job(()->{
                        View view=find(menuWindow.getWindow().getDecorView(),"Question (optional)");
                        if(!(view instanceof EditText)||!"How is rhythm measured?".contentEquals(((EditText)view).getText()))
                            log.append("MISSING retained selection question\n");
                        menuWindow.dismiss();
                        prefs.edit().remove("askModel").remove("askBase").apply();
                    });
                    for(Palette p:Palette.ALL){
                        tap("More");tap("Reading settings");tap("Theme");
                        if(p==Palette.ALL[0])shot("theme-picker");
                        tap(p.name);shot("theme-"+p.name.replace(' ','-'));
                        if(p.name.startsWith("High Contrast")){
                            tap("More");tap("Recall this passage");shot("field-"+p.name.replace(' ','-'));tap("Return to passage");
                        }
                        job(()->{
                            if(palette!=p||!p.name.equals(prefs.getString("theme","")))log.append("MISSING theme "+p.name+"\n");
                        });
                    }
                    tap("More");tap("Explain");tap("Options");shot("dark-options");tap("Model");shot("dark-model");
                    job(()->menuWindow.dismiss());
                    tap("More");tap("Reading settings");tap("Theme");tap("Paper");
                    tap("More");tap("Explain");shot("explain");tap("Options");shot("options");
                    tap("Question");shot("question");tap("Back to options");tap("What do you need?");shot("tasks");
                    tap("Game example");shot("example");tap("Options");tap("Context");shot("context");
                    tap("This passage");tap("Options");tap("Model");shot("model");
                    job(()->menuWindow.dismiss());
                    tap("More");tap("Recall this passage");shot("recall");
                    job(()->{View a=find(root,"Your answer");if(a instanceof EditText)((EditText)a).setText("Can we predict absorption using cadence?");});
                    tap("Compare with passage");shot("comparison");tap("Return to passage");
                    tap("More");tap("Reading settings");shot("font");tap("Google Sans");
                    tap("More");shot("menu");tap("Page and paper");shot("page-tools");tap("Original page");shot("source");
                    job(()->{if(count>1)move(1);});shot("source-next");
                    job(()->{if(page>0)move(-1);});shot("source-back");
                    tap("More");tap("Read passage");tap("More");tap("Break it down");shot("part");
                    job(this::resumePaper);shot("part-resume");
                    tap("More");tap("Full passage");tap("Next");shot("next");job(this::resumePaper);shot("resume");tap("Back");shot("back");
                }
                if(name.equals("06")){
                    job(()->((ScrollView)root.getChildAt(1)).scrollTo(0,100000));shot("scrolled");
                }
                if(name.equals("05")){
                    tap("Tap to zoom the original page");shot("lightbox");tap("Zoom in");shot("zoom");
                    tap("Zoom out");tap("Fit page");shot("fitted");job(this::testMouse);shot("mouse");
                    tap("Close viewer");shot("closed");
                }
                if(name.equals("04")){
                    job(()->log.append("Figures "+passages+"\n"));
                    for(String label:new String[]{"Figure 1","Table 1"}){
                        String id=label.startsWith("Table")?"table":"diagram";
                        job(()->{
                            size=22;source=false;
                            for(int j=0;j<passages.size();j++)if(label.equals(Figures.link(passages.get(j)))){pos=j;break;}
                            read();
                        });
                        shot(id+"-link");tap("View "+label);shot(id);
                        tap("Tap to zoom the original page");shot(id+"-viewer");tap("Zoom in");shot(id+"-zoom");
                        tap("Close viewer");shot(id+"-closed");tap("Return to passage");shot(id+"-return");
                    }
                }
                if(name.equals("08")){
                    tap("Next");shot("text");job(()->{pos=passages.size()-1;read();});tap("Next");shot("scan");tap("Back");shot("previous");
                }
            }
        }catch(Exception ex){throw new RuntimeException(ex);}
        job(()->{
            try(FileWriter out=new FileWriter(new File(evidence,"log.txt"))){out.write(log.toString());}
            catch(Exception e){throw new RuntimeException(e);}
            start("done","Matrix complete");area().addView(text("Matrix complete",26,palette.accent,true));
        });
        later();
    }
}
