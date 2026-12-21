package app.folioquest.reader;

import android.app.Dialog;
import android.text.*;
import android.text.style.*;
import android.view.*;
import android.widget.*;
import org.json.JSONException;
import java.util.*;
import static app.folioquest.reader.Annotations.*;

final class AnnotationView {
    private final Reader r;
    private String paper;
    private Annotations marks;
    AnnotationView(Reader reader){r=reader;}

    void invalidate(){paper=null;}
    private boolean load(){
        if(!r.key.equals(paper)){
            paper=r.key;
            try{marks=Annotations.decode(r.prefs.getString(paper+"annotations","[]"));}
            catch(JSONException|IllegalArgumentException e){
                marks=null;
                r.notice("Could not read saved annotations.");
            }
        }
        return marks!=null;
    }
    private int offset(){
        if(r.part<0)return 0;
        int n=0;
        String[] parts=r.pieces();
        for(int i=0;i<r.part;i++)n+=parts[i].length()+1;
        return n;
    }
    private void save(Mark old,Mark mark){
        if(old!=null)marks.all.remove(old);
        if(mark!=null)marks.put(mark);
        try{r.prefs.edit().putString(paper+"annotations",marks.encode()).apply();}
        catch(JSONException e){paper=null;r.notice("Could not save this annotation.");return;}
        r.sync.edited(paper);
        if(!r.source&&!r.passages.isEmpty()&&!r.damagedPassage()){
            int scroll=r.root.getChildAt(1).getScrollY();
            r.changePassage();
            View view=r.root.getChildAt(1);
            view.post(()->view.scrollTo(0,scroll));
        }
    }

