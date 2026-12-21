package app.folioquest.reader;

import android.app.Dialog;
import android.text.InputType;
import android.view.*;
import android.widget.*;
import java.io.IOException;
import java.util.ArrayDeque;
import java.util.concurrent.FutureTask;
import static app.folioquest.reader.Reader.*;

/** A temporary explanation for the passage under the dialog. Nothing is sent on opening. */
final class Ask {
    private static final String[] TASKS={"Step by step","Plain language","Define terms","Game example","Connect to FlowGate","Quick check"};
    private static final String[] HELP={"Build from one idea to the next.","Restate the idea in simple words.","Explain unfamiliar words in context.","See the idea in a game.","Compare the evidence with your research.","Choose an answer, then check why."};
    private static final String[] SCOPES={"This passage","Previous three and this passage","Everything so far","Whole paper"};
    private static final String[] SELECTION_SCOPES={"Selection only","Full passage","Previous three and this passage","Everything so far","Whole paper"};
    private static final String[] STEPS={"Main idea","How it fits together","What you need to know","How it works","Game example","Check your understanding"};
    private static final int MAIN=0, OPTIONS=1, TASK=2, SCOPE=3, MODEL=4, QUESTION=5, PHONE=6, PROVIDERS=7, MODELS=8;
    private final Reader r;
    private final Dialog dialog;
    private final int page, pos;
    private final String target;
    private final String[] scopes;
    private final String original;
    private final Figures figure;
    private LinearLayout body;
    private String base, model, error="";
    private boolean nano;
    private String setupStatus="";
    private String pairing,pcProvider,pcName,pcModel;
    private Library pc;
    private Library.Catalog catalog;
    private Library.Provider provider;
    private int screen=MAIN, generation;
    private boolean settings;
    private EditText questionField;
    private FutureTask<Void> pending;
    private final ArrayDeque<Lesson> history=new ArrayDeque<>();
    private Lesson lesson=new Lesson();
    private static final class Lesson {
        int task,scope,step,choice;
        String question="";
        String draft;
        String[] parts={};
    }

    Ask(Reader reader){this(reader,null,null);}
    Ask(Reader reader,Figures match){this(reader,match,null);}
    static Ask forSelection(Reader reader,String selected){return new Ask(reader,null,selected);}
    private Ask(Reader reader,Figures match,String selected){
        r=reader;
        dialog=new Dialog(r);
        page=r.page;
        pos=r.pos;
        figure=match;
        original=selected==null||selected.isEmpty()?null:r.passages.get(pos);
        scopes=selected==null?SCOPES:SELECTION_SCOPES;
        target=selected!=null?selected:match==null?(r.part<0?r.passages.get(pos):r.pieces()[r.part]):
            r.passages.get(pos)+"\n"+match.name+" on page "+(match.page+1)+" "+match.caption+
            (match.description.isEmpty()?"":"\nPage "+(match.descriptionPage+1)+" "+match.description);
        base=r.prefs.getString("askBase",Model.DEFAULT_BASE);
        model=r.prefs.getString("askModel","");
        nano=r.prefs.getBoolean("askNano",false);
        pairing=r.prefs.getString("askPair","");
        pcProvider=r.prefs.getString("askPcProvider","");
        pcName=r.prefs.getString("askPcName","");
        pcModel=r.prefs.getString("askPcModel","");
    }

    static void settings(Reader r){
        Ask panel=new Ask(r,null,"");
        panel.settings=true;
        panel.show();
    }

    static String recapLabel(Reader r){
        return r.prefs.getBoolean("askNano",false)||!r.prefs.getString("askPair","").isEmpty()
            ||!r.prefs.getString("askModel","").isEmpty()?"AI recap":"Recap";
    }

