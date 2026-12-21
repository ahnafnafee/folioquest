package app.folioquest.reader;

import android.app.Dialog;
import android.text.*;
import android.view.*;
import android.widget.*;
import java.util.*;
import org.json.*;
import static app.folioquest.reader.Reader.*;
import static app.folioquest.reader.Catalog.Order;

final class LibraryView {
    final Reader r;
    final Catalog data;
    final Palette palette;
    final ListView list;
    final ArrayList<Catalog.Paper> visible=new ArrayList<>();
    final ArrayAdapter<Catalog.Paper> adapter;
    final LinearLayout pager;
    final Button order,page;
    final ImageButton direction,previous,next;
    private static String value(JSONObject row,String key){
        return row.isNull(key)?"":row.optString(key).trim();
    }
    static Catalog parse(JSONArray papers){
        ArrayList<Catalog.Paper> rows=new ArrayList<>();
        for(int i=0;i<papers.length();i++){
            JSONObject row=papers.optJSONObject(i);
            if(row==null)continue;
            rows.add(new Catalog.Paper(value(row,"id"),value(row,"title"),row.optInt("number"),
                value(row,"citation_title"),value(row,"author"),row.optInt("year"),value(row,"venue")));
        }
        return new Catalog(rows);
    }
    private LinearLayout row(){
        LinearLayout row=r.stack(0);row.setOrientation(LinearLayout.HORIZONTAL);
        row.setPadding(0,r.dp(6),0,r.dp(6));return row;
    }
    private void flexible(LinearLayout row,View view){
        row.addView(view,new LinearLayout.LayoutParams(0,WRAP,1));
    }
    private ImageButton icon(LinearLayout row,String label,int drawable,Runnable run){
        ImageButton b=new ImageButton(r);
        b.setImageResource(drawable);b.setContentDescription(label);b.setColorFilter(palette.accent);
        b.setBackground(r.buttonBackground(false));
        b.setOnClickListener(v->run.run());
        row.addView(b,r.dp(50),r.dp(50));return b;
    }
    private void pickerIcon(Button button){
        android.graphics.drawable.Drawable glyph=r.getDrawable(R.drawable.ic_chevron_down).mutate();
        glyph.setBounds(0,0,r.dp(18),r.dp(18));
        glyph.setTint(palette.accent);
        button.setCompoundDrawablesRelative(null,null,glyph,null);
        button.setCompoundDrawablePadding(r.dp(4));
    }
    LibraryView(Reader reader,Catalog catalog){
        r=reader;palette=r.palette;data=catalog;
        r.start("library","PC library");
        TextView status=r.text("",15,palette.muted,false);
        r.pcStatus.watch(status,state->{
            switch(state){
                case CHECKING:status.setText("Checking PC…");break;
                case ONLINE:status.setText("PC online");break;
                case PAUSED:status.setText("Sharing paused · Reopen FolioQuest on your PC.");break;
                case OFFLINE:status.setText("PC offline · Showing saved titles. Retrying automatically.");break;
                case REPAIR:status.setText("Pair again from Home to download papers.");break;
            }
        });
        r.root.addView(status,FILL,WRAP);
        EditText search=new EditText(r);search.setSingleLine();search.setHint("Search papers");r.styleField(search);
        search.setText(data.query);search.setSelection(search.length());r.root.addView(search);
        LinearLayout toolbar=row();r.root.addView(toolbar,FILL,WRAP);
        order=r.button("",0,false,this::sortPicker);
        order.setMaxLines(1);order.setEllipsize(TextUtils.TruncateAt.END);flexible(toolbar,order);
        toolbar.addView(new Space(r),r.dp(6),1);
        direction=icon(toolbar,"Sort direction",R.drawable.ic_descending,()->sort(data.order,!data.descending));
        toolbar.addView(new Space(r),r.dp(6),1);
        icon(toolbar,"Refresh",R.drawable.ic_refresh,()->r.connect(r.prefs.getString("pair","")));
        list=new ListView(r);
        adapter=new ArrayAdapter<Catalog.Paper>(r,android.R.layout.simple_list_item_1,visible){
            @Override public View getView(int i,View recycled,ViewGroup parent){
                Catalog.Paper p=visible.get(i);
                LinearLayout box=r.stack(12);box.setBackground(r.shape(palette.tint,16));
                box.setMinimumHeight(r.dp(52));
                TextView title=r.text((p.number>0?p.number+". ":"")+p.title,17,palette.ink,true);
                title.setPadding(0,0,0,0);box.addView(title);
                StringJoiner info=new StringJoiner(" · ");
                if(!p.author.isEmpty())info.add(p.author);
                if(p.year>0)info.add(Integer.toString(p.year));
                if(!p.venue.isEmpty())info.add(p.venue);
                if(info.length()>0){
                    TextView byline=r.text(info.toString(),14,palette.muted,false);
                    byline.setPadding(0,r.dp(4),0,0);box.addView(byline);
                }
                return box;
            }
        };
        list.setAdapter(adapter);list.setDivider(null);list.setDividerHeight(r.dp(5));
        list.setOnItemClickListener((p,v,i,id)->{
            Catalog.Paper paper=visible.get(i);r.open(null,paper.id,paper.filename);
        });
        r.root.addView(list,new LinearLayout.LayoutParams(FILL,0,1));
        TextView empty=r.text(data.rows.isEmpty()?"No papers are available.":"No matches. Try a shorter search.",17,palette.muted,false);
        r.root.addView(empty,new LinearLayout.LayoutParams(FILL,0,1));list.setEmptyView(empty);
        pager=row();r.root.addView(pager,FILL,WRAP);
        previous=icon(pager,"Previous page",R.drawable.ic_back,()->go(data.page-1));
        pager.addView(new Space(r),r.dp(6),1);
        page=r.button("",0,false,this::pagePicker);page.setTypeface(r.mono);flexible(pager,page);
        pager.addView(new Space(r),r.dp(6),1);
        next=icon(pager,"Next page",R.drawable.ic_next,()->go(data.page+1));
        pickerIcon(order);pickerIcon(page);
        search.addTextChangedListener(new TextWatcher(){
            public void beforeTextChanged(CharSequence s,int a,int b,int c){}
            public void onTextChanged(CharSequence s,int a,int b,int c){}
            public void afterTextChanged(Editable s){
                String query=s.toString();
                if(query.trim().isEmpty()==data.query.trim().isEmpty())data.filter(query);
                else restore(r,data,query);
                r.libraryQuery=query;render();
            }
        });
        render();
    }
    static String preference(String query){return query.trim().isEmpty()?"browseOrder":"searchOrder";}
    static void restore(Reader r,Catalog data,String query){
        String name=preference(query);
        data.restore(query,r.prefs.getString(name,""),r.prefs.getBoolean(name+"Desc",true));
    }
    private void sort(Order field,boolean desc){
        String name=preference(data.query);
        r.prefs.edit().putString(name,field.name()).putBoolean(name+"Desc",desc).apply();
        data.sort(field,desc);render();
    }
    private void render(){
        int count=data.matches.size();
        r.header.setText("PC library · "+count+(count==1?" paper":" papers"));
        order.setText(data.order.label);order.setContentDescription("Sort by "+data.order.label);
        direction.setImageResource(data.descending?R.drawable.ic_descending:R.drawable.ic_ascending);
        direction.setContentDescription(data.descending?"Descending. Sort ascending":"Ascending. Sort descending");
        pager.setVisibility(data.pages()>1?View.VISIBLE:View.GONE);
        page.setText((data.page+1)+" / "+data.pages());
        page.setContentDescription("Choose page, "+(data.page+1)+" of "+data.pages());
        previous.setEnabled(data.page>0);next.setEnabled(data.page+1<data.pages());
        previous.setAlpha(previous.isEnabled()?1f:.4f);next.setAlpha(next.isEnabled()?1f:.4f);
        visible.clear();visible.addAll(data.current());adapter.notifyDataSetChanged();list.setSelection(0);
    }
    private void go(int i){if(i>=0&&i<data.pages()){data.page=i;render();}}
    private void sortPicker(){
        Dialog d=new Dialog(r);LinearLayout box=r.stack(18);box.setBackground(r.shape(palette.paper,28));
        box.addView(r.text("Sort by",22,palette.ink,true));
        for(Order field:data.fields){
            boolean selected=field==data.order;
            r.action(box,field.label,selected?R.drawable.ic_check:0,selected,()->{
                d.dismiss();sort(field,selected?data.descending:field==Order.NUMBER||field==Order.YEAR||field==Order.RELEVANCE);
            });
        }
        r.showMenu(d,box);
    }
    private void pagePicker(){
        Dialog d=new Dialog(r);LinearLayout box=r.stack(18);box.setBackground(r.shape(palette.paper,28));
        box.addView(r.text("Go to page",22,palette.ink,true));
        EditText number=new EditText(r);number.setInputType(InputType.TYPE_CLASS_NUMBER);
        r.styleField(number);number.setHint("1 – "+data.pages());number.setContentDescription("Page number");
        number.setText(Integer.toString(data.page+1));number.selectAll();box.addView(number);
        Runnable jump=()->{
            int n=0;try{n=Integer.parseInt(number.getText().toString());}catch(NumberFormatException ignored){}
            if(n<1||n>data.pages()){number.setError("Choose a page from 1 to "+data.pages());return;}
            d.dismiss();go(n-1);
        };
        number.setImeOptions(android.view.inputmethod.EditorInfo.IME_ACTION_GO);
        number.setOnEditorActionListener((v,id,event)->{jump.run();return true;});
        r.action(box,"Go to page",R.drawable.ic_page,true,jump);
        r.showMenu(d,box);
    }
}
