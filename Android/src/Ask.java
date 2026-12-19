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
    private static final int MAIN=0, OPTIONS=1, TASK=2, SCOPE=3, MODEL=4, QUESTION=5;
    private final Reader r;
    private final Dialog dialog;
    private final int page, pos;
    private final String target;
    private final String[] scopes;
    private final String original;
    private final Figures figure;
    private LinearLayout body;
    private String base, model, error="";
    private int screen=MAIN, generation;
    private int modelOrigin=OPTIONS;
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
        original=selected==null?null:r.passages.get(pos);
        scopes=selected==null?SCOPES:SELECTION_SCOPES;
        target=selected!=null?selected:match==null?(r.part<0?r.passages.get(pos):r.pieces()[r.part]):
            r.passages.get(pos)+"\n"+match.name+" on page "+(match.page+1)+" "+match.caption+
            (match.description.isEmpty()?"":"\nPage "+(match.descriptionPage+1)+" "+match.description);
        base=r.prefs.getString("askBase",Model.DEFAULT_BASE);
        model=r.prefs.getString("askModel","");
    }

    void show(){
        dialog.setCanceledOnTouchOutside(false);
        dialog.setOnDismissListener(d->cancel());
        dialog.getWindow().setBackgroundDrawableResource(android.R.color.transparent);
        dialog.getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE);
        render(MAIN);
        dialog.show();
        r.alignActions(dialog.getWindow().getDecorView());
        dialog.getWindow().setLayout(Math.min(r.dp(510),r.getResources().getDisplayMetrics().widthPixels-r.dp(24)),WRAP);
        dialog.getOnBackInvokedDispatcher().registerOnBackInvokedCallback(1,this::back);
    }

    private void cancel(){
        generation++;
        if(pending!=null)pending.cancel(true);
        pending=null;
    }
    private void back(){
        if(pending!=null){cancel();render(MAIN);}
        else if(screen==QUESTION){
            lesson.draft=questionField.getText().toString();
            questionField=null;
            render(OPTIONS);
        }
        else if(screen==MODEL)render(modelOrigin);
        else if(screen!=MAIN)render(screen==OPTIONS?MAIN:OPTIONS);
        else if(!history.isEmpty()){lesson=history.pop();render(MAIN);}
        else dialog.dismiss();
    }
    private void line(String value,int size,int color,boolean bold){
        body.addView(r.text(value,size,color,bold));
    }
    private void heading(String value){
        TextView title=r.text(value,23,r.palette.ink,true);
        title.setAccessibilityHeading(true);
        body.addView(title);
    }
    private void prose(String value){
        TextView v=r.text(value,r.size,r.palette.ink,false);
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
        LinearLayout box=r.stack(12);
        box.setMinimumHeight(r.dp(48));
        box.setFocusable(true);
        box.setSelected(icon==R.drawable.ic_check);
        if(!detail.isEmpty())box.setStateDescription(detail);
        box.setOrientation(LinearLayout.HORIZONTAL);
        box.setBackground(r.shape(icon==R.drawable.ic_check?r.palette.tint:r.palette.soft,16));
        LinearLayout labels=r.stack(0);
        labels.addView(r.text(name,17,r.palette.ink,true));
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
        lp.topMargin=r.dp(8);body.addView(box,lp);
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
        if(screen==MODEL && this.screen!=MODEL)modelOrigin=this.screen;
        this.screen=screen;
        ScrollView scroll=new ScrollView(r);
        scroll.setBackground(r.shape(r.palette.paper,28));
        body=r.stack(18);scroll.addView(body,FILL,WRAP);
        dialog.setContentView(scroll);
        body.addView(r.metadata("From page "+(page+1)+(screen==MAIN?"":" · "+TASKS[lesson.task]),r.palette.accent));
        if(screen==MAIN){
            line("“"+(original==null?brief(target):target)+"”",16,r.palette.muted,false);
            if(figure!=null)line(figure.name+"   ·   Passage, caption and related text only. No image is sent.",15,r.palette.accent,true);
            if(!lesson.question.isEmpty()&&(original==null||lesson.parts.length>0||pending!=null))
                line("You asked   ·   "+lesson.question,17,r.palette.ink,true);
            if(lesson.parts.length>0||pending!=null)line(scopes[lesson.scope],15,r.palette.muted,false);
        }
        if(pending!=null){
            heading("Waiting for the model");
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
                row("Model",model.isEmpty()?"Choose a model":model,arrow,()->render(MODEL));
                row("Question",lesson.draft!=null&&!lesson.draft.equals(lesson.question)?"Unsaved draft":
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
            case MODEL: modelFields();break;
        }
        String backLabel=screen==MAIN?(history.isEmpty()?"Back to reading":"Previous answer"):screen==OPTIONS?"Close options":"Back to options";
        if(screen==MODEL&&modelOrigin==MAIN)backLabel="Back";
        r.action(body,backLabel,R.drawable.ic_back,false,this::back);
        if(screen==MAIN&&!history.isEmpty())r.action(body,"Back to reading",R.drawable.ic_passage,false,dialog::dismiss);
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
            if(lesson.parts.length>0&&(!base.equals(host)||!name.equals(model))){
                history.push(lesson);
                Lesson next=new Lesson();
                next.scope=lesson.scope;next.task=lesson.task;next.question=lesson.question;next.draft=lesson.draft;
                lesson=next;
            }
            base=host;model=name;r.askKey=k;r.askHost=host;
            r.prefs.edit().putString("askBase",base).putString("askModel",model).apply();
            render(MAIN);
        });
    }

    private void main(){
        String[] parts=lesson.parts;
        if(parts.length==0){
            heading(TASKS[lesson.task]);
            if(lesson.task==4)line("Can cycling telemetry predict self-reported absorption?",17,r.palette.accent,true);
            if(model.isEmpty())line("Choose a model before sending any text.",15,r.palette.muted,false);
            else line("Ask sends your text and question to "+model+" at "+base+".",15,r.palette.muted,false);
            if(!model.isEmpty()||original!=null)line(scopes[lesson.scope],16,r.palette.accent,true);
            if(original!=null){
                Lesson editing=lesson;
                EditText q=input("Question (optional)",editing.question,
                    InputType.TYPE_TEXT_FLAG_MULTI_LINE|InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
                q.setHint("What would you like to understand?");
                q.setMinLines(2);q.setMaxLines(5);
                q.addTextChangedListener(new android.text.TextWatcher(){
                    public void beforeTextChanged(CharSequence s,int start,int count,int after){}
                    public void onTextChanged(CharSequence s,int start,int before,int count){}
                    public void afterTextChanged(android.text.Editable s){
                        editing.question=s.toString();editing.draft=null;
                    }
                });
            }
            if(model.isEmpty())actions("Set up",R.drawable.ic_pc,()->render(MODEL));
            else actions("Ask",R.drawable.ic_next,this::send);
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
        try{client=new Model(base,model,base.equals(r.askHost)?r.askKey:"");}
        catch(IOException e){error=e.getMessage();render(MAIN);return;}
        int token=++generation;
        int scope=lesson.scope,task=lesson.task;
        String question=(figure==null?"":"Explain "+figure.name+" from the caption and excerpts. No picture is available. Never infer unseen details. ")+lesson.question;
        java.io.File file=r.file;
        pending=new FutureTask<>(()->{
            String result;
            try{result=client.ask(file,page,pos,target,scope,task,question,original);}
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
        if(text==null)error=reason;
        else {
            String[] fields=java.util.Arrays.stream(text.split("\\|\\|\\|")).map(String::trim).filter(s->!s.isEmpty()).toArray(String[]::new);
            if(lesson.task==5 && fields.length!=5)error="The model did not return three choices. Ask again or change model.";
            else if(fields.length==0)error="The model did not return a readable answer.";
            else lesson.parts=fields;
        }
        render(MAIN);
    }
}
