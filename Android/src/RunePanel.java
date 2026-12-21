package app.folioquest.reader;

import android.app.Dialog;
import android.animation.ValueAnimator;
import android.view.animation.DecelerateInterpolator;
import android.view.*;
import android.widget.*;

/**
 * Android leaf renderer for upstream Rune elements. The Rust side commits and
 * solves the whole panel in physical pixels. Flat children let Android keep its
 * normal selection toolbar, type scaling, gesture handling, and TalkBack nodes.
 */
final class RunePanel extends ViewGroup {
    static { System.loadLibrary("folioquest_android"); }
    static final int HOME=0,READING=1,NAV=2,TOOLS=3,SOURCE=4,SETTINGS=5,PAIR=6,RECALL=7;
    static final String ORIGINAL="original page";
    private final Reader reader;
    private final Dialog dialog;
    private final int scene;
    private String a,b,c;
    private final boolean flag;
    private int[] bounds;
    private EditText link;
    private MathProse passage;
    private TextView counter;
    private Button guide;
    private boolean updating;

    RunePanel(Reader r,int scene,String a,String b,String c,boolean flag,Dialog dialog){
        super(r);
        reader=r;this.dialog=dialog;this.scene=scene;
        this.a=a;this.b=b;this.c=c;this.flag=flag;
        compose(0);
    }
    private native void render(int scene,float density,int width,String a,String b,String c,boolean flag);
    private void compose(int width){
        render(scene,getResources().getDisplayMetrics().density,width,a,b,c,flag);
    }
    private int exact(int pixels){return MeasureSpec.makeMeasureSpec(pixels,MeasureSpec.EXACTLY);}
    private int measureLeaf(int index,int width){
        View child=getChildAt(index);
        child.measure(exact(width),MeasureSpec.UNSPECIFIED);
        return child.getMeasuredHeight();
    }
    private void place(int[] rectangles){bounds=rectangles;}
    MathProse passageView(){return passage;}
    boolean hasTextSelection(){return passage!=null&&passage.hasSelection();}
    boolean touchesGuide(MotionEvent event){
        if(guide==null)return false;
        android.graphics.Rect hit=new android.graphics.Rect();
        return guide.getGlobalVisibleRect(hit)&&hit.contains((int)event.getRawX(),(int)event.getRawY());
    }
    @Override protected void onMeasure(int w,int h){
        int width=Math.max(1,MeasureSpec.getSize(w));
        compose(width);
        for(int i=0;i<getChildCount();i++){
            int j=4*i;
            getChildAt(i).measure(exact(bounds[j+2]-bounds[j]),exact(bounds[j+3]-bounds[j+1]));
        }
        setMeasuredDimension(resolveSize(width,w),resolveSize(bounds[3],h));
    }
    @Override protected void onLayout(boolean changed,int left,int top,int right,int bottom){
        for(int i=0;i<getChildCount();i++){
            int j=4*i;
            getChildAt(i).layout(bounds[j],bounds[j+1],bounds[j+2],bounds[j+3]);
        }
    }
    private Button action(String label,int icon,boolean primary,Runnable run){
        return action(label,icon,primary,run,false);
    }
    private Button action(String label,int icon,boolean primary,Runnable run,boolean submenu){
        Button button=reader.button(label,icon,primary,()->{
            if(dialog!=null)dialog.dismiss();
            run.run();
        },true);
        if(scene==HOME)button.setIncludeFontPadding(false);
        if(scene==TOOLS||scene==SETTINGS){
            Reader r=reader;
            Palette p=r.palette;
            button.setIncludeFontPadding(false);
            button.setMinimumHeight(r.dp(52));
            button.setPaddingRelative(r.dp(14),r.dp(10),r.dp(14),r.dp(10));
            button.setCompoundDrawablePadding(r.dp(16));
            button.setTextColor(p.ink);
            button.setBackground(new android.graphics.drawable.RippleDrawable(
                android.content.res.ColorStateList.valueOf((p.accent&0xffffff)|0x22000000),
                null,r.shape(android.graphics.Color.WHITE,16)));
            if(submenu){
                android.graphics.drawable.Drawable arrow=r.getDrawable(R.drawable.ic_chevron_right).mutate();
                arrow.setTint(p.muted);
                arrow.setBounds(0,0,r.dp(18),r.dp(18));
                button.setCompoundDrawablesRelative(button.getCompoundDrawablesRelative()[0],null,arrow,null);
            }
        }
        return button;
    }
    private View menuHeader(String label){
        Reader r=reader;
        LinearLayout row=new LinearLayout(r);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setPaddingRelative(r.dp(14),0,0,r.dp(4));
        TextView heading=r.text(label,18,r.palette.accent,true);
        heading.setAccessibilityHeading(true);
        row.addView(heading,new LinearLayout.LayoutParams(0,LayoutParams.WRAP_CONTENT,1));
        boolean nested=scene==SETTINGS||b.equals("page");
        ImageButton close=new ImageButton(r);
        close.setImageResource(nested?R.drawable.ic_back:R.drawable.ic_x);
        close.setColorFilter(r.palette.ink);
        close.setContentDescription(nested?"Back to reading tools":"Close reading tools");
        close.setBackground(r.buttonBackground(false));
        close.setOnClickListener(v->dialog.cancel());
        row.addView(close,r.dp(48),r.dp(48));
        return row;
    }
    private Button navigation(String label,int direction){
        Reader r=reader;
        int glyph=direction<0?R.drawable.ic_back:direction>0?R.drawable.ic_next:R.drawable.ic_more;
        Button button=r.button(label,glyph,direction>0,()->{if(direction==0)r.more();else r.move(direction);});
        button.setPadding(r.dp(4),r.dp(10),r.dp(4),r.dp(10));
        CharSequence full=button.getText();
        int start=direction>0?full.length()-1:0;
        button.addOnLayoutChangeListener((v,l,t,right,bottom,ol,ot,or,ob)->{
            boolean fits=right-l>=r.dp(28)+button.getPaint().measureText(label+" ");
            if(fits!=(button.length()>1))button.setText(fits?full:full.subSequence(start,start+1));
        });
        return button;
    }
    // Install new content immediately. No delayed text swap can overwrite a
    // later tap. Only the optional figure action can change the child list.
    void changePassage(String progress,String body,String ref){
        boolean fade=!b.equals(body)&&ValueAnimator.areAnimatorsEnabled();
        passage.animate().cancel();
        passage.setAlpha(1f);
        reader.clearSelection(passage);
        a=progress;b=body;c=ref;
        if(ref.isEmpty()&&guide!=null){removeView(guide);guide=null;}
        updating=true;
        try{compose(0);}finally{updating=false;}
        requestLayout();
        if(fade){
            passage.setAlpha(.38f);
            passage.animate().alpha(1f).setDuration(150)
                .setInterpolator(new DecelerateInterpolator()).start();
        }
    }
    private void mount(String key,String value){
        if(updating){
            switch(key){
                case "counter":counter.setTag(value);counter.setText(value);return;
                case "body":passage.bind(value);return;
                case "guide":
                    if(guide==null)addView(leaf(key,value));
                    else{guide.setText(value);guide.setContentDescription(value);}
                    return;
                default:return;
            }
        }
        addView(leaf(key,value));
    }
    private View leaf(String key,String value){
        Reader r=reader;
        Palette p=r.palette;
        TextView view;
        switch(key){
            case "":return new Space(r);
            case "resume-card":case "passage-card":case "menu":
                View surface=new View(r);
                surface.setBackground(r.shape(key.equals("menu")?p.paper:p.tint,key.equals("passage-card")?34:28));
                return surface;
            case "heading":
                view=r.text(value,26,p.ink,true);view.setAccessibilityHeading(true);return view;
            case "eyebrow":
                view=r.text(value,15,p.accent,true);
                view.setIncludeFontPadding(false);view.setPadding(0,0,0,0);return view;
            case "title":return r.homeTitle(value);
            case "position":
                view=r.metadata(value,p.muted);
                view.setIncludeFontPadding(false);view.setPadding(0,r.dp(2),0,r.dp(6));return view;
            case "resume":return action(value,R.drawable.ic_resume,true,r::resumePaper);
            case "open":case "start":return action(value,R.drawable.ic_folder,key.equals("start"),r::pickPdf);
            case "recent":return action(value,R.drawable.ic_reread,false,r::recentMenu);
            case "library":
                Button library=action(value,R.drawable.ic_pc,false,r::openLibrary);
                if(flag)r.pcStatus.watch(library,state->{
                    String caption=value+" · "+state.label;
                    library.setText(caption);library.setContentDescription(caption);
                    library.setOnClickListener(v->{if(state==Library.Status.REPAIR)r.pair();else r.openLibrary();});
                });
                return library;
            case "disconnect":return action(value,R.drawable.ic_disconnect,false,r::disconnect);
            case "preferences":return action(value,R.drawable.ic_text_cursor,false,r::preferences,true);
            case "models":return action(value,R.drawable.ic_pc,false,()->Ask.settings(r),true);
            case "recap":return action(Ask.recapLabel(r),R.drawable.ic_reread,false,()->new Ask(r).recap());
            case "theme":return action(value,R.drawable.ic_palette,false,r::themeMenu,true);
            case "counter":counter=r.metadata(value,p.accent);r.bindContents(counter);return counter;
            case "body":case "comparison":
                view=new MathProse(r,value,r.size,p.ink,false);
                if(key.equals("body")){passage=(MathProse)view;r.enableSelection(view);}
                if(r.readingFont!=null)view.setTypeface(r.readingFont);
                view.setLineHeight(Math.round(view.getTextSize()*1.6f));return view;
            case "guide":return guide=action(value,R.drawable.ic_page,false,()->{
                if(ORIGINAL.equals(c))r.toggleOriginal();else r.guide(c);
            });
            case "source-label":view=r.metadata(value,p.muted);r.bindContents(view);return view;
            case "source":return r.originalPage(r.page);
            case "back":return navigation(value,-1);
            case "more":return navigation(value,0);
            case "next":return navigation(value,1);
            case "menu-title":return dialog==null?r.text(value,23,p.accent,true):menuHeader(value);
            case "section-rule":case "navigation-rule":
                FrameLayout divider=new FrameLayout(r);
                divider.setPadding(r.dp(14),r.dp(6),r.dp(14),r.dp(6));
                View line=new View(r);
                line.setBackgroundColor((p.muted&0xffffff)|0x45000000);
                divider.addView(line,LayoutParams.MATCH_PARENT,r.dp(1));
                return divider;
            case "document":
                view=r.text(value,16,p.muted,false);
                view.setPaddingRelative(r.dp(14),r.dp(8),r.dp(14),r.dp(8));
                return view;
            case "home":return action(value,R.drawable.ic_house,false,r::home);
            case "pick":return action(value,R.drawable.ic_folder,false,r::pickPdf);
            case "explain":return action(value,R.drawable.ic_lightbulb,false,()->new Ask(r).show());
            case "whole":case "parts":
                return action(value,key.equals("whole")?R.drawable.ic_passage:R.drawable.ic_parts,false,()->{
                    r.part=r.part<0?0:-1;r.changePassage();
                });
            case "recall":return action(value,R.drawable.ic_brain,false,()->r.recall(false));
            case "annotations":return action(value,R.drawable.ic_bookmark,false,r.annotations::list,true);
            case "contents":return action(value,R.drawable.ic_passage,false,r::contents,true);
            case "return-spot":return action(r.returnLabel(),R.drawable.ic_back,false,r::returnSpot);
            case "page":return action(value,R.drawable.ic_page,false,()->r.toolsMenu(true),true);
            case "settings":return action(value,R.drawable.ic_text_cursor,false,r::fontMenu,true);
            case "passage":return action(value,R.drawable.ic_passage,false,r::toggleOriginal);
            case "original":return action(value,R.drawable.ic_page,false,r::toggleOriginal);
            case "restart":return action(value,R.drawable.ic_reread,false,()->{
                boolean original=r.source;r.source=false;r.part=-1;r.pos=0;
                if(original)r.read();else r.changePassage();
            });
            case "font-size":view=r.metadata(value,p.muted);view.setPaddingRelative(r.dp(14),r.dp(12),0,r.dp(4));return view;
            case "larger":return action(value,R.drawable.ic_larger,false,()->r.resizeText(2));
            case "smaller":return action(value,R.drawable.ic_smaller,false,()->r.resizeText(-2));
            case "default-font":return action(value,r.readingFont==null?R.drawable.ic_check:R.drawable.ic_text_cursor,false,r::defaultFont);
            case "custom-font":return action(value,R.drawable.ic_folder,true,r::chooseFont);
            case "hint":return r.text(value,17,p.muted,false);
            case "scan":return action(value,R.drawable.ic_qr,true,r::scan);
            case "pair-link":link=r.pairingField(value);return link;
            case "check-link":return action(value,R.drawable.ic_link,false,()->r.confirmPair(link.getText().toString().trim()));
            case "answer":return r.recallField(value);
            case "compare":return action(value,R.drawable.ic_passage,true,r::compareRecall);
            default:throw new IllegalStateException("Unknown Rune element "+key);
        }
    }
}
