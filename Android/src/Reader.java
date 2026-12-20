package app.folioquest.reader;

import android.app.*;
import android.content.*;
import android.content.pm.ApplicationInfo;
import android.database.Cursor;
import android.graphics.*;
import android.graphics.drawable.GradientDrawable;
import android.graphics.pdf.PdfRenderer;
import android.graphics.pdf.content.PdfPageTextContent;
import android.net.Uri;
import android.os.*;
import android.provider.OpenableColumns;
import android.text.*;
import android.view.*;
import android.widget.*;
import java.io.*;
import java.security.*;
import java.util.*;
import java.util.concurrent.*;
import java.util.regex.*;
import org.json.*;
import com.google.mlkit.vision.barcode.common.Barcode;
import com.google.mlkit.vision.codescanner.GmsBarcodeScannerOptions;
import com.google.mlkit.vision.codescanner.GmsBarcodeScanning;

public final class Reader extends Activity {
    Palette palette;
    Bitmap bookIcon;
    static final int FILL=-1, WRAP=-2;
    final ExecutorService io=Executors.newSingleThreadExecutor();
    SharedPreferences prefs;
    Typeface font,readingFont,mono;
    String askKey="", askHost="";
    LinearLayout root;
    TextView header;
    volatile int generation;
    int page, count, pos, size, part=-1;
    String key="", title="", screen="";
    String libraryQuery="", pendingOrigin="";
    int originPage=-1, originPos, originPart, returnScroll;
    EditText recallAnswer;
    String draft="";
    boolean compared;
    List<String> passages;
    JSONArray papers;
    Library library;
    boolean source;
    File file;