    // Keep equation spans and the native selection toolbar intact.
    void decorate(LinearLayout container,TextView body){
        View previous=container.findViewWithTag("annotation-preview");
        if(previous!=null)container.removeView(previous);
        if(!load()||marks.all.isEmpty())return;
        if(!(body.getText() instanceof Spannable))body.setText(body.getText(),TextView.BufferType.SPANNABLE);
        Spannable content=(Spannable)body.getText();
        int base=offset();
        ArrayList<Mark> here=new ArrayList<>();
        Mark sticky=null;
        for(Mark m:marks.all){
            if(!m.matches(r.page,r.pos,r.passages.get(r.pos)))continue;
            int start=Math.max(0,m.start-base),end=Math.min(content.length(),m.end()-base);
            if(end<=start)continue;
            here.add(m);
            if(m.kind==Kind.NOTE)sticky=m;
            Object span=m.kind==Kind.HIGHLIGHT||m.kind==Kind.NOTE
                ?new BackgroundColorSpan(r.palette.dark?0xff67521a:0xffffe584):new UnderlineSpan();
            content.setSpan(span,start,end,Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
        }
        if(here.isEmpty())return;
        String caption=sticky!=null?"Sticky note · "+sticky.body:here.get(0).kind.label;
        if(here.size()>1)caption+="  +"+(here.size()-1);
        TextView preview=r.text(caption,16,r.palette.ink,false);
        preview.setTag("annotation-preview");
        preview.setPadding(r.dp(16),r.dp(12),r.dp(16),r.dp(12));
        preview.setMinimumHeight(r.dp(48));
        preview.setMaxLines(2);preview.setEllipsize(TextUtils.TruncateAt.END);
        preview.setBackground(r.shape(r.palette.soft,16));
        preview.setOnClickListener(v->{if(here.size()==1)detail(here.get(0));else showList(here);});
        LinearLayout.LayoutParams params=new LinearLayout.LayoutParams(-1,-2);
        params.topMargin=r.dp(8);
        container.addView(preview,params);
    }

    private LinearLayout panel(String title,String quote){
        LinearLayout box=r.stack(18);
        box.setBackground(r.shape(r.palette.paper,24));
        box.addView(r.text(title,21,r.palette.ink,true));
        if(quote!=null){
            TextView excerpt=r.text("“"+quote+"”",16,r.palette.muted,false);
            excerpt.setMaxLines(4);excerpt.setEllipsize(TextUtils.TruncateAt.END);
            box.addView(excerpt);
        }
        return box;
    }
    void choose(int a,int b){
        if(!load())return;
        Mark anchor=Annotations.selection(r.page,r.pos,r.passages.get(r.pos),offset(),a,b);
        if(anchor==null)return;
        Dialog d=new Dialog(r);
        LinearLayout box=panel("Annotate",anchor.quote);
        for(Kind kind:Kind.values()){
            r.action(box,kind.label,0,false,()->{
                d.dismiss();
                Mark m=anchor.with(kind,"");
                if(kind.written())edit(m,false);
                else save(null,m);
            });
        }
        r.showMenu(d,box);
    }
    private void edit(Mark m,boolean existing){
        Dialog d=new Dialog(r);
        LinearLayout box=panel(m.kind.label,m.quote);
        EditText input=new EditText(r);
        r.styleField(input);
        input.setHint(m.kind==Kind.NOTE?"Remember this…":"Your comment…");
        input.setMinLines(2);input.setMaxLines(6);
        input.setText(m.body);input.setSelection(m.body.length());
        box.addView(input);
        r.action(box,"Save",R.drawable.ic_check,true,()->{
            String text=input.getText().toString().trim();
            if(text.isEmpty()){input.setError("Enter some text first.");return;}
            d.dismiss();
            save(existing?m:null,m.with(m.kind,text));
        });
        r.action(box,"Cancel",R.drawable.ic_back,false,d::dismiss);
        input.requestFocus();
        d.getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_VISIBLE);
        r.showMenu(d,box);
    }
    void list(){
        if(load())showList(marks.all);
    }
    private void showList(List<Mark> entries){
        Dialog d=new Dialog(r);
        LinearLayout box=panel("Annotations",null);
        if(entries.isEmpty())box.addView(r.text("Select words in a passage and tap Annotate.",16,r.palette.muted,false));
        for(Mark m:entries){
            TextView row=r.text(m.kind.label+" · Page "+(m.page+1)+"\n"+m.quote+(m.body.isEmpty()?"":"\n"+m.body),16,r.palette.ink,false);
            row.setMaxLines(4);row.setEllipsize(TextUtils.TruncateAt.END);
            row.setPadding(r.dp(14),r.dp(12),r.dp(14),r.dp(12));
            row.setBackground(r.shape(r.palette.soft,14));
            row.setOnClickListener(v->{d.dismiss();detail(m);});
            LinearLayout.LayoutParams p=new LinearLayout.LayoutParams(-1,-2);
            p.topMargin=r.dp(8);box.addView(row,p);
        }
        r.action(box,"Back to reading",R.drawable.ic_back,false,d::dismiss);
        r.showMenu(d,box);
    }
    private void detail(Mark m){
        Dialog d=new Dialog(r);
        LinearLayout box=panel(m.kind.label+" · Page "+(m.page+1),null);
        TextView quote=r.text("“"+m.quote+"”",16,r.palette.muted,false);
        quote.setTextIsSelectable(true);box.addView(quote);
        if(m.kind.written())box.addView(r.text(m.body,18,r.palette.ink,false));
        r.action(box,"Go to passage",R.drawable.ic_passage,true,()->{
            d.dismiss();r.jumpFromContents(m.page,m.pos);
        });
        if(m.kind.written())r.action(box,"Edit",R.drawable.ic_text_cursor,false,()->{d.dismiss();edit(m,true);});
        r.action(box,"Remove",R.drawable.ic_x,false,()->{
            d.dismiss();
            Dialog confirm=new Dialog(r);
            LinearLayout question=panel("Remove this annotation?",m.body.isEmpty()?m.quote:m.body);
            r.action(question,"Remove",R.drawable.ic_x,true,()->{confirm.dismiss();save(m,null);});
            r.action(question,"Cancel",R.drawable.ic_back,false,confirm::dismiss);
            r.showMenu(confirm,question);
        });
        r.action(box,"All annotations",R.drawable.ic_bookmark,false,()->{d.dismiss();list();});
        r.showMenu(d,box);
    }
}