    private String summarize(String previous)throws IOException{
        String prompt="Resume reading after a distraction. Return exactly two short sentences separated by |||, at most 36 words total. First, summarize the earlier idea in everyday words. Second, show what the current passage adds, using one concrete detail. If the topic changes, name the shift without inventing a link. If earlier text is missing, give only the current idea. Preserve uncertainty. No headings, quiz, preamble or copied sentences.\nEarlier excerpt: "+previous+"\nCurrent excerpt on page "+(page+1)+": "+target;
        if(nano)return Nano.explain(Model.instructions(1),prompt);
        if(usingPc()){
            Library server=r.paired();
            if(server==null||!server.pairingId().equals(pairing)
                ||!server.providers().offers(pcProvider,pcName,pcModel)||!current(pairing))
                throw new IOException("Check the paired PC model.");
            return server.explain(pcProvider,pcModel,1,prompt);
        }
        return new Model(base,model,base.equals(r.askHost)?r.askKey:"").complete(Model.instructions(1),prompt);
    }

    void recap(){
        java.io.File file=r.file;
        LinearLayout panel=r.stack(18);
        panel.setBackground(r.shape(r.palette.paper,28));
        panel.addView(r.text("Recap",23,r.palette.ink,true));
        Learned ideas=r.ideas();
        Learned.Idea last=ideas==null?null:ideas.previous(page,pos);
        boolean configured=nano||usingPc()||!model.isEmpty();
        LinearLayout summary=r.stack(0);
        panel.addView(summary);
        summary.addView(r.text(configured?"Connecting the two ideas…":"Finding your place…",17,r.palette.muted,false));
        if(last!=null)r.action(panel,"Revisit idea",R.drawable.ic_reread,false,()->{dialog.dismiss();r.jumpFromContents(last.page,last.pos);});
        r.action(panel,"Back to reading",R.drawable.ic_back,true,dialog::dismiss);
        dialog.setOnDismissListener(d->cancel());
        r.showMenu(dialog,panel);
        pending=new FutureTask<>(()->{
            String previous="";
            String answer="";
            try{
                if(last!=null)previous="Page "+(last.page+1)+"\n"+last.quote;
                else{
                    String context=Model.paper(file,page,pos,1).trim();
                    previous=context.substring(context.lastIndexOf("\nPage ")+1);
                }
                if(configured)answer=summarize(previous).trim();
            }catch(IOException|RuntimeException ignored){/* Keep the short local preview available. */}
            String excerpt=previous;
            String result=answer;
            r.runOnUiThread(()->{
                if(!dialog.isShowing()||r.isDestroyed())return;
                summary.removeAllViews();
                String[] parts=result.split("[|]{3}",2);
                boolean fallback=result.isEmpty();
                if(fallback)summary.addView(r.text(configured?"Summary unavailable. Showing excerpts.":"Choose a model in Settings for a summary.",15,r.palette.muted,false));
                String then=fallback?brief(excerpt):parts.length==2?parts[0].trim():"";
                if(!then.isEmpty()){
                    summary.addView(r.metadata("Earlier",r.palette.accent));
                    summary.addView(new MathProse(r,then,r.size,r.palette.muted,false));
                }
                summary.addView(r.metadata("Now",r.palette.accent));
                summary.addView(new MathProse(r,fallback?brief(target):parts[parts.length-1].trim(),r.size,r.palette.ink,false));
            });
        },null);
        new Thread(pending,"Reading-Recap").start();
    }