    int dp(int i){return Math.round(getResources().getDisplayMetrics().density*i);}
    LinearLayout stack(int gap){
        LinearLayout box=new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setGravity(Gravity.CENTER_VERTICAL);
        box.setPadding(dp(gap),dp(gap),dp(gap),dp(gap));
        return box;
    }
    GradientDrawable shape(int color,int radius){
        GradientDrawable d=new GradientDrawable();
        d.setColor(color);d.setCornerRadius(dp(radius));
        if(palette.name.startsWith("High Contrast")&&(color==palette.soft||color==palette.tint))
            d.setStroke(dp(2),palette.ink);
        return d;
    }
    TextView text(String value,int sp,int color,boolean bold){
        TextView t=new TextView(this);
        t.setText(value); t.setTextColor(color); t.setTextSize(sp);
        t.setTypeface(Typeface.create(font,bold?700:450,false));
        t.setLineSpacing(0,1.17f);
        t.setPadding(0,dp(6),0,dp(6));return t;
    }
    TextView metadata(String label,int color){
        TextView view=text(label,14,color,true);
        view.setTypeface(mono);
        // Keep page and passage counts intact when a narrow card needs two rows.
        String[] groups=label.split(" +· +");
        if(groups.length>1)view.addOnLayoutChangeListener((v,l,t,r,b,ol,ot,or,ob)->{
            int available=r-l-view.getCompoundPaddingLeft()-view.getCompoundPaddingRight();
            if(available<=0)return;
            StringBuilder result=new StringBuilder();
            String row="";
            for(String group:groups){
                String candidate=row.isEmpty()?group:row+" · "+group;
                if(!row.isEmpty()&&Math.ceil(view.getPaint().measureText(candidate))>available){
                    result.append(row).append('\n');row=group;
                }else row=candidate;
            }
            String next=result.append(row).toString();
            if(!next.contentEquals(view.getText()))view.setText(next);
        });
        return view;
    }
    Button button(String name,int icon,boolean primary,Runnable click){
        return button(name,icon,primary,click,false);
    }
    private Button button(String name,int icon,boolean primary,Runnable click,boolean stacked){
        Button b=new Button(this); b.setAllCaps(false);
        b.setContentDescription(name);
        // Reserve the shared label inset for text-only rows.
        android.graphics.drawable.Drawable glyph=icon==0
            ? new android.graphics.drawable.ColorDrawable(Color.TRANSPARENT) : getDrawable(icon).mutate();
        if(icon!=0)glyph.setTint(primary?palette.onAccent:palette.accent);
        glyph.setBounds(0,0,dp(20),dp(20));
        if(stacked){
            b.setText(name);b.setGravity(Gravity.START|Gravity.CENTER_VERTICAL);
            b.setCompoundDrawablesRelative(glyph,null,null,null);
            b.setCompoundDrawablePadding(dp(10));
        }else{
            boolean trailing=icon==R.drawable.ic_next;
            SpannableString caption=new SpannableString(trailing?name+"\u00a0\ufffc":"\ufffc\u00a0"+name);
            int offset=trailing?caption.length()-1:0;
            caption.setSpan(new android.text.style.ImageSpan(glyph,android.text.style.ImageSpan.ALIGN_CENTER),
                offset,offset+1,Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
            b.setText(caption);
        }
        b.setStateListAnimator(null);b.setElevation(0f);b.setTranslationZ(0f);
        b.setBackgroundTintList(null);
        b.setTextSize(16);b.setTextColor(primary?palette.onAccent:palette.accent);
        b.setTypeface(Typeface.create(font,650,false));
        b.setBackground(new android.graphics.drawable.RippleDrawable(
            android.content.res.ColorStateList.valueOf((primary?palette.onAccent:palette.accent)&0xffffff|0x18000000),
            shape(primary?palette.accent:palette.soft,32),shape(Color.WHITE,32)));
        b.setPadding(dp(12),dp(10),dp(12),dp(10));b.setMinimumHeight(dp(50));
        b.setOnClickListener(v->click.run());return b;
    }
    void action(LinearLayout parent,String name,int icon,boolean primary,Runnable click){
        LinearLayout.LayoutParams p=new LinearLayout.LayoutParams(FILL,WRAP);
        p.topMargin=dp(10);parent.addView(button(name,icon,primary,click,true),p);
    }
    private void collectActions(View view,List<Button> buttons){
        if(view.getVisibility()!=View.VISIBLE||view instanceof AbsListView)return;
        if(view instanceof Button&&((Button)view).getCompoundDrawablesRelative()[0]!=null)buttons.add((Button)view);
        else if(view instanceof ViewGroup){
            ViewGroup group=(ViewGroup)view;
            for(int i=0;i<group.getChildCount();i++)collectActions(group.getChildAt(i),buttons);
        }
    }
    // All stacked rows share a center axis, including Resume inside the padded card.
    // Measure the text at the actual system scale and let long labels wrap after the icon.
    void alignActions(View scope){
        scope.getViewTreeObserver().addOnGlobalLayoutListener(()->{
            List<Button> buttons=new ArrayList<>();
            collectActions(scope,buttons);
            int widest=0,available=Integer.MAX_VALUE;
            for(Button b:buttons){
                int glyph=b.getCompoundDrawablesRelative()[0].getBounds().width()+b.getCompoundDrawablePadding();
                widest=Math.max(widest,glyph+(int)Math.ceil(b.getPaint().measureText(b.getText().toString())));
                available=Math.min(available,b.getWidth()-dp(24));
            }
            int column=Math.min(widest,available);
            for(Button b:buttons){
                int inset=Math.max(dp(12),(b.getWidth()-column)/2);
                if(inset!=b.getPaddingStart())b.setPaddingRelative(inset,dp(10),dp(12),dp(10));
            }
        });
    }
    void start(String state,String label){
        generation++;screen=state;root.removeAllViews();
        LinearLayout top=stack(0);top.setOrientation(LinearLayout.HORIZONTAL);
        ImageView icon=new ImageView(this);icon.setImageBitmap(bookIcon);
        top.addView(icon,dp(34),dp(34));
        header=text(label,19,label.equals("FolioQuest")?palette.wordmark:palette.accent,true);header.setMaxLines(1);header.setEllipsize(TextUtils.TruncateAt.END);
        header.setPadding(dp(10),0,0,0);top.addView(header,FILL,WRAP);
        root.addView(top,FILL,dp(56));
    }
    LinearLayout area(){
        ScrollView sc=new ScrollView(this); sc.setFillViewport(true);
        LinearLayout box=stack(0);sc.addView(box,FILL,WRAP);
        root.addView(sc,new LinearLayout.LayoutParams(FILL,0,1));return box;
    }
    void notice(String s){Toast.makeText(this,s,Toast.LENGTH_LONG).show();}
    interface Task{Runnable run()throws Exception;}
    interface PendingImport extends Runnable{void discard();}
    void work(String label,Task task){
        pendingOrigin=screen;
        start("busy","FolioQuest");area().addView(text(label,23,palette.accent,true));
        action(root,"Cancel",R.drawable.ic_back,false,this::returnFromWork);
        int g=generation;
        io.execute(()->{
            try{
                Runnable done=task.run();
                runOnUiThread(()->{
                    if(g==generation)done.run();
                    else if(done instanceof PendingImport)((PendingImport)done).discard();
                });
            }catch(Exception e){
                String msg=e instanceof SecurityException?"This PDF needs a password or permission.":
                    e instanceof java.net.SocketException || e instanceof java.net.SocketTimeoutException?
                    "Check your connection and the library bridge on your PC.":
                    e instanceof IOException && e.getMessage()!=null && e.getMessage().matches("[A-Za-z0-9 .]+")?
                    e.getMessage():"Could not open this document or connect to your library.";
                runOnUiThread(()->{if(g==generation){returnFromWork();notice(msg);}});
            }
        });
    }
    void returnFromWork(){
        if(pendingOrigin.equals("read"))read();
        else if(pendingOrigin.equals("pair"))pair();
        else if(pendingOrigin.equals("library"))list();
        else home();
    }
    @Override public void onCreate(Bundle saved){
        super.onCreate(saved);
        prefs=getSharedPreferences("reader",MODE_PRIVATE);
        palette=Palette.named(prefs.getString("theme","Paper"));
        font=Typeface.createFromAsset(getAssets(),"google-sans.ttf");
        mono=Typeface.create(Typeface.createFromAsset(getAssets(),"google-sans-mono.ttf"),600,false);
        if(prefs.getBoolean("customFont",false))readingFont=new Typeface.Builder(fontFile()).build();
        size=Math.max(16,Math.min(36,prefs.getInt("size",22)));
        root=stack(0);root.setBackgroundColor(palette.paper);
        root.setOnApplyWindowInsetsListener((v,w)->{
            Insets inset=w.getInsets(WindowInsets.Type.systemBars()|WindowInsets.Type.ime()|WindowInsets.Type.displayCutout());
            v.setPadding(inset.left+dp(16),inset.top,inset.right+dp(16),inset.bottom+dp(12));return w;
        });
        setContentView(root);
        alignActions(root);
        applyPalette();
        getOnBackInvokedDispatcher().registerOnBackInvokedCallback(0,()->{
            if(screen.equals("home"))finish();
            else if(screen.equals("busy"))returnFromWork();
            else if(screen.equals("guide")||screen.equals("recall"))returnToPassage();
            else if(screen.equals("read")&&source)toggleOriginal();
            else if(screen.equals("read")&&part>=0){part=-1;read();}
            else home();
        });
        Uri u=getIntent().getData();
        if(saved!=null&&saved.getBoolean("reading")){
            draft=saved.getString("draft","");
            compared=saved.getBoolean("compared");
            returnScroll=saved.getInt("returnScroll");
            resumePaper(saved.getBoolean("recall"));
        }
        else if(u!=null&&"content".equals(u.getScheme()))open(u,null,null);
        else home();
    }
    @Override protected void onDestroy(){generation++;io.shutdownNow();super.onDestroy();}
    @Override protected void onSaveInstanceState(Bundle b){
        if(screen.equals("recall")&&recallAnswer!=null){
            b.putBoolean("recall",true);b.putString("draft",recallAnswer.getText().toString());
            b.putBoolean("compared",compared);b.putInt("returnScroll",returnScroll);
        }
        b.putBoolean("reading",screen.equals("read")||screen.equals("guide")||screen.equals("recall"));super.onSaveInstanceState(b);
    }
    void applyPalette(){
        bookIcon=BookIcon.render(palette,dp(34));
        Launcher.update(this,palette);
        root.setBackgroundColor(palette.paper);
        int mask=WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS|WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;
        getWindow().getInsetsController().setSystemBarsAppearance(palette.dark?0:mask,mask);
    }
    void themeMenu(){
        Dialog picker=new Dialog(this);
        LinearLayout choices=stack(16);choices.setBackground(shape(palette.paper,28));
        choices.addView(text("Theme",23,palette.ink,true));
        for(Palette choice:Palette.ALL){
            LinearLayout row=stack(10);row.setOrientation(LinearLayout.HORIZONTAL);
            row.setContentDescription(choice.name);row.setSelected(choice==palette);
            GradientDrawable bg=shape(choice.soft,18);
            if(choice==palette)bg.setStroke(dp(2),choice.accent);
            row.setBackground(bg);
            View sample=new View(this);sample.setBackground(shape(choice.accent,16));
            row.addView(sample,dp(24),dp(24));
            TextView name=text(choice.name,16,choice.ink,choice==palette);
            name.setPadding(dp(12),0,dp(6),0);
            row.addView(name,new LinearLayout.LayoutParams(0,WRAP,1));
            if(choice==palette){
                ImageView check=new ImageView(this);
                check.setImageResource(R.drawable.ic_check);check.setColorFilter(choice.accent);
                row.addView(check,dp(20),dp(20));
            }
            row.setMinimumHeight(dp(48));
            row.setOnClickListener(v->{
                picker.dismiss();palette=choice;
                prefs.edit().putString("theme",choice.name).apply();applyPalette();
                if(screen.equals("read"))read();else home();
            });
            LinearLayout.LayoutParams params=new LinearLayout.LayoutParams(FILL,WRAP);
            params.topMargin=dp(5);choices.addView(row,params);
        }
        if(screen.equals("read"))picker.setOnCancelListener(d->{if(source||passages.isEmpty())more();else fontMenu();});
        showMenu(picker,choices);
    }
    void styleField(EditText field){
        field.setMinimumHeight(dp(48));
        field.setTextColor(palette.ink);field.setHintTextColor(palette.muted);
        field.setHighlightColor(0x44000000|(palette.accent&0xffffff));
        if(field.getTextCursorDrawable()!=null)field.getTextCursorDrawable().mutate().setTint(palette.accent);
        field.setBackground(shape(palette.soft,14));
        field.setPadding(dp(14),dp(14),dp(14),dp(14));field.setTypeface(font);
    }
    private TextView homeTitle(String label){
        TextView heading=text(label,23,palette.ink,true);
        heading.setAccessibilityHeading(true);
        heading.setIncludeFontPadding(false);
        heading.setBreakStrategy(Layout.BREAK_STRATEGY_BALANCED);
        heading.setHyphenationFrequency(Layout.HYPHENATION_FREQUENCY_NONE);
        heading.setLineHeight(Math.round(heading.getTextSize()*1.3f));
        heading.setMaxLines(3);heading.setEllipsize(TextUtils.TruncateAt.END);
        heading.setCompoundDrawablePadding(dp(8));
        // An exceptionally long filename must not push Resume off the first screen.
        heading.addOnLayoutChangeListener((v,l,t,r,b,ol,ot,or,ob)->{
            Layout layout=heading.getLayout();
            if(layout==null||layout.getLineCount()==0||heading.isClickable()||
                layout.getEllipsisCount(layout.getLineCount()-1)==0)return;
            heading.setMinimumHeight(dp(48));
            heading.setFocusable(true);
            titleToggle(heading,false);
            heading.setOnClickListener(view->titleToggle(heading,heading.getMaxLines()==3));
        });
        return heading;
    }
    private void titleToggle(TextView heading,boolean expanded){
        android.graphics.drawable.Drawable arrow=getDrawable(expanded?R.drawable.ic_chevron_up:R.drawable.ic_chevron_down).mutate();
        arrow.setTint(palette.accent);
        heading.setCompoundDrawablesRelativeWithIntrinsicBounds(null,null,arrow,null);
        // Recompute the last line after reserving the chevron's width on the first layout.
        heading.setEllipsize(null);
        heading.setMaxLines(expanded?Integer.MAX_VALUE:3);
        if(!expanded)heading.setEllipsize(TextUtils.TruncateAt.END);
        heading.setStateDescription(expanded?"Expanded":"Collapsed");
    }
    private void homeAction(LinearLayout group,String label,int icon,boolean primary,Runnable run){
        Button item=button(label,icon,primary,run,true);
        item.setIncludeFontPadding(false);
        LinearLayout.LayoutParams params=new LinearLayout.LayoutParams(FILL,WRAP);
        params.topMargin=dp(8);
        group.addView(item,params);
    }
    void pickPdf(){
        startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT)
            .addCategory(Intent.CATEGORY_OPENABLE).setType("application/pdf"),1);
    }
    void home(){
        start("home","FolioQuest");
        LinearLayout viewport=area();
        viewport.setGravity(Gravity.CENTER);
        LinearLayout box=new LinearLayout(this){
            @Override protected void onMeasure(int width,int height){
                int available=Math.min(MeasureSpec.getSize(width),dp(520));
                super.onMeasure(MeasureSpec.makeMeasureSpec(available,MeasureSpec.EXACTLY),height);
            }
        };
        box.setOrientation(LinearLayout.VERTICAL);
        box.setPadding(0,dp(8),0,dp(8));
        viewport.addView(box,FILL,WRAP);
        RecentPapers history=history();
        boolean recent=!history.keys.isEmpty();
        if(recent&&!history.keys.get(0).equals(prefs.getString("key","")))saveHistory(history,prefs.edit());
        if(recent){
            LinearLayout card=stack(18);card.setBackground(shape(palette.tint,28));
            TextView label=text("Continue reading",15,palette.accent,true);
            label.setIncludeFontPadding(false);label.setPadding(0,0,0,0);
            card.addView(label);
            String id=history.keys.get(0);
            card.addView(homeTitle(paperName(id)),FILL,WRAP);
            TextView progress=metadata(position(id),palette.muted);
            progress.setIncludeFontPadding(false);
            progress.setPadding(0,dp(2),0,dp(6));
            card.addView(progress,FILL,WRAP);
            homeAction(card,"Resume",R.drawable.ic_resume,true,this::resumePaper);
            box.addView(card,FILL,WRAP);
        }else{
            TextView heading=text("Choose a paper",26,palette.ink,true);
            heading.setAccessibilityHeading(true);
            box.addView(heading);
        }
        homeAction(box,"Open a PDF",R.drawable.ic_folder,!recent,this::pickPdf);
        if(recent)homeAction(box,"Recent papers",R.drawable.ic_reread,false,this::recentMenu);
        homeAction(box,"PC library",R.drawable.ic_pc,false,()->{
            if(library!=null)list();else if(prefs.contains("pair"))connect(prefs.getString("pair",""));else pair();
        });
        if(prefs.contains("pair"))homeAction(box,"Disconnect PC",R.drawable.ic_disconnect,false,()->{
            Dialog d=new Dialog(this);LinearLayout panel=stack(18);panel.setBackground(shape(palette.paper,28));
            panel.addView(text("Disconnect PC?",22,palette.ink,true));
            panel.addView(text("Offline papers stay on this phone. You’ll need the pairing link to reconnect.",17,palette.muted,false));
            action(panel,"Keep connection",R.drawable.ic_back,true,d::dismiss);
            action(panel,"Disconnect",R.drawable.ic_disconnect,false,()->{
                d.dismiss();prefs.edit().remove("pair").apply();library=null;papers=null;libraryQuery="";home();
            });
            showMenu(d,panel);
        });
        homeAction(box,"Theme",R.drawable.ic_palette,false,this::themeMenu);
    }
    @Override protected void onActivityResult(int req,int result,Intent data){
        super.onActivityResult(req,result,data);
        if(result!=RESULT_OK||data==null||data.getData()==null)return;
        if(req==1)open(data.getData(),null,null);
        else if(req==2)importFont(data.getData());
    }
    File fontFile(){return new File(getFilesDir(),"reading-font");}
    void importFont(Uri uri){
        int g=generation;
        io.execute(()->{
            File temp=new File(getFilesDir(),"reading-font.tmp");
            try{
                try(InputStream in=getContentResolver().openInputStream(uri);OutputStream out=new FileOutputStream(temp)){
                    Library.copy(in,out,16*1024*1024);
                }
                Typeface loaded=new Typeface.Builder(temp).build();
                if(loaded==null||!temp.renameTo(fontFile()))throw new IOException();
                runOnUiThread(()->{
                    readingFont=loaded;
                    prefs.edit().putBoolean("customFont",true).apply();
                    if(generation==g&&screen.equals("read"))read();
                });
            }catch(Exception e){
                runOnUiThread(()->notice("Choose a valid TTF or OTF font up to 16 MB."));
            }finally{temp.delete();}
        });
    }
    void fontMenu(){
        Dialog picker=new Dialog(this);
        LinearLayout content=stack(18);content.setBackground(shape(palette.paper,28));
        content.addView(text("Reading settings",23,palette.accent,true));
        action(content,"Theme",R.drawable.ic_palette,false,()->{picker.dismiss();themeMenu();});
        content.addView(metadata("Text size · "+size+" sp",palette.ink));
        for(int d:new int[]{2,-2})if(size+d>=16&&size+d<=36)action(content,d>0?"Larger text":"Smaller text",d>0?R.drawable.ic_larger:R.drawable.ic_smaller,false,()->{
            picker.dismiss();size+=d;prefs.edit().putInt("size",size).apply();read();
        });
        content.addView(text("Use Google Sans or select a font file such as Verdana from your phone.",16,palette.muted,false));
        action(content,"Google Sans",readingFont==null?R.drawable.ic_check:R.drawable.ic_text_cursor,false,()->{
            picker.dismiss();readingFont=null;prefs.edit().remove("customFont").apply();fontFile().delete();read();
        });
        action(content,"Choose font file",R.drawable.ic_folder,true,()->{
            picker.dismiss();
            startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT)
                .addCategory(Intent.CATEGORY_OPENABLE).setType("*/*"),2);
        });
        picker.setOnCancelListener(d->more());
        showMenu(picker,content);
    }
    void pair(){
        start("pair","PC library");
        LinearLayout box=area();
        box.addView(text("Connect to your PC",26,palette.ink,true));
        box.addView(text("Scan the QR code on your PC or paste your private Tailscale or OpenTunnel link.",17,palette.muted,false));
        action(box,"Scan QR",R.drawable.ic_qr,true,this::scan);
        EditText link=new EditText(this);link.setHint("Pairing link");link.setHintTextColor(palette.muted);link.setSingleLine();
        link.setInputType(InputType.TYPE_CLASS_TEXT|InputType.TYPE_TEXT_VARIATION_PASSWORD);
        link.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO);
        link.setSaveEnabled(false);
        styleField(link);box.addView(link);
        action(box,"Check link",R.drawable.ic_link,false,()->confirmPair(link.getText().toString().trim()));
    }
    void scan(){
        String fallback="Scanner unavailable. Paste your pairing link instead.";
        try{
            GmsBarcodeScannerOptions opts=new GmsBarcodeScannerOptions.Builder()
                .setBarcodeFormats(Barcode.FORMAT_QR_CODE).build();
            GmsBarcodeScanning.getClient(this,opts).startScan()
                .addOnSuccessListener(barcode->{
                    if(!isFinishing()&&!isDestroyed()&&screen.equals("pair"))confirmPair(barcode.getRawValue());
                })
                .addOnFailureListener(e->{if(!isDestroyed())notice(fallback);});
        }catch(RuntimeException missing){notice(fallback);}
    }
    void confirmPair(String link){
        try{
            Library candidate=new Library(link==null?"":link,(getApplicationInfo().flags&ApplicationInfo.FLAG_DEBUGGABLE)!=0);
            String address=candidate.destination();
            String route=address.startsWith("https://")?"OpenTunnel will relay library traffic. ":"";
            Dialog confirm=new Dialog(this);
            LinearLayout panel=stack(18);panel.setBackground(shape(palette.paper,28));
            panel.addView(text("Connect to this library?",22,palette.ink,true));
            panel.addView(text(route+"Check that this address matches the one on your PC.\n\n"+address,17,palette.ink,false));
            action(panel,"Connect",R.drawable.ic_link,true,()->{confirm.dismiss();connect(link);});
            action(panel,"Cancel",R.drawable.ic_back,false,confirm::dismiss);
            showMenu(confirm,panel);
        }catch(IOException bad){notice("Use a valid FolioQuest pairing link from your PC.");}
    }
    void connect(String link){
        work("Loading titles…",()->{
            Library l=new Library(link,(getApplicationInfo().flags&ApplicationInfo.FLAG_DEBUGGABLE)!=0);
            JSONArray rows=l.list();
            return ()->{library=l;papers=rows;prefs.edit().putString("pair",link).apply();list();};
        });
    }
    void list(){
        start("library",papers.length()+" papers");
        EditText search=new EditText(this);search.setSingleLine();search.setHint("Search titles");search.setHintTextColor(palette.muted);
        styleField(search);root.addView(search);
        ListView list=new ListView(this);
        ArrayList<JSONObject> hits=new ArrayList<>();
        ArrayAdapter<JSONObject> adapter=new ArrayAdapter<JSONObject>(this,android.R.layout.simple_list_item_1,hits){
            @Override public View getView(int i,View recycled,ViewGroup p){
                TextView t=text(hits.get(i).optString("title"),17,palette.ink,true);
                t.setMinimumHeight(dp(48));t.setBackground(shape(palette.soft,12));t.setPadding(dp(14),dp(16),dp(14),dp(16));return t;
            }};
        list.setAdapter(adapter);list.setDividerHeight(dp(4));
        list.setOnItemClickListener((p,v,i,id)->{
            JSONObject row=hits.get(i);open(null,row.optString("id"),row.optString("title"));
        });
        root.addView(list,new LinearLayout.LayoutParams(FILL,0,1));
        TextView empty=text(papers.length()==0?"No papers are available.":"No matching papers. Try a shorter title.",17,palette.muted,false);
        root.addView(empty,new LinearLayout.LayoutParams(FILL,0,1));list.setEmptyView(empty);
        search.addTextChangedListener(new TextWatcher(){
            public void beforeTextChanged(CharSequence s,int a,int b,int c){}
            public void onTextChanged(CharSequence s,int a,int b,int c){}
            public void afterTextChanged(Editable s){
                libraryQuery=s.toString();
                hits.clear();String q=s.toString().toLowerCase(Locale.ROOT);
                for(int i=0;i<papers.length();i++){
                    JSONObject row=papers.optJSONObject(i);
                    if(row!=null&&row.optString("title").toLowerCase(Locale.ROOT).contains(q))hits.add(row);
                }
                adapter.notifyDataSetChanged();
            }});
        search.setText(libraryQuery);search.setSelection(search.length());
        action(root,"Refresh",R.drawable.ic_refresh,false,()->connect(prefs.getString("pair","")));
    }
    RecentPapers history(){
        return new RecentPapers(getFilesDir(),prefs.getString("key",""),prefs.getString("recent",""));
    }
    String paperName(String id){
        return prefs.getString(id+"title",id.equals(prefs.getString("key",""))?prefs.getString("title","PDF"):"PDF");
    }
    String position(String id){
        int total=prefs.getInt(id+"count",0),p=prefs.getInt(id+"pos",-1),piece=prefs.getInt(id+"part",-1);
        String label="Page "+(prefs.getInt(id+"page",0)+1)+(total>0?" of "+total:"");
        if(p==-2||prefs.getBoolean(id+"source",false))return label+" · Original page";
        return label+(p>=0?" · Passage "+(p+1):"")+(piece>=0?" · Part "+(piece+1):"");
    }
    void saveHistory(RecentPapers h,SharedPreferences.Editor editor){
        editor.putString("recent",h.order());
        if(h.keys.isEmpty())editor.remove("key").remove("title");
        else{
            String newest=h.keys.get(0);
            editor.putString("key",newest).putString("title",paperName(newest));
        }
        editor.apply();
    }
    void remember(String id,String label){
        RecentPapers h=history();
        SharedPreferences.Editor editor=prefs.edit();
        for(String old:h.keys)editor.putString(old+"title",paperName(old));
        h.promote(id);
        for(String dropped:h.trim()){
            if(!h.removeCopy(dropped))notice("Could not remove an older offline copy.");
            editor.remove(dropped+"title");
        }
        editor.putString(id+"title",label).putString("key",id).putString("title",label)
            .putString("recent",h.order()).apply();
        resumePaper();
    }
    void recentMenu(){
        Dialog d=new Dialog(this);
        LinearLayout panel=stack(18);panel.setBackground(shape(palette.paper,28));
        panel.addView(text("Recent papers",23,palette.accent,true));
        panel.addView(text("Tap a title to continue offline.",16,palette.muted,false));
        for(String id:history().keys){
            String label=paperName(id);
            LinearLayout row=stack(0);row.setOrientation(LinearLayout.HORIZONTAL);
            row.setGravity(Gravity.CENTER_VERTICAL);
            LinearLayout item=stack(12);item.setBackground(shape(palette.soft,18));
            TextView name=text(label,17,palette.ink,true);
            name.setMaxLines(3);name.setEllipsize(TextUtils.TruncateAt.END);item.addView(name);
            item.addView(metadata(position(id),palette.muted));
            item.setFocusable(true);item.setOnClickListener(v->{d.dismiss();remember(id,label);});
            row.addView(item,new LinearLayout.LayoutParams(0,WRAP,1));
            ImageButton remove=new ImageButton(this);
            remove.setImageResource(R.drawable.ic_x);remove.setColorFilter(palette.accent);
            remove.setBackgroundResource(android.R.drawable.list_selector_background);
            remove.setContentDescription("Remove "+label+" from recent papers");
            remove.setOnClickListener(v->{d.dismiss();confirmRemoval(id);});
            row.addView(remove,dp(50),dp(50));
            LinearLayout.LayoutParams params=new LinearLayout.LayoutParams(FILL,WRAP);
            params.topMargin=dp(8);panel.addView(row,params);
        }
        action(panel,"Clear recent papers",R.drawable.ic_x,false,()->{d.dismiss();confirmRemoval(null);});
        showMenu(d,panel);
    }
    void confirmRemoval(String id){
        Dialog d=new Dialog(this);
        LinearLayout panel=stack(18);panel.setBackground(shape(palette.paper,28));
        panel.addView(text(id==null?"Clear all recent papers?":"Remove this paper?",22,palette.ink,true));
        if(id!=null)panel.addView(text(paperName(id),17,palette.ink,false));
        panel.addView(text("This deletes offline copies and saved positions from this phone. Original PDFs stay where they are.",16,palette.muted,false));
        d.setOnCancelListener(v->recentMenu());
        action(panel,"Cancel",R.drawable.ic_back,true,d::cancel);
        action(panel,id==null?"Clear all":"Remove",R.drawable.ic_x,false,()->{
            RecentPapers h=history();
            SharedPreferences.Editor editor=prefs.edit();
            for(String target:new ArrayList<>(h.keys)){
                if(id!=null&&!target.equals(id))continue;
                if(!h.removeCopy(target)){notice("Could not remove an offline copy.");continue;}
                for(String field:new String[]{"title","page","count","pos","part","source"})editor.remove(target+field);
            }
            saveHistory(h,editor);d.dismiss();home();
            if(!h.keys.isEmpty())recentMenu();
        });
        showMenu(d,panel);
    }
    File last(){return new File(getFilesDir(),prefs.getString("key","empty")+".pdf");}
    void open(Uri uri,String id,String name){
        Library server=library;
        work("Opening paper…",()->{
            File tmp=File.createTempFile("paper",".tmp",getFilesDir());
            MessageDigest hash=MessageDigest.getInstance("SHA-256");
            String filename=name==null?"Document":name;
            boolean staged=false;
            try{
                try(OutputStream out=new DigestOutputStream(new FileOutputStream(tmp),hash)){
                    if(uri!=null){
                        try(Cursor cur=getContentResolver().query(uri,new String[]{OpenableColumns.DISPLAY_NAME},null,null,null)){
                            if(cur!=null&&cur.moveToFirst()&&!cur.isNull(0))filename=cur.getString(0);
                        }catch(RuntimeException ignored){}
                        try(InputStream in=getContentResolver().openInputStream(uri)){Library.copy(in,out,256*1024*1024);}
                    }else server.pdf(id,out);
                }
                try(PdfRenderer pdf=renderer(tmp)){if(pdf.getPageCount()==0)throw new IOException("Empty PDF.");}
                String digest=android.util.Base64.encodeToString(hash.digest(),11);
                File dest=new File(getFilesDir(),digest+".pdf");
                String label=filename.replaceFirst("(?i)\\.pdf$","");
                staged=true;
                return new PendingImport(){
                    public void discard(){tmp.delete();}
                    public void run(){
                        if(!tmp.renameTo(dest)){
                            discard();returnFromWork();notice("Could not save this PDF.");return;
                        }
                        remember(digest,label.isEmpty()?"PDF":label);
                    }
                };
            }finally{if(!staged)tmp.delete();}
        });
    }
    PdfRenderer renderer(File f)throws IOException{
        ParcelFileDescriptor fd=ParcelFileDescriptor.open(f,ParcelFileDescriptor.MODE_READ_ONLY);
        try{return new PdfRenderer(fd);}catch(IOException|RuntimeException ex){fd.close();throw ex;}
    }
    void resumePaper(){
        resumePaper(false);
    }
    void resumePaper(boolean resumeRecall){
        key=prefs.getString("key","");title=prefs.getString("title","PDF");file=last();
        source=prefs.getBoolean(key+"source",false);originPage=-1;
        load(prefs.getInt(key+"page",0),prefs.getInt(key+"pos",-1),prefs.getInt(key+"part",-1),resumeRecall);
    }
    // PDF text can alternate left and right column lines. A clear, persistent
    // center gutter between two blocks is a cue to preserve the original page.
    boolean hasColumns(PdfRenderer.Page pg){
        int w=500,h=Math.max(1,Math.min(900,Math.round(500f*pg.getHeight()/pg.getWidth())));
        Bitmap sample=Bitmap.createBitmap(w,h,Bitmap.Config.ARGB_8888);
        try{
            sample.eraseColor(Color.WHITE);
            pg.render(sample,null,null,PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY);
            int[] row=new int[w];int paired=0,cross=0;
            for(int y=h/10;y<h*9/10;y++){
                sample.getPixels(row,0,w,0,y,w,1);
                int left=0,right=0,middle=0;
                for(int x=30;x<470;x++){
                    if(Color.green(row[x])>=195)continue;
                    if(x<244)left++;else if(x>=256)right++;else middle++;
                }
                if(left>=8 && right>=8){paired++;if(middle>0)cross++;}
            }
            return paired>32 && cross*12<paired;
        }finally{sample.recycle();}
    }
    void load(int n,int at){
        load(n,source&&originPage==n?originPos:at,-1,false);
    }
    void load(int n,int at,int restorePart,boolean resumeRecall){
        File f=file;
        work("Reading page "+(n+1)+"…",()->{
            try(PdfRenderer pdf=renderer(f);PdfRenderer.Page pg=pdf.openPage(n)){
                int total=pdf.getPageCount();
                StringBuilder raw=new StringBuilder();
                try{for(PdfPageTextContent chunk:pg.getTextContents())raw.append(chunk.getText()).append('\n');}
                catch(RuntimeException ignored){}
                List<String> items=Passages.parsePage(raw.toString(),n+1);
                if(raw.length()>250 && hasColumns(pg))items.clear();
                int index=at;
                if(at==-1&&n==0)for(int j=0;j+1<items.size();j++){
                    if(items.get(j).equals("Abstract")){index=j+1;break;}
                }
                int chosen=Math.max(0,Math.min(index,items.size()-1));
                return ()->{
                    page=n;pos=chosen;count=total;passages=items;part=-1;
                    if(!source&&!items.isEmpty()&&restorePart>=0&&restorePart<pieces().length)part=restorePart;
                    read();
                    if(resumeRecall&&!items.isEmpty())recall(true);
                };
            }
        });
    }
    String[] pieces(){
        List<String> chunks=new ArrayList<>();
        StringBuilder words=new StringBuilder();int n=0;
        for(String word:passages.get(pos).split(" ")){
            if(n>=10 || (n>=4&&word.matches("while|because|which|and|but|although"))){
                chunks.add(words.toString());words.setLength(0);n=0;
            }
            if(n++>0) words.append(' ');
            words.append(word);
        }
        if(n>0)chunks.add(words.toString());
        return chunks.toArray(new String[0]);
    }
    void guide(String name){
        returnScroll=root.getChildAt(1).getScrollY();
        int origin=page;
        File f=file;
        start("guide","FolioQuest");
        area().addView(text("Finding "+name+"…",19,palette.accent,true));
        action(root,"Return to passage",R.drawable.ic_back,true,this::returnToPassage);
        int g=generation;
        io.execute(()->{
            Figures match=new Figures(name,origin);
            try(PdfRenderer pdf=renderer(f)){
                int total=pdf.getPageCount();
                for(int step=0;step<total*2 && generation==g;step++){
                    int n=origin+(step%2==1?(step+1)/2:-step/2);
                    if(n<0||n>=total)continue;
                    try(PdfRenderer.Page pg=pdf.openPage(n)){
                        StringBuilder raw=new StringBuilder();
                        for(PdfPageTextContent chunk:pg.getTextContents())raw.append(chunk.getText()).append('\n');
                        match.inspect(n,raw.toString());
                    }catch(RuntimeException ignored){}
                    if(!match.caption.isEmpty()&&(!match.description.isEmpty()||step>=4))break;
                }
            }catch(IOException|RuntimeException ignored){}
            runOnUiThread(()->{if(g==generation)showGuide(match);});
        });
    }
    void showGuide(Figures match){
        start("guide","FolioQuest");
        LinearLayout box=area();
        box.addView(metadata(match.name+" · Page "+(match.page+1)+" · Tap to zoom",palette.accent));
        if(match.caption.isEmpty())box.addView(text("No matching caption found. Showing the current page.",16,palette.muted,false));
        else box.addView(text(match.caption,Math.min(size,22),palette.ink,false));
        original(box,match.page);
        if(!match.description.isEmpty()){
            box.addView(metadata("In the paper · Page "+(match.descriptionPage+1),palette.accent));
            box.addView(text(match.description,Math.min(size,22),palette.ink,false));
        }
        box.addView(text(match.name.startsWith("Table")?
            "Pick one column. What does it measure, and how does it differ across rows?":
            "Start with the labels. Which detail in the image helps explain the passage?",17,palette.muted,false));
        if(!match.caption.isEmpty()||!match.description.isEmpty())
            action(box,"Explain the text",0,false,()->new Ask(this,match).show());
        action(root,"Return to passage",R.drawable.ic_back,true,this::returnToPassage);
    }
    void original(LinearLayout box,int n){
            ImageView img=new ImageView(this);img.setAdjustViewBounds(true);
            box.addView(img,FILL,WRAP);
            img.setContentDescription("Tap to zoom the original page");
            int g=generation;File f=file;
            io.execute(()->{
                try(PdfRenderer pdf=renderer(f);PdfRenderer.Page pg=pdf.openPage(n)){
                    float scale=2200f/Math.max(pg.getWidth(),pg.getHeight());
                    Bitmap bitmap=Bitmap.createBitmap(Math.max(1,(int)(pg.getWidth()*scale)),Math.max(1,(int)(pg.getHeight()*scale)),Bitmap.Config.ARGB_8888);
                    bitmap.eraseColor(Color.WHITE);pg.render(bitmap,null,null,PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY);
                    runOnUiThread(()->{if(g==generation){
                        img.setImageBitmap(bitmap);
                        img.setOnClickListener(v->new Lightbox(this,bitmap,n+1).show());
                    }});
                }catch(Exception e){runOnUiThread(()->{if(g==generation)notice("Unable to render this page.");});}
            });
    }
    private void enableSelection(TextView body){
        body.setTextIsSelectable(true);
        body.setHighlightColor(0x44000000|(palette.accent&0xffffff));
        // Use the native handles and toolbar without handing paper text to a classifier.
        body.setTextClassifier(android.view.textclassifier.TextClassifier.NO_OP);
        int explain=View.generateViewId();
        body.setCustomSelectionActionModeCallback(new ActionMode.Callback(){
            @Override public boolean onCreateActionMode(ActionMode mode,Menu menu){
                menu.add(Menu.NONE,explain,0,"Explain selection").setShowAsAction(MenuItem.SHOW_AS_ACTION_ALWAYS);
                return true;
            }
            @Override public boolean onPrepareActionMode(ActionMode mode,Menu menu){return false;}
            @Override public void onDestroyActionMode(ActionMode mode){}
            @Override public boolean onActionItemClicked(ActionMode mode,MenuItem item){
                if(item.getItemId()!=explain)return false;
                int start=body.getSelectionStart(),end=body.getSelectionEnd();
                if(start<0||end<0||start==end)return false;
                String text=body.getText().subSequence(Math.min(start,end),Math.max(start,end)).toString().trim();
                if(text.isEmpty()){notice("Select some words to explain.");return true;}
                mode.finish();
                Ask.forSelection(Reader.this,text).show();
                return true;
            }
        });
    }
    void read(){
        start("read","FolioQuest");
        // A scan has no passage index. Keep the user's reading mode for the next text page.
        prefs.edit().putInt(key+"page",page).putInt(key+"count",count).putInt(key+"pos",passages.isEmpty()?-2:pos)
            .putBoolean(key+"source",source).putInt(key+"part",part).apply();
        LinearLayout box=area();
        if(source||passages.isEmpty()){
            box.addView(metadata("Page "+(page+1)+" of "+count+(passages.isEmpty()?" · Original page":""),palette.muted));
            original(box,page);
        }else{
            LinearLayout card=stack(22);card.setBackground(shape(palette.tint,34));
            String label="Page "+(page+1)+" of "+count+" · "+(part>=0?"Part "+(part+1)+" of "+pieces().length:"Passage "+(pos+1)+" of "+passages.size());
            card.addView(metadata(label,palette.accent));
            TextView body=text(part>=0?pieces()[part]:passages.get(pos),size,palette.ink,false);
            enableSelection(body);
            if(readingFont!=null)body.setTypeface(readingFont);
            body.setLineHeight(Math.round(body.getTextSize()*1.6f));card.addView(body);box.addView(card);
            String ref=Figures.link(passages.get(pos));
            if(ref!=null)action(box,"View "+ref,R.drawable.ic_page,false,()->guide(ref));
        }
        LinearLayout bar=stack(0);bar.setOrientation(LinearLayout.HORIZONTAL);bar.setPadding(0,dp(10),0,0);
        for(int i=-1;i<=1;i++){
            int dir=i;Button b=button(i==-1?"Back":i==0?"More":"Next",i<0?R.drawable.ic_back:i==0?R.drawable.ic_more:R.drawable.ic_next,i==1,()->{if(dir==0)more();else move(dir);});
            b.setPadding(dp(4),dp(10),dp(4),dp(10));
            CharSequence full=b.getText();
            int start=dir>0?full.length()-1:0;
            b.addOnLayoutChangeListener((v,l,t,r,bottom,ol,ot,or,ob)->{
                boolean fits=r-l>=dp(28)+b.getPaint().measureText(b.getContentDescription()+" ");
                if(fits!=(b.length()>1))b.setText(fits?full:full.subSequence(start,start+1));
            });
            LinearLayout.LayoutParams lp=new LinearLayout.LayoutParams(0,WRAP,1);lp.setMargins(dp(3),0,dp(3),0);bar.addView(b,lp);
        }
        root.addView(bar);
    }
    void move(int dir){
        if(part>=0){part+=dir;if(part<0||part>=pieces().length)part=-1;read();return;}
        if(!source&&pos+dir>=0&&pos+dir<passages.size()){pos+=dir;read();return;}
        if(page+dir>=0&&page+dir<count)load(page+dir,dir>0?0:Integer.MAX_VALUE);
        else notice(dir>0?"End of paper":"First page");
    }
    void returnToPassage(){
        getWindow().getInsetsController().hide(WindowInsets.Type.ime());
        recallAnswer=null;draft="";compared=false;
        read();
        View scroll=root.getChildAt(1);int y=returnScroll;
        scroll.post(()->scroll.scrollTo(0,y));
    }
    void recall(boolean restore){
        if(!restore){returnScroll=root.getChildAt(1).getScrollY();compared=false;draft="";}
        start("recall","FolioQuest");
        LinearLayout box=area();
        box.addView(text("What was the main idea?",23,palette.accent,true));
        EditText answer=recallAnswer=new EditText(this);
        answer.setText(draft);answer.setSelection(answer.length());
        styleField(answer);
        answer.setContentDescription("Your answer");
        answer.setHint("Write it in your own words");
        answer.setHintTextColor(palette.muted);answer.setTextColor(palette.ink);answer.setTextSize(18);
        answer.setTypeface(font);answer.setMinLines(3);answer.setGravity(Gravity.TOP);
        answer.setBackground(shape(palette.soft,18));answer.setPadding(dp(16),dp(14),dp(16),dp(14));
        box.addView(answer,FILL,WRAP);
        TextView passage=text(passages.get(pos),size,palette.ink,false);
        if(readingFont!=null)passage.setTypeface(readingFont);
        passage.setLineHeight(Math.round(passage.getTextSize()*1.6f));
        LinearLayout comparison=stack(0);
        box.addView(comparison,FILL,WRAP);
        Runnable compare=()->{
            compared=true;
            getWindow().getInsetsController().hide(WindowInsets.Type.ime());
            answer.clearFocus();
            comparison.removeAllViews();
            comparison.addView(text("Original passage",16,palette.accent,true));
            comparison.addView(passage,FILL,WRAP);
        };
        if(compared)compare.run();
        else action(comparison,"Compare with passage",R.drawable.ic_passage,true,compare);
        action(root,"Return to passage",R.drawable.ic_back,false,this::returnToPassage);
    }
    void toggleOriginal(){
        if(!source){originPage=page;originPos=pos;originPart=part;part=-1;source=true;}
        else{source=false;part=originPage==page?originPart:-1;originPage=-1;}
        read();
    }
    void more(){
        toolsMenu(false);
    }
    private int menuWidth(){
        return Math.min(dp(390),getResources().getDisplayMetrics().widthPixels-dp(32));
    }
    private void paperShortcuts(Dialog dialog,LinearLayout menu){
        Runnable goHome=()->{dialog.dismiss();home();};
        Runnable open=()->{dialog.dismiss();pickPdf();};
        Button house=button("Home",R.drawable.ic_house,false,goHome);
        Button pdf=button("Open PDF",R.drawable.ic_folder,false,open);
        house.measure(0,0);pdf.measure(0,0);
        int width=menuWidth()-menu.getPaddingLeft()-menu.getPaddingRight();
        if(2*Math.max(house.getMeasuredWidth(),pdf.getMeasuredWidth())+dp(8)>width){
            action(menu,"Home",R.drawable.ic_house,false,goHome);
            action(menu,"Open PDF",R.drawable.ic_folder,false,open);
            return;
        }
        LinearLayout row=stack(0);row.setOrientation(LinearLayout.HORIZONTAL);
        row.setPadding(0,dp(10),0,0);
        row.addView(house,new LinearLayout.LayoutParams(0,WRAP,1));
        row.addView(new Space(this),dp(8),1);
        row.addView(pdf,new LinearLayout.LayoutParams(0,WRAP,1));
        menu.addView(row,FILL,WRAP);
    }
    void toolsMenu(boolean pageTools){
        Dialog dialog=new Dialog(this);
        LinearLayout menu=stack(18);menu.setBackground(shape(palette.paper,28));
        boolean prose=!source&&!passages.isEmpty();
        menu.addView(text(pageTools?"Page and paper":"Reading tools",23,palette.accent,true));
        TextView name=text(title,16,palette.muted,false);
        name.setMaxLines(2);name.setEllipsize(TextUtils.TruncateAt.END);menu.addView(name);
        if(!pageTools)paperShortcuts(dialog,menu);
        if(prose&&!pageTools){
            action(menu,"Explain",0,false,()->{dialog.dismiss();new Ask(this).show();});
            action(menu,part>=0?"Full passage":"Break it down",part>=0?R.drawable.ic_passage:R.drawable.ic_parts,false,()->{dialog.dismiss();part=part<0?0:-1;read();});
            action(menu,"Recall this passage",R.drawable.ic_brain,false,()->{dialog.dismiss();recall(false);});
            action(menu,"Page and paper",R.drawable.ic_page,false,()->{dialog.dismiss();toolsMenu(true);});
            action(menu,"Reading settings",R.drawable.ic_text_cursor,false,()->{dialog.dismiss();fontMenu();});
        }else{
            if(!passages.isEmpty()){
                action(menu,source?"Read passage":"Original page",source?R.drawable.ic_passage:R.drawable.ic_page,false,()->{dialog.dismiss();toggleOriginal();});
                action(menu,"Reread page",R.drawable.ic_reread,false,()->{dialog.dismiss();source=false;part=-1;pos=0;read();});
            }
            if(!prose)action(menu,"Theme",R.drawable.ic_palette,false,()->{dialog.dismiss();themeMenu();});
            if(pageTools)dialog.setOnCancelListener(d->more());
        }
        showMenu(dialog,menu);
    }
    void showMenu(Dialog dialog,LinearLayout menu){
        ScrollView scroll=new ScrollView(this);scroll.addView(menu);
        dialog.setContentView(scroll);dialog.getWindow().setBackgroundDrawableResource(android.R.color.transparent);
        alignActions(scroll);
        dialog.show();dialog.getWindow().setLayout(menuWidth(),WRAP);
    }
}
