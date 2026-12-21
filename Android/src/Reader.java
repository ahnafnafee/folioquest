package app.folioquest.reader;

import android.app.*;
import android.content.*;
import android.content.pm.ApplicationInfo;
import android.database.Cursor;
import android.graphics.*;
import android.graphics.drawable.GradientDrawable;
import android.graphics.pdf.PdfRenderer;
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
import com.google.mlkit.vision.barcode.common.Barcode;
import com.google.mlkit.vision.codescanner.GmsBarcodeScannerOptions;
import com.google.mlkit.vision.codescanner.GmsBarcodeScanning;

public final class Reader extends Activity {
    Palette palette;
    Bitmap bookIcon;
    static final int FILL=-1, WRAP=-2;
    final ExecutorService io=Executors.newSingleThreadExecutor();
    final PaperSync sync=new PaperSync(this);
    final PcStatus pcStatus=new PcStatus(this);
    SharedPreferences prefs;
    Typeface font,readingFont,mono;
    String askKey="", askHost="";
    LinearLayout root;
    private RunePanel readingPanel;
    private ActionMode selectionMode;
    private Bundle savedSpot;
    private ContentsDialog contentsDialog;
    private int savedScrollY;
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
    Catalog papers;
    Library library;
    boolean source;
    File file;

    int dp(int i){return Math.round(getResources().getDisplayMetrics().density*i);}
    LinearLayout stack(int gap){
        LinearLayout box=new RuneStack(this);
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
        if(label.contains(" · ")){
            view.setTag(label);
            view.addOnLayoutChangeListener((v,l,t,r,b,ol,ot,or,ob)->{
                String[] groups=((String)view.getTag()).split(" +· +");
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
        }
        return view;
    }
    Button button(String name,int icon,boolean primary,Runnable click){
        return button(name,icon,primary,click,false);
    }
    Button button(String name,int icon,boolean primary,Runnable click,boolean stacked){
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
        b.setBackground(buttonBackground(primary));
        b.setPaddingRelative(dp(stacked?18:12),dp(10),dp(12),dp(10));b.setMinimumHeight(dp(50));
        b.setOnClickListener(v->click.run());return b;
    }
    android.graphics.drawable.RippleDrawable buttonBackground(boolean primary){
        return new android.graphics.drawable.RippleDrawable(
            android.content.res.ColorStateList.valueOf((primary?palette.onAccent:palette.accent)&0xffffff|0x18000000),
            shape(primary?palette.accent:palette.soft,32),shape(Color.WHITE,32));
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
    // Home keeps its centered action group. Dialogs use a fixed leading inset.
    // Measure the text at the actual system scale and let long labels wrap after the icon.
    void alignActions(View scope){
        scope.getViewTreeObserver().addOnGlobalLayoutListener(()->{
            if(!screen.equals("home")||scope!=root)return;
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
        previews.reset();
        readingPanel=null;
        generation++;screen=state;root.removeAllViews();
        LinearLayout top=stack(0);top.setOrientation(LinearLayout.HORIZONTAL);
        ImageView icon=new ImageView(this);icon.setImageBitmap(bookIcon);
        top.addView(icon,dp(34),dp(34));
        header=text(label,19,label.equals("FolioQuest")?palette.wordmark:palette.accent,true);header.setMaxLines(1);header.setEllipsize(TextUtils.TruncateAt.END);
        header.setPadding(dp(10),0,0,0);top.addView(header,new LinearLayout.LayoutParams(0,WRAP,1));
        if(state.equals("read")&&canReturn()){
            Button back=button(returnLabel(),R.drawable.ic_back,false,this::returnSpot);
            back.setMinWidth(0);
            back.setMaxWidth(getResources().getDisplayMetrics().widthPixels-dp(88));
            back.setMaxLines(1);back.setEllipsize(TextUtils.TruncateAt.END);
            top.addView(back,WRAP,WRAP);
        }
        root.addView(top,FILL,dp(56));
    }
    LinearLayout area(){
        ScrollView sc=screen.equals("read")?new ReadingScroll(this):new ScrollView(this);
        sc.setFillViewport(true);
        LinearLayout box=stack(0);sc.addView(box,FILL,WRAP);
        root.addView(sc,new LinearLayout.LayoutParams(FILL,0,1));return box;
    }
    boolean selectingPassage(){
        return selectionMode!=null||readingPanel!=null&&readingPanel.hasTextSelection();
    }
    boolean touchesGuide(MotionEvent event){
        return readingPanel!=null&&readingPanel.touchesGuide(event);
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
        palette=Palette.named(prefs.getString("theme",Palette.DEFAULT.name));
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
            else if(screen.equals("read")&&part>=0){part=-1;changePassage();}
            else home();
        });
        Uri u=getIntent().getData();
        if(saved!=null&&saved.getBoolean("reading")){
            savedSpot=saved.getBundle("spot");
            draft=saved.getString("draft","");
            compared=saved.getBoolean("compared");
            returnScroll=saved.getInt("returnScroll");
            resumePaper(saved.getBoolean("recall"));
        }
        else if(u!=null&&"content".equals(u.getScheme()))open(u,null,null);
        else home();
    }
    @Override protected void onResume(){super.onResume();pcStatus.resume();sync.resume();}
    @Override protected void onPause(){pcStatus.pause();sync.pause();super.onPause();}
    @Override protected void onDestroy(){
        pcStatus.close();sync.close();
        if(contentsDialog!=null)contentsDialog.dismiss();
        generation++;io.shutdownNow();super.onDestroy();
    }
    @Override protected void onSaveInstanceState(Bundle b){
        if(canReturn())b.putBundle("spot",savedSpot);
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
    TextView homeTitle(String label){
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
    void pickPdf(){
        startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT)
            .addCategory(Intent.CATEGORY_OPENABLE).setType("application/pdf"),1);
    }
    void home(){
        start("home","FolioQuest");
        LinearLayout viewport=area();
        viewport.setGravity(Gravity.CENTER);
        RecentPapers history=history();
        String id=history.keys.isEmpty()?"":history.keys.get(0);
        if(!id.isEmpty()&&!id.equals(prefs.getString("key","")))saveHistory(history,prefs.edit());
        viewport.addView(new RunePanel(this,RunePanel.HOME,id.isEmpty()?"":paperName(id),
            id.isEmpty()?"":position(id),"",prefs.contains("pair"),null),FILL,WRAP);
    }
    Library paired()throws IOException{
        return new Library(prefs.getString("pair",""),(getApplicationInfo().flags&ApplicationInfo.FLAG_DEBUGGABLE)!=0);
    }
    void openLibrary(){
        if(prefs.contains("pair"))connect(prefs.getString("pair",""));else pair();
    }
    void disconnect(){
        Dialog d=new Dialog(this);LinearLayout panel=stack(18);panel.setBackground(shape(palette.paper,28));
        panel.addView(text("Forget PC?",22,palette.ink,true));
        panel.addView(text("Offline papers stay on this phone. You’ll need the pairing link to reconnect.",17,palette.muted,false));
        action(panel,"Keep pairing",R.drawable.ic_back,true,d::dismiss);
        action(panel,"Forget PC",R.drawable.ic_disconnect,false,()->{
            d.dismiss();prefs.edit().remove("pair").remove("askPair").remove("askPcProvider")
                .remove("askPcName").remove("askPcModel").apply();library=null;papers=null;libraryQuery="";home();
        });
        showMenu(d,panel);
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
    void preferences(){
        Dialog d=new Dialog(this);
        LinearLayout panel=stack(18);
        panel.setBackground(shape(palette.paper,28));
        panel.addView(text("Settings",22,palette.ink,true));
        action(panel,"Models",R.drawable.ic_pc,false,()->{d.dismiss();Ask.settings(this);});
        action(panel,"Theme",R.drawable.ic_palette,false,()->{d.dismiss();themeMenu();});
        showMenu(d,panel);
    }
    void fontMenu(){
        Dialog picker=new Dialog(this);
        picker.setOnCancelListener(d->more());
        showMenu(picker,new RunePanel(this,RunePanel.SETTINGS,Integer.toString(size),"","",false,picker));
    }
    void resizeText(int delta){
        size=Math.max(16,Math.min(36,size+delta));prefs.edit().putInt("size",size).apply();read();
    }
    void defaultFont(){
        readingFont=null;prefs.edit().remove("customFont").apply();fontFile().delete();read();
    }
    void chooseFont(){
        startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT)
            .addCategory(Intent.CATEGORY_OPENABLE).setType("*/*"),2);
    }
    void pair(){
        start("pair","Pair PC");
        area().addView(new RunePanel(this,RunePanel.PAIR,"","","",false,null),FILL,WRAP);
    }
    EditText pairingField(String hint){
        EditText link=new EditText(this);link.setHint(hint);link.setSingleLine();
        link.setInputType(InputType.TYPE_CLASS_TEXT|InputType.TYPE_TEXT_VARIATION_PASSWORD);
        link.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO);
        link.setSaveEnabled(false);
        styleField(link);return link;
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
            panel.addView(text(route+"Papers you open in the shared library sync progress and notes. Check that this address matches the one on your PC.\n\n"+address,17,palette.ink,false));
            action(panel,"Connect",R.drawable.ic_link,true,()->{confirm.dismiss();connect(link);});
            action(panel,"Cancel",R.drawable.ic_back,false,confirm::dismiss);
            showMenu(confirm,panel);
        }catch(IOException bad){notice(bad.getMessage());}
    }
    void connect(String link){
        work("Loading titles…",()->{
            Library l=new Library(link,(getApplicationInfo().flags&ApplicationInfo.FLAG_DEBUGGABLE)!=0);
            Catalog rows=LibraryView.parse(l.list());
            LibraryView.restore(this,rows,libraryQuery);
            android.content.SharedPreferences.Editor save=prefs.edit().putString("pair",link);
            if(!link.equals(prefs.getString("pair",""))){
                save.remove("askPair").remove("askPcProvider").remove("askPcName").remove("askPcModel");
                // A PDF-only bridge must still work when model sharing is disabled.
                try{
                    Library.Catalog catalog=l.providers();
                    for(Library.Provider provider:catalog.providers){
                        if(provider.id.equals(catalog.selectedId)){
                            save.putString("askPair",l.pairingId()).putString("askPcProvider",provider.id)
                                .putString("askPcName",provider.name).putString("askPcModel",catalog.selectedModel);
                            break;
                        }
                    }
                }catch(IOException ignored){}
            }
            return ()->{library=l;papers=rows;save.apply();sync.request();list();};
        });
    }
    void list(){new LibraryView(this,papers);}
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
        panel.addView(text("This removes the offline "+(id==null?"copies":"copy")+" from your phone. Your reading position stays saved if you reopen the same PDF.",16,palette.muted,false));
        d.setOnCancelListener(v->recentMenu());
        action(panel,"Cancel",R.drawable.ic_back,true,d::cancel);
        action(panel,id==null?"Clear all":"Remove",R.drawable.ic_x,false,()->{
            RecentPapers h=history();
            SharedPreferences.Editor editor=prefs.edit();
            for(String target:new ArrayList<>(h.keys)){
                if(id!=null&&!target.equals(id))continue;
                if(!h.removeCopy(target)){notice("Could not remove an offline copy.");continue;}
                editor.remove(target+"title").putBoolean(target+"removed",true);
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
                String digest=android.util.Base64.encodeToString(hash.digest(),11);
                SyncState initial;
                try(PdfRenderer pdf=renderer(tmp)){
                    if(pdf.getPageCount()==0)throw new IOException("Empty PDF.");
                    initial=uri==null?sync.initial(server,digest,id,pdf):null;
                }
                File dest=new File(getFilesDir(),digest+".pdf");
                String label=filename.replaceFirst("(?i)\\.pdf$","");
                staged=true;
                return new PendingImport(){
                    public void discard(){tmp.delete();}
                    public void run(){
                        if(!tmp.renameTo(dest)){
                            discard();returnFromWork();notice("Could not save this PDF.");return;
                        }
                        if(uri==null)sync.opened(server,digest,id,initial);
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
        key=prefs.getString("key","");if(!canReturn())savedSpot=null;title=prefs.getString("title","PDF");file=last();
        source=prefs.getBoolean(key+"source",false);originPage=-1;
        load(prefs.getInt(key+"page",0),prefs.getInt(key+"pos",-1),prefs.getInt(key+"part",-1),resumeRecall);
    }
    private boolean checkOriginal;
    void load(int n,int at){
        load(n,source&&originPage==n?originPos:at,-1,false);
    }
    void load(int n,int at,int restorePart,boolean resumeRecall){
        load(n,at,restorePart,resumeRecall,null);
    }
    private void load(int n,int at,int restorePart,boolean resumeRecall,Runnable onLoaded){
        File f=file;
        work("Reading page "+(n+1)+"…",()->{
            try(PdfRenderer pdf=renderer(f);PdfRenderer.Page pg=pdf.openPage(n)){
                int total=pdf.getPageCount();
                String raw;
                try{raw=PageQuality.extract(pg);}
                catch(RuntimeException ignored){raw="";}
                List<String> items=Passages.parsePage(raw,n+1);
                PageQuality quality=items.isEmpty()?PageQuality.ORIGINAL:PageQuality.inspect(pg,raw);
                if(quality==PageQuality.ORIGINAL)items.clear();
                int index=at;
                if(at==-1&&n==0)for(int j=0;j+1<items.size();j++){
                    if(items.get(j).equals("Abstract")){index=j+1;break;}
                }
                int chosen=Math.max(0,Math.min(index,items.size()-1));
                return ()->{
                    checkOriginal=quality==PageQuality.CHECK_ORIGINAL;
                    page=n;pos=chosen;count=total;passages=items;part=-1;
                    savedScrollY=0;
                    if(onLoaded!=null)onLoaded.run();
                    if(!source&&!items.isEmpty()&&!damagedPassage()&&restorePart>=0&&restorePart<pieces().length)part=restorePart;
                    read();
                    if(resumeRecall&&!items.isEmpty()&&!damagedPassage())recall(true);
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
    final FigurePreview previews=new FigurePreview(this);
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
            Bitmap detail=null;
            try(PdfRenderer pdf=renderer(f)){
                int total=pdf.getPageCount();
                for(int step=0;step<total*2 && generation==g;step++){
                    int n=origin+(step%2==1?(step+1)/2:-step/2);
                    if(n<0||n>=total)continue;
                    try(PdfRenderer.Page pg=pdf.openPage(n)){
                        match.inspect(n,PageQuality.extract(pg));
                    }catch(RuntimeException ignored){}
                    if(!match.caption.isEmpty()&&(!match.description.isEmpty()||step>=4))break;
                }
                if(g==generation&&!match.caption.isEmpty()){
                    try(PdfRenderer.Page pg=pdf.openPage(match.page)){
                        detail=FigurePreview.extract(pg,match);
                    }
                }
            }catch(IOException|RuntimeException ignored){}
            Bitmap crop=detail;
            runOnUiThread(()->{if(g==generation)showGuide(match,crop);});
        });
    }
    void showGuide(Figures match,Bitmap crop){
        start("guide","FolioQuest");
        LinearLayout box=area();
        box.addView(metadata(match.name+" · Page "+(match.page+1)+" · Tap to zoom",palette.accent));
        if(match.caption.isEmpty())box.addView(text("No matching caption found. Showing the current page.",16,palette.muted,false));
        else if(!Passages.needsOriginal(match.caption))box.addView(text(match.caption,Math.min(size,22),palette.ink,false));
        if(crop==null)original(box,match.page);
        else{
            box.addView(FigurePreview.image(this,crop,match),FILL,WRAP);
            action(box,"Show full page",R.drawable.ic_page,false,()->showGuide(match,null));
        }
        if(!match.description.isEmpty()&&!Passages.needsOriginal(match.description)){
            box.addView(metadata("In the paper · Page "+(match.descriptionPage+1),palette.accent));
            box.addView(text(match.description,Math.min(size,22),palette.ink,false));
        }
        if((!match.caption.isEmpty()||!match.description.isEmpty())&&
                !Passages.needsOriginal(match.caption)&&!Passages.needsOriginal(match.description))
            action(box,"Explain the text",0,false,()->new Ask(this,match).show());
        action(root,"Return to passage",R.drawable.ic_back,true,this::returnToPassage);
    }
    void original(LinearLayout box,int n){
        box.addView(originalPage(n),FILL,WRAP);
    }
    ImageView originalPage(int n){
            ImageView img=new ImageView(this);img.setAdjustViewBounds(true);
            img.setContentDescription("Tap to zoom the original page");
            int g=generation;File f=file;
            io.execute(()->{
                try(PdfRenderer pdf=renderer(f);PdfRenderer.Page pg=pdf.openPage(n)){
                    float scale=2200f/Math.max(pg.getWidth(),pg.getHeight());
                    Bitmap bitmap=Bitmap.createBitmap(Math.max(1,(int)(pg.getWidth()*scale)),Math.max(1,(int)(pg.getHeight()*scale)),Bitmap.Config.ARGB_8888);
                    bitmap.eraseColor(Color.WHITE);pg.render(bitmap,null,null,PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY);
                    runOnUiThread(()->{if(g==generation){
                        img.setImageBitmap(bitmap);
                        if(screen.equals("read"))restorePosition(img);
                        img.setOnClickListener(v->new Lightbox(this,bitmap,n+1).show());
                    }});
                }catch(Exception e){runOnUiThread(()->{if(g==generation)notice("Unable to render this page.");});}
            });
            return img;
    }
    final AnnotationView annotations=new AnnotationView(this);
    void enableSelection(TextView body){
        body.setTextIsSelectable(true);
        body.setHighlightColor(0x44000000|(palette.accent&0xffffff));
        // Use the native handles and toolbar without handing paper text to a classifier.
        body.setTextClassifier(android.view.textclassifier.TextClassifier.NO_OP);
        int explain=View.generateViewId(),annotate=View.generateViewId();
        body.setCustomSelectionActionModeCallback(new ActionMode.Callback(){
            @Override public boolean onCreateActionMode(ActionMode mode,Menu menu){
                selectionMode=mode;
                menu.add(Menu.NONE,annotate,0,"Annotate").setShowAsAction(MenuItem.SHOW_AS_ACTION_ALWAYS);
                menu.add(Menu.NONE,explain,0,"Explain selection").setShowAsAction(MenuItem.SHOW_AS_ACTION_ALWAYS);
                return true;
            }
            @Override public boolean onPrepareActionMode(ActionMode mode,Menu menu){return false;}
            @Override public void onDestroyActionMode(ActionMode mode){
                if(selectionMode==mode)selectionMode=null;
            }
            @Override public boolean onActionItemClicked(ActionMode mode,MenuItem item){
                if(item.getItemId()!=explain&&item.getItemId()!=annotate)return false;
                int start=body.getSelectionStart(),end=body.getSelectionEnd();
                if(start<0||end<0||start==end)return false;
                String text=body.getText().subSequence(Math.min(start,end),Math.max(start,end)).toString().trim();
                if(text.isEmpty()){notice("Select some words first.");return true;}
                mode.finish();
                if(item.getItemId()==annotate)annotations.choose(start,end);
                else Ask.forSelection(Reader.this,text).show();
                return true;
            }
        });
    }
    void clearSelection(TextView body){
        if(selectionMode!=null)selectionMode.finish();
        body.clearFocus();
        if(body.getText() instanceof Spannable)Selection.removeSelection((Spannable)body.getText());
    }
    void read(){
        start("read","FolioQuest");
        paintPassage();
        root.addView(new RunePanel(this,RunePanel.NAV,"","","",false,null),FILL,WRAP);
        if(readingPanel!=null)restorePosition(readingPanel);
    }
    // The bitmap may arrive after the ScrollView's first layout. Restore only
    // once its child has a measured height, otherwise Android clamps y to zero.
    private void restorePosition(View child){
        if(savedScrollY<=0)return;
        View scroll=root.getChildAt(1);
        int y=savedScrollY;savedScrollY=0;
        child.addOnLayoutChangeListener(new View.OnLayoutChangeListener(){
            public void onLayoutChange(View v,int l,int t,int r,int b,int ol,int ot,int or,int ob){
                v.removeOnLayoutChangeListener(this);
                scroll.post(()->scroll.scrollTo(0,y));
            }
        });
    }
    boolean damagedPassage(){
        return !passages.isEmpty()&&Passages.showPrinted(passages.get(pos));
    }
    private String learnedPaper;
    private Learned learned;
    Learned ideas(){
        if(!key.equals(learnedPaper)){
            learnedPaper=key;
            try{learned=Learned.decode(prefs.getString(key+"learned","[]"));}
            catch(org.json.JSONException invalid){learned=null;notice("Could not load your saved ideas.");}
        }
        return learned;
    }
    private void ideaControls(LinearLayout container){
        View previous=container.findViewWithTag("idea-controls");
        if(previous!=null)container.removeView(previous);
        Learned log=ideas();
        if(log==null||part>=0)return;
        String text=passages.get(pos);
        boolean marked=log.marked(page,pos);
        Learned.Idea last=log.previous(page,pos);
        LinearLayout controls=stack(0);
        controls.setTag("idea-controls");
        controls.setGravity(Gravity.CENTER);
        controls.setOrientation(LinearLayout.HORIZONTAL);
        if(last!=null){
            TextView cue=text(Ask.recapLabel(this)+" · "+Learned.cue(last,text),15,palette.accent,false);
            cue.setSingleLine();cue.setEllipsize(TextUtils.TruncateAt.END);
            cue.setGravity(Gravity.CENTER_VERTICAL);cue.setMinimumHeight(dp(48));
            cue.setPadding(dp(8),0,dp(8),0);
            cue.setContentDescription("Recap · "+cue.getText());
            cue.setOnClickListener(v->new Ask(this).recap());
            controls.addView(cue,new LinearLayout.LayoutParams(0,WRAP,1));
        }
        String label=(marked?"Undo":"Got it")+(log.count()==0?"":" · "+log.count());
        Button toggle=button(label,marked?R.drawable.ic_check:0,false,()->{
            log.toggle(page,pos,text);
            prefs.edit().putString(key+"learned",log.encode()).apply();
            sync.edited(key);
            ideaControls(container);
        });
        if(!marked)toggle.setText(label);
        toggle.setBackgroundColor(Color.TRANSPARENT);
        toggle.setContentDescription((marked?"Undo Got it":"Got it")+" · "+log.count()+" ideas understood");
        toggle.setSelected(marked);
        controls.addView(toggle,WRAP,WRAP);
        container.addView(controls,1,new LinearLayout.LayoutParams(FILL,WRAP));
    }
    void changePassage(){
        // Reuse the text panel between passages. Rebuild the screen when
        // entering or leaving an image so late bitmap callbacks are retired.
        if(readingPanel==null||source||passages.isEmpty()||damagedPassage())read();
        else paintPassage();
    }
    void remoteMarks(String id){
        if(!id.equals(key))return;
        learnedPaper=null;
        annotations.invalidate();
        if("read".equals(screen)&&readingPanel!=null&&!source&&selectionMode==null){
            int scroll=root.getChildAt(1).getScrollY();
            changePassage();
            root.getChildAt(1).scrollTo(0,scroll);
        }
    }
    private void paintPassage(){
        // A scan has no passage index. Keep the user's reading mode for the next text page.
        sync.position();
        String progress="Page "+(page+1)+" of "+count;
        boolean damaged=damagedPassage();
        // A damaged passage uses a page image in place of broken symbols.
        // Do not turn on page navigation: Next still resumes the next idea.
        if(source||passages.isEmpty()||damaged){
            if(damaged&&!source)progress+=" · Passage "+(pos+1)+" · Original page";
            area().addView(new RunePanel(this,RunePanel.SOURCE,
                progress+(passages.isEmpty()?" · Original page":""),"","",false,null),FILL,WRAP);
        }else{
            progress+=" · "+(part>=0?"Part "+(part+1)+" of "+pieces().length:"Passage "+(pos+1)+" of "+passages.size());
            String ref=Figures.link(passages.get(pos));
            String body=part>=0?pieces()[part]:passages.get(pos);
            // Offer the page at the end of possibly truncated text, without
            // repeating a warning on every passage of an illustrated page.
            if(ref==null&&checkOriginal&&pos==passages.size()-1){
                ref=RunePanel.ORIGINAL;
            }
            if(readingPanel==null){
                readingPanel=new RunePanel(this,RunePanel.READING,progress,body,ref==null?"":ref,false,null);
                area().addView(readingPanel,FILL,WRAP);
            }else{
                root.getChildAt(1).scrollTo(0,0);
                readingPanel.changePassage(progress,body,ref==null?"":ref);
            }
            ideaControls((LinearLayout)readingPanel.getParent());
            previews.bind((LinearLayout)readingPanel.getParent(),ref);
            annotations.decorate((LinearLayout)readingPanel.getParent(),readingPanel.passageView());
        }
    }
    void move(int dir){
        if(part>=0){part+=dir;if(part<0||part>=pieces().length)part=-1;changePassage();return;}
        if(!source&&!passages.isEmpty()){
            int next=Passages.adjacent(passages,pos,dir);
            if(next>=0&&next<passages.size()){pos=next;changePassage();return;}
        }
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
        area().addView(new RunePanel(this,RunePanel.RECALL,passages.get(pos),"","",compared,null),FILL,WRAP);
        action(root,"Return to passage",R.drawable.ic_back,false,this::returnToPassage);
    }
    EditText recallField(String hint){
        EditText answer=recallAnswer=new EditText(this);
        answer.setText(draft);answer.setSelection(answer.length());
        styleField(answer);
        answer.setContentDescription("Your answer");
        answer.setHint(hint);
        answer.setHintTextColor(palette.muted);answer.setTextColor(palette.ink);answer.setTextSize(18);
        answer.setTypeface(font);answer.setMinLines(3);answer.setGravity(Gravity.TOP);
        answer.setBackground(shape(palette.soft,18));answer.setPadding(dp(16),dp(14),dp(16),dp(14));
        return answer;
    }
    void compareRecall(){
        draft=recallAnswer.getText().toString();compared=true;
        getWindow().getInsetsController().hide(WindowInsets.Type.ime());
        recallAnswer.clearFocus();recall(true);
    }
    void toggleOriginal(){
        if(!source){originPage=page;originPos=pos;originPart=part;part=-1;source=true;}
        else{source=false;part=originPage==page?originPart:-1;originPage=-1;}
        read();
    }
    void more(){
        toolsMenu(false);
    }
    void bindContents(TextView label){
        label.setMinimumHeight(dp(48));label.setGravity(Gravity.CENTER_VERTICAL);
        label.setCompoundDrawablePadding(dp(8));
        android.graphics.drawable.Drawable arrow=getDrawable(R.drawable.ic_chevron_down).mutate();
        arrow.setTint(label.getCurrentTextColor());
        label.setCompoundDrawablesRelativeWithIntrinsicBounds(null,null,arrow,null);
        label.setOnClickListener(v->contents());
        label.setStateDescription("Open contents");
    }
    void contents(){
        if(!screen.equals("read")||contentsDialog!=null&&contentsDialog.isShowing())return;
        contentsDialog=new ContentsDialog(this);contentsDialog.show();
    }
    boolean canReturn(){return savedSpot!=null&&key.equals(savedSpot.getString("key"));}
    String returnLabel(){
        return "Return to page "+(savedSpot.getInt("page")+1);
    }
    private Bundle captureSpot(){
        Bundle spot=new Bundle();
        spot.putString("key",key);spot.putBoolean("source",source);
        spot.putInt("page",page);spot.putInt("pos",pos);spot.putInt("part",part);
        spot.putInt("origin",originPage);spot.putInt("originPos",originPos);spot.putInt("originPart",originPart);
        spot.putInt("scroll",root.getChildAt(1).getScrollY());
        return spot;
    }
    void jumpFromContents(int n,int at){
        if(n==page&&at==pos&&part<0&&!source)return;
        Bundle initial=canReturn()?savedSpot:captureSpot();
        load(n,at,-1,false,()->{savedSpot=initial;source=false;originPage=-1;});
    }
    void returnSpot(){
        if(!canReturn())return;
        Bundle spot=savedSpot;
        load(spot.getInt("page"),spot.getInt("pos"),spot.getInt("part"),false,()->{
            savedSpot=null;source=spot.getBoolean("source");
            originPage=spot.getInt("origin");originPos=spot.getInt("originPos");originPart=spot.getInt("originPart");
            savedScrollY=spot.getInt("scroll");
        });
    }
    private int menuWidth(){
        return Math.min(dp(390),getResources().getDisplayMetrics().widthPixels-dp(32));
    }
    void toolsMenu(boolean pageTools){
        Dialog dialog=new Dialog(this);
        String mode=pageTools?"page":passages.isEmpty()||!source&&damagedPassage()?"scan":source?"source":part>=0?"part":"prose";
        if(pageTools)dialog.setOnCancelListener(d->more());
        String position="Page "+(page+1);
        if(!source&&!passages.isEmpty())position+=" · Passage "+(pos+1);
        showMenu(dialog,new RunePanel(this,RunePanel.TOOLS,position,mode,"",canReturn(),dialog));
    }
    void showMenu(Dialog dialog,View menu){
        ScrollView scroll=new ScrollView(this);scroll.addView(menu);
        dialog.setContentView(scroll);dialog.getWindow().setBackgroundDrawableResource(android.R.color.transparent);
        Window window=dialog.getWindow();
        if(menu instanceof RunePanel){
            window.setGravity(Gravity.BOTTOM|Gravity.CENTER_HORIZONTAL);
            WindowManager.LayoutParams attrs=window.getAttributes();
            attrs.y=dp(12);
            window.setAttributes(attrs);
            scroll.setClipToOutline(true);
            scroll.setBackground(shape(palette.paper,28));
        }
        dialog.show();window.setLayout(menuWidth(),WRAP);
    }
}