    void show(){
        dialog.setCanceledOnTouchOutside(false);
        dialog.setOnDismissListener(d->cancel());
        dialog.getWindow().setBackgroundDrawableResource(android.R.color.transparent);
        dialog.getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE);
        render(settings?MODEL:MAIN);
        dialog.show();
        dialog.getWindow().setLayout(Math.min(r.dp(510),r.getResources().getDisplayMetrics().widthPixels-r.dp(24)),WRAP);
        dialog.getOnBackInvokedDispatcher().registerOnBackInvokedCallback(1,this::back);
    }

    private void cancel(){
        generation++;
        setupStatus="";
        if(pending!=null)pending.cancel(true);
        pending=null;
    }
    private void back(){
        if(pending!=null){cancel();render(screen==MODEL?MODEL:MAIN);}
        else if(screen==QUESTION){
            lesson.draft=questionField.getText().toString();
            questionField=null;
            render(OPTIONS);
        }
        else if(screen==MODEL)dialog.dismiss();
        else if(screen==PHONE||screen==PROVIDERS)render(MODEL);
        else if(screen==MODELS)render(PROVIDERS);
        else if(screen!=MAIN)render(screen==OPTIONS?MAIN:OPTIONS);
        else if(!history.isEmpty()){lesson=history.pop();render(MAIN);}
        else dialog.dismiss();
    }
    private void line(String value,int size,int color,boolean bold){
        body.addView(new MathProse(r,value,size,color,bold));
    }
    private void heading(String value){
        TextView title=r.text(value,23,r.palette.ink,true);
        title.setAccessibilityHeading(true);
        body.addView(title);
    }
    private void prose(String value){
        TextView v=new MathProse(r,value,r.size,r.palette.ink,false);
        v.setTextIsSelectable(true);
        v.setLineHeight(Math.round(v.getTextSize()*1.5f));
        body.addView(v);
    }
    private String brief(String value){
        if(value.codePointCount(0,value.length())<=95)return value;
        int n=value.offsetByCodePoints(0,92);
        int space=value.lastIndexOf(' ',n);
        return value.substring(0,space>55?space:n)+"…";
    }
    private void row(String name,String detail,int icon,Runnable action){
        row(body,name,detail,icon,action);
    }
    private void row(LinearLayout parent,String name,String detail,int icon,Runnable action){
        LinearLayout box=r.stack(12);
        box.setMinimumHeight(r.dp(48));
        box.setFocusable(true);
        box.setSelected(icon==R.drawable.ic_check);
        if(!detail.isEmpty())box.setStateDescription(detail);
        box.setOrientation(LinearLayout.HORIZONTAL);
        box.setBackground(r.shape(icon==R.drawable.ic_check?r.palette.tint:r.palette.soft,16));
        LinearLayout labels=r.stack(0);
        labels.addView(new MathProse(r,name,17,r.palette.ink,true));
        if(!detail.isEmpty())labels.addView(r.text(detail,15,r.palette.muted,false));
        box.addView(labels,new LinearLayout.LayoutParams(0,WRAP,1));
        if(icon!=0){
            ImageView glyph=new ImageView(r);
            glyph.setImageResource(icon);glyph.setColorFilter(r.palette.accent);
            box.addView(glyph,r.dp(20),r.dp(20));
        }
        box.setContentDescription(name);
        box.setOnClickListener(v->action.run());
        LinearLayout.LayoutParams lp=new LinearLayout.LayoutParams(FILL,WRAP);
        lp.topMargin=r.dp(8);parent.addView(box,lp);
    }
    private void actions(String name,int icon,Runnable click){
        LinearLayout bar=r.stack(0);
        bar.setOrientation(LinearLayout.HORIZONTAL);
        bar.setPadding(0,r.dp(14),0,0);
        if(click!=null){
            bar.addView(r.button(name,icon,true,click),new LinearLayout.LayoutParams(0,WRAP,1));
            bar.addView(new Space(r),r.dp(10),1);
        }else bar.addView(new Space(r),new LinearLayout.LayoutParams(0,1,1));
        bar.addView(r.button("Options",R.drawable.ic_more,false,()->render(OPTIONS)));
        body.addView(bar);
    }
    private EditText input(String label,String value,int type){
        line(label,15,r.palette.accent,true);
        EditText field=new EditText(r);
        r.styleField(field);
        field.setMinimumHeight(r.dp(48));
        field.setContentDescription(label);
        field.setInputType(InputType.TYPE_CLASS_TEXT|type);
        field.setTextColor(r.palette.ink);field.setTextSize(17);field.setBackground(r.shape(r.palette.soft,12));
        field.setPadding(r.dp(12),r.dp(12),r.dp(12),r.dp(12));
        field.setText(value);field.setSelection(value.length());
        field.setSaveEnabled(false);field.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO);
        body.addView(field);
        return field;
    }
    private void change(int task,int scope,String question){
        if(lesson.task!=task || lesson.scope!=scope || !lesson.question.equals(question)){
            String draft=lesson.draft;
            if(lesson.parts.length>0)history.push(lesson);
            lesson=new Lesson();
            lesson.draft=draft;
            lesson.task=task;lesson.scope=scope;lesson.question=question;
        }
        render(MAIN);
    }

    private void render(int screen){
        this.screen=screen;
        ScrollView scroll=new ScrollView(r);
        scroll.setBackground(r.shape(r.palette.paper,28));
        body=r.stack(18);scroll.addView(body,FILL,WRAP);
        dialog.setContentView(scroll);
        if(!settings)body.addView(r.metadata("From page "+(page+1)+(screen==MAIN?"":" · "+TASKS[lesson.task]),r.palette.accent));
        if(screen==MAIN){
            line("“"+(original==null?brief(target):target)+"”",16,r.palette.muted,false);
            if(figure!=null)line(figure.name+"   ·   Passage, caption and related text only. No image is sent.",15,r.palette.accent,true);
            if(!lesson.question.isEmpty()&&(lesson.parts.length>0||pending!=null))
                line("You asked   ·   "+lesson.question,17,r.palette.ink,true);
            if(lesson.parts.length>0||pending!=null)line(scopes[lesson.scope],15,r.palette.muted,false);
        }
        if(pending!=null){
            heading(!setupStatus.isEmpty()?setupStatus:screen==MODEL?"Loading PC models":"Waiting for the model");
            r.action(body,"Cancel",R.drawable.ic_back,false,this::back);
            return;
        }
        if(!error.isEmpty()){line(error,16,r.palette.ink,true);error="";}
        int arrow=R.drawable.ic_chevron_right;
        switch(screen){
            case MAIN: main();break;
            case OPTIONS:
                heading("Options");
                row("What do you need?",TASKS[lesson.task],arrow,()->render(TASK));
                row("Context",scopes[lesson.scope],arrow,()->render(SCOPE));
                if(lesson.parts.length>0)row("Question",lesson.draft!=null&&!lesson.draft.equals(lesson.question)?"Unsaved draft":
                    lesson.question.isEmpty()?"Optional":brief(lesson.question),arrow,()->render(QUESTION));
                break;
            case TASK: case SCOPE:
                boolean task=screen==TASK;
                heading(task?"What do you need?":"How much should the model see?");
                String[] names=task?TASKS:scopes;
                for(int i=0;i<names.length;i++){
                    int n=i;
                    row(names[i],task?HELP[i]:"",i==(task?lesson.task:lesson.scope)?R.drawable.ic_check:0,
                        ()->change(task?n:lesson.task,task?lesson.scope:n,lesson.question));
                }
                break;
            case QUESTION:
                line("“"+brief(target)+"”",15,r.palette.muted,false);
                EditText q=input("What would you like to ask?",lesson.draft==null?lesson.question:lesson.draft,InputType.TYPE_TEXT_FLAG_MULTI_LINE);
                questionField=q;
                q.setMinLines(2);q.requestFocus();
                r.action(body,"Save",R.drawable.ic_check,true,()->{
                    lesson.draft=null;
                    questionField=null;
                    change(lesson.task,lesson.scope,q.getText().toString().trim());
                });
                break;
            case MODEL:

                heading("Models");
                row("Gemini Nano",nano?"Selected · On this phone":"Summarize or explain offline on supported devices.",nano?R.drawable.ic_check:arrow,()->prepareNano(false));
                if(usingPc())line(pcName+" · "+pcModel,16,r.palette.ink,true);
                if(r.prefs.contains("pair")){
                    showPcStatus();
                    row("Use PC models","Load providers from your paired PC.",arrow,this::loadProviders);
                }
                else line("Pair your PC from the library to use its models again.",16,r.palette.ink,false);
                row("Set up on phone",model.isEmpty()?"Use an API or Tailscale address.":model,arrow,()->render(PHONE));
                break;
            case PHONE:modelFields();break;
            case PROVIDERS:
                heading("PC providers");
                for(Library.Provider p:catalog.providers)if(p.id.equals(catalog.selectedId))
                    row("Use PC selection",p.name+" · "+catalog.selectedModel,R.drawable.ic_pc,()->choose(p,catalog.selectedModel));
                for(Library.Provider p:catalog.providers)
                    row(p.name,p.models.size()==1?p.models.get(0):p.models.size()+" models",arrow,()->{
                        if(p.models.size()==1)choose(p,p.models.get(0));
                        else{provider=p;render(MODELS);}
                    });
                break;
            case MODELS:
                heading(provider.name);
                modelList();
                break;
        }
        String backLabel=screen==MAIN?(history.isEmpty()?"Back to reading":"Previous answer"):screen==OPTIONS?"Close options":"Back to options";
        if(screen==MODEL)backLabel="Done";
        if(screen==PHONE||screen==PROVIDERS)backLabel="Back to model";
        if(screen==MODELS)backLabel="Back to providers";
        r.action(body,backLabel,R.drawable.ic_back,false,this::back);
        if(screen==MAIN&&!history.isEmpty())r.action(body,"Back to reading",R.drawable.ic_passage,false,dialog::dismiss);
    }

    private boolean usingPc(){return !nano&&!pairing.isEmpty();}
    private void prepareNano(boolean download){
        int token=++generation;
        setupStatus=download?"Downloading Gemini Nano…":"Checking this phone…";
        pending=new FutureTask<>(()->{
            String result=Nano.prepare(download);
            r.runOnUiThread(()->{
                if(token!=generation||!dialog.isShowing()||r.isDestroyed())return;
                pending=null;
                setupStatus="";
                if(result.equals("download")){
                    render(MODEL);
                    new android.app.AlertDialog.Builder(r).setTitle("Download Gemini Nano?")
                        .setMessage("Android needs model files for offline explanations. Use Wi-Fi for this download.")
                        .setPositiveButton("Download",(d,i)->prepareNano(true)).setNegativeButton("Cancel",null).show();
                }else if(result.equals("ready")){
                    keepAnswer();
                    r.prefs.edit().putBoolean("askNano",true).apply();
                    dialog.dismiss();
                    r.notice("Gemini Nano selected");
                }else {error=result;render(MODEL);}
            });
            return null;
        });
        render(MODEL);
        new Thread(pending,"FolioQuest-Nano").start();
    }
    private void showPcStatus(){
        TextView state=r.text("",15,r.palette.muted,false);
        r.pcStatus.watch(state,s->state.setText("PC · "+s.label));
        body.addView(state);
    }
    private boolean current(String id){
        try{return !id.isEmpty()&&r.paired().pairingId().equals(id);}
        catch(IOException e){return false;}
    }
    private void loadProviders(){
        final Library server;
        try{server=r.paired();}catch(IOException e){error=e.getMessage();render(MODEL);return;}
        int token=++generation;
        pending=new FutureTask<>(()->{
            Library.Catalog loaded=null;
            String message="";
            try{loaded=server.providers();}
            catch(IOException e){message=e.getMessage();}
            catch(RuntimeException e){message="Could not load PC models.";}
            Library.Catalog result=loaded;
            String failure=message;
            r.runOnUiThread(()->{
                if(token!=generation||!dialog.isShowing()||r.isDestroyed())return;
                pending=null;
                if(!current(server.pairingId())){error="PC pairing changed. Load models again.";render(MODEL);return;}
                if(result==null){error=failure==null?"Check the PC connection.":failure;render(MODEL);return;}
                pc=server;catalog=result;render(PROVIDERS);
            });
        },null);
        new Thread(pending,"FolioQuest-Providers").start();
        render(MODEL);
    }
    private void modelList(){
        EditText search=provider.models.size()>10?input("Filter models","",InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS):null;
        LinearLayout list=r.stack(0);
        body.addView(list);
        Runnable refresh=()->{
            String query=search==null?"":search.getText().toString().toLowerCase(java.util.Locale.ROOT);
            list.removeAllViews();
            int count=0;
            for(String id:provider.models){
                if(!id.toLowerCase(java.util.Locale.ROOT).contains(query))continue;
                if(count++>=20){
                    list.addView(r.text("Type more to narrow the list.",15,r.palette.muted,false));
                    break;
                }
                boolean active=provider.id.equals(pcProvider)&&id.equals(pcModel)&&pc.pairingId().equals(pairing);
                row(list,id,"",active?R.drawable.ic_check:0,()->choose(provider,id));
            }
            if(count==0)list.addView(r.text("No matching models.",16,r.palette.muted,false));
        };
        refresh.run();
        if(search!=null)search.addTextChangedListener(new android.text.TextWatcher(){
            public void beforeTextChanged(CharSequence s,int a,int b,int c){}
            public void onTextChanged(CharSequence s,int a,int b,int c){}
            public void afterTextChanged(android.text.Editable s){refresh.run();}
        });
    }
    private void choose(Library.Provider p,String id){
        if(!current(pc.pairingId())){error="PC pairing changed. Load models again.";render(MODEL);return;}
        if(!pairing.equals(pc.pairingId())||!p.id.equals(pcProvider)||!id.equals(pcModel))keepAnswer();
        pairing=pc.pairingId();pcProvider=p.id;pcName=p.name;pcModel=id;
        r.prefs.edit().putBoolean("askNano",false).putString("askPair",pairing).putString("askPcProvider",pcProvider)
            .putString("askPcName",pcName).putString("askPcModel",id).apply();
        dialog.dismiss();
    }
    private void keepAnswer(){
        if(lesson.parts.length==0)return;
        history.push(lesson);
        Lesson next=new Lesson();
        next.scope=lesson.scope;next.task=lesson.task;next.question=lesson.question;next.draft=lesson.draft;
        lesson=next;
    }
    private void modelFields(){
        heading("Model");
        line("Use an OpenAI-compatible endpoint over HTTPS or Tailscale.",15,r.palette.muted,false);
        EditText url=input("API base URL",base,InputType.TYPE_TEXT_VARIATION_URI);
        EditText id=input("Model ID",model,InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
        EditText key=input("API key for this session", "",InputType.TYPE_TEXT_VARIATION_PASSWORD);
        String oldKey=base.equals(r.askHost)?r.askKey:"";
        CheckBox forget=new CheckBox(r);
        forget.setMinimumHeight(r.dp(48));
        forget.setButtonTintList(android.content.res.ColorStateList.valueOf(r.palette.accent));
        if(!oldKey.isEmpty()){
            forget.setText("Remove saved session key");forget.setTextColor(r.palette.ink);body.addView(forget);
            line("Changing the address clears the previous key.",14,r.palette.muted,false);
        }
        r.action(body,"Save",R.drawable.ic_check,true,()->{
            String host=url.getText().toString().trim(), name=id.getText().toString().trim(), k=key.getText().toString().trim();
            if(host.equals(base)&&k.isEmpty()&&!forget.isChecked())k=oldKey;
            try{new Model(host,name,k);}catch(IOException e){r.notice(e.getMessage());return;}
            if(usingPc()||!base.equals(host)||!name.equals(model))keepAnswer();
            pairing="";
            base=host;model=name;r.askKey=k;r.askHost=host;
            r.prefs.edit().putBoolean("askNano",false).putString("askBase",base).putString("askModel",model).remove("askPair")
                .remove("askPcProvider").remove("askPcName").remove("askPcModel").apply();
            dialog.dismiss();
        });
    }

    private void main(){
        String[] parts=lesson.parts;
        if(parts.length==0){
            heading(TASKS[lesson.task]);
            if(lesson.task==4)line("Can cycling telemetry predict self-reported absorption?",17,r.palette.accent,true);
            boolean ready=nano||(usingPc()?current(pairing):!model.isEmpty());
            if(nano)line("Gemini Nano · On this phone",15,r.palette.muted,false);
            else if(usingPc()&&ready){
                showPcStatus();
                line("Via PC · "+pcName+" · "+pcModel+". Text may be processed remotely.",15,r.palette.muted,false);
            }
            else if(usingPc())line("Your pairing changed. Open Settings → Models.",15,r.palette.muted,false);
            else if(model.isEmpty())line("Choose a model in Settings → Models.",15,r.palette.muted,false);
            else line("Ask sends your text and question to "+model+" at "+base+".",15,r.palette.muted,false);
            if(ready||original!=null)line(scopes[lesson.scope],16,r.palette.accent,true);
            if(ready){
                Lesson editing=lesson;
                EditText q=input("Question (optional)",editing.question,
                    InputType.TYPE_TEXT_FLAG_MULTI_LINE|InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
                q.setHint("What would you like to understand?");
                q.setMinLines(1);q.setMaxLines(5);
                q.addTextChangedListener(new android.text.TextWatcher(){
                    public void beforeTextChanged(CharSequence s,int start,int count,int after){}
                    public void onTextChanged(CharSequence s,int start,int before,int count){}
                    public void afterTextChanged(android.text.Editable s){
                        editing.question=s.toString();editing.draft=null;
                    }
                });
            }
            if(ready)actions("Ask",R.drawable.ic_next,this::send);
        }else if(lesson.task==5 && parts.length==5){
            heading("Quick check");prose(parts[0]);
            for(int i=1;i<=3;i++){
                int n=i;
                row(parts[i],"",lesson.choice==i?R.drawable.ic_check:0,()->{lesson.choice=n;render(MAIN);});
            }
            if(lesson.choice>0){heading("Why");prose(parts[4]);}
            actions("",0,null);
        }else{
            int i=lesson.step;
            if(parts.length>1)body.addView(r.metadata("Step "+(i+1)+" of "+parts.length,r.palette.accent));
            heading(lesson.task==0?STEPS[Math.min(i,5)]:TASKS[lesson.task]);
            if(i>0)line("Previously   ·   "+brief(parts[i-1]),15,r.palette.muted,false);
            prose(parts[i]);
            actions("Next",R.drawable.ic_next,i+1<parts.length?()->{lesson.step++;render(MAIN);}:null);
            if(i>0)r.action(body,"Previous step",R.drawable.ic_back,false,()->{lesson.step--;render(MAIN);});
        }
    }

    private void send(){
        final Model client;
        final Library server;
        try{
            server=usingPc()?r.paired():null;
            if(server!=null&&!server.pairingId().equals(pairing))throw new IOException("Choose a model for this PC.");
            client=!nano&&server==null?new Model(base,model,base.equals(r.askHost)?r.askKey:""):null;
        }
        catch(IOException e){error=e.getMessage();render(MAIN);return;}
        int token=++generation;
        int scope=lesson.scope,task=lesson.task;
        String providerId=pcProvider,providerName=pcName,modelId=pcModel;
        String question=(figure==null?"":"Explain "+figure.name+" from the caption and excerpts. No picture is available. Never infer unseen details. ")+lesson.question;
        java.io.File file=r.file;
        pending=new FutureTask<>(()->{
            String result;
            try{
                if(nano){
                    result=Nano.explain(Model.instructions(task),Model.prompt(file,page,pos,target,scope,question,original));
                }else if(server!=null){
                    String prompt=Model.prompt(file,page,pos,target,scope,question,original);
                    if(!current(server.pairingId()))throw new IOException("PC pairing changed. Choose a model again.");
                    // Desktop provider IDs are numbered slots and can change between sessions.
                    if(!server.providers().offers(providerId,providerName,modelId)||!current(server.pairingId()))
                        throw new IOException("The PC model list changed. Choose a model again.");
                    result=server.explain(providerId,modelId,task,prompt);
                }else result=client.ask(file,page,pos,target,scope,task,question,original);
            }
            catch(IOException e){String reason=e.getMessage();r.runOnUiThread(()->finish(token,null,reason));return;}
            catch(RuntimeException e){r.runOnUiThread(()->finish(token,null,"The model did not respond."));return;}
            String answer=result.replaceAll("[\\[(]p\\.\\s*(\\d+)[\\])]","(page $1)");
            r.runOnUiThread(()->finish(token,answer,null));
        },null);
        new Thread(pending,"FolioQuest-Ask").start();
        render(MAIN);
    }
    private void finish(int token,String text,String reason){
        if(token!=generation||!dialog.isShowing()||r.isDestroyed())return;
        pending=null;
        if(usingPc()&&!current(pairing))error="PC pairing changed. Choose a model again.";
        else if(text==null)error=reason==null?"Check your model connection.":reason;
        else {
            String[] fields=java.util.Arrays.stream(text.split("\\|\\|\\|")).map(String::trim).filter(s->!s.isEmpty()).toArray(String[]::new);
            if(lesson.task==5 && fields.length!=5)error="The model did not return three choices. Ask again or change model.";
            else if(fields.length==0)error="The model did not return a readable answer.";
            else lesson.parts=fields;
        }
        render(MAIN);
    }
}
