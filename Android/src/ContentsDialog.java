package app.folioquest.reader;

import android.app.Dialog;
import android.graphics.pdf.PdfRenderer;
import android.graphics.pdf.content.PdfPageTextContent;
import android.view.*;
import android.widget.*;
import java.io.*;
import java.util.*;
import static app.folioquest.reader.Reader.*;

/** Page rows are available immediately. Only visible pages need text extraction. */
final class ContentsDialog extends Dialog {
    private final Reader r;
    private final File file;
    private final ListView list;
    private final Map<Integer,List<ContentsIndex.Section>> cache=new HashMap<>();
    private final Set<Integer> pending=new HashSet<>();
    private volatile boolean closed;
    private boolean byPassage;
    private Button pages,parts;

    ContentsDialog(Reader reader){
        super(reader);r=reader;file=r.file;
        LinearLayout box=r.stack(18);box.setBackground(r.shape(r.palette.paper,28));
        LinearLayout heading=r.stack(0);
        heading.setOrientation(LinearLayout.HORIZONTAL);
        heading.setGravity(Gravity.CENTER_VERTICAL);
        TextView title=r.text("Contents",22,r.palette.ink,true);
        title.setAccessibilityHeading(true);
        heading.addView(title,new LinearLayout.LayoutParams(0,WRAP,1));
        ImageButton close=new ImageButton(r);
        close.setImageResource(R.drawable.ic_x);close.setColorFilter(r.palette.ink);
        close.setContentDescription("Close contents");
        close.setBackground(r.buttonBackground(false));
        close.setOnClickListener(v->dismiss());
        heading.addView(close,r.dp(48),r.dp(48));
        box.addView(heading);
        box.addView(r.metadata(r.position(r.key),r.palette.accent));
        list=new ListView(r);list.setDivider(null);list.setDividerHeight(r.dp(6));
        list.setAdapter(rows);
        if(!r.passages.isEmpty()){
            LinearLayout tabs=r.stack(0);tabs.setOrientation(LinearLayout.HORIZONTAL);
            tabs.setPadding(0,r.dp(6),0,r.dp(12));
            pages=r.button("Pages",R.drawable.ic_page,false,()->showRows(false));
            parts=r.button("Passages",R.drawable.ic_parts,false,()->showRows(true));
            tabs.addView(pages,new LinearLayout.LayoutParams(0,WRAP,1));
            tabs.addView(new Space(r),r.dp(6),1);
            tabs.addView(parts,new LinearLayout.LayoutParams(0,WRAP,1));
            box.addView(tabs);
        }
        box.addView(list,new LinearLayout.LayoutParams(FILL,0,1));
        if(r.canReturn())r.action(box,r.returnLabel(),R.drawable.ic_back,false,()->{dismiss();r.returnSpot();});
        setContentView(box);
        getWindow().setBackgroundDrawableResource(android.R.color.transparent);
        setOnDismissListener(d->closed=true);
    }
    @Override public void show(){
        super.show();
        int w=r.root.getWidth(),h=r.root.getHeight();
        getWindow().setGravity(Gravity.BOTTOM|Gravity.CENTER_HORIZONTAL);
        WindowManager.LayoutParams attrs=getWindow().getAttributes();
        attrs.y=r.dp(12);
        getWindow().setAttributes(attrs);
        getWindow().setLayout(Math.min(r.dp(390),w-r.dp(32)),Math.min(r.dp(620),Math.round(h*.89f)));
        showRows(false);
    }
    private void showRows(boolean passages){
        if(pages!=null){
            for(Button tab:new Button[]{pages,parts}){
                boolean active=passages==(tab==parts);
                tab.setSelected(active);
                android.graphics.drawable.GradientDrawable bg=r.shape(active?r.palette.tint:r.palette.soft,32);
                if(active)bg.setStroke(r.dp(2),r.palette.accent);
                tab.setBackground(bg);
            }
        }
        byPassage=passages;rows.notifyDataSetChanged();
        list.setSelectionFromTop(passages?r.pos:r.page,r.dp(8));
    }
    private TextView line(String label,boolean current,int page,int passage){
        TextView view=r.text(label,16,current?r.palette.onAccent:r.palette.ink,true);
        view.setMinimumHeight(r.dp(48));view.setGravity(Gravity.CENTER_VERTICAL);
        view.setPaddingRelative(r.dp(14),r.dp(10),r.dp(14),r.dp(10));
        view.setBackground(r.shape(current?r.palette.accent:r.palette.soft,16));
        view.setSelected(current);view.setFocusable(true);
        view.setOnClickListener(v->{dismiss();r.jumpFromContents(page,passage);});
        return view;
    }
    private final BaseAdapter rows=new BaseAdapter(){
        public int getCount(){return byPassage?r.passages.size():r.count;}
        public Object getItem(int i){return byPassage?r.passages.get(i):i;}
        public long getItemId(int i){return i;}
        public View getView(int i,View recycled,ViewGroup parent){
            if(byPassage){
                boolean active=i==r.pos&&!r.source;
                String title=(active?"Current · ":"")+"Passage "+(i+1)+"\n"+r.passages.get(i);
                TextView view=line(title,active,r.page,i);
                view.setMaxLines(3);view.setEllipsize(android.text.TextUtils.TruncateAt.END);
                return view;
            }
            LinearLayout group=r.stack(0);
            boolean current=i==r.page;
            group.addView(line((current?"Current · ":"")+"Page "+(i+1),current,i,0));
            List<ContentsIndex.Section> sections=cache.get(i);
            if(sections==null)index(i);
            else for(ContentsIndex.Section section:sections){
                TextView heading=line(section.title,false,i,section.passage);
                heading.setBackground(null);heading.setTextColor(r.palette.accent);
                heading.setPaddingRelative(r.dp(28),r.dp(8),r.dp(12),r.dp(8));
                group.addView(heading);
            }
            return group;
        }
    };
    private void index(int n){
        if(closed||!pending.add(n))return;
        r.io.execute(()->{
            if(closed||r.isDestroyed())return;
            List<ContentsIndex.Section> found=Collections.emptyList();
            try(PdfRenderer pdf=r.renderer(file);PdfRenderer.Page pg=pdf.openPage(n)){
                StringBuilder raw=new StringBuilder();
                for(PdfPageTextContent chunk:pg.getTextContents())raw.append(chunk.getText()).append('\n');
                found=ContentsIndex.sections(raw.toString(),n);
            }catch(IOException|RuntimeException ignored){ /* Page links work for scans too. */ }
            List<ContentsIndex.Section> entries=found;
            r.runOnUiThread(()->{
                if(closed||!isShowing())return;
                cache.put(n,entries);
                if(!byPassage&&!entries.isEmpty())rows.notifyDataSetChanged();
            });
        });
    }
}
