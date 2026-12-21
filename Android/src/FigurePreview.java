package app.folioquest.reader;

import android.graphics.*;
import android.graphics.pdf.PdfRenderer;
import android.widget.ImageView;
import android.widget.LinearLayout;
import java.io.File;
import java.util.List;

/** A bounded preview lookup. The full guide remains available for distant references. */
final class FigurePreview {
    private final Reader r;
    private volatile int request;
    private LinearLayout current;
    FigurePreview(Reader reader){r=reader;}

    void reset(){
        request++;
        current=null;
    }

    void bind(LinearLayout container,String ref){
        int id=++request;
        if(current!=null){
            container.removeView(current);
            current=null;
        }
        if(ref==null||RunePanel.ORIGINAL.equals(ref))return;
        int origin=r.page,g=r.generation;
        File file=r.file;
        r.io.execute(()->{
            if(id!=request||r.generation!=g)return;
            try(PdfRenderer pdf=r.renderer(file)){
                for(int n:new int[]{origin,origin+1,origin-1}){
                    if(id!=request||r.generation!=g)return;
                    if(n<0||n>=pdf.getPageCount())continue;
                    try(PdfRenderer.Page pg=pdf.openPage(n)){
                        Figures f=new Figures(ref,origin);
                        f.inspect(n,PageQuality.extract(pg));
                        if(f.caption.isEmpty())continue;
                        Bitmap crop=extract(pg,f);
                        if(crop==null)return;
                        r.runOnUiThread(()->{
                            if(id!=request||r.generation!=g)return;
                            current=r.stack(0);
                            current.setPadding(0,r.dp(8),0,0);
                            current.addView(image(r,crop,f),Reader.FILL,Reader.WRAP);
                            android.widget.TextView hint=r.metadata("Tap to zoom",r.palette.accent);
                            hint.setGravity(android.view.Gravity.CENTER);
                            current.addView(hint,Reader.FILL,Reader.WRAP);
                            container.addView(current,1,new LinearLayout.LayoutParams(Reader.FILL,Reader.WRAP));
                        });
                        return;
                    }
                }
            }catch(Exception ignored){/* View figure still opens the original page. */}
        });
    }

    static ImageView image(Reader r,Bitmap bitmap,Figures f){
        ImageView v=new ImageView(r);
        v.setAdjustViewBounds(true);
        v.setMaxHeight(r.getResources().getDisplayMetrics().heightPixels/3);
        v.setScaleType(ImageView.ScaleType.FIT_CENTER);
        v.setImageBitmap(bitmap);
        v.setContentDescription(f.name+" · "+f.caption+" · Tap to enlarge");
        v.setOnClickListener(view->new Lightbox(r,bitmap,f.name+" · Page "+(f.page+1)).show());
        return v;
    }

    static Bitmap extract(PdfRenderer.Page pg,Figures f){
        if(f.caption.isEmpty()||f.caption.length()<5)return null;
        String anchor=f.caption.substring(0,Math.min(40,f.caption.length())).split("\\R")[0].trim();
        if(anchor.length()<5)return null;
        List<android.graphics.pdf.models.PageMatchBounds> hits=pg.searchText(anchor);
        if(hits.size()!=1||hits.get(0).getBounds().isEmpty())return null;
        RectF label=hits.get(0).getBounds().get(0);
        if(label.height()<=0)return null;
        float scale=2048f/Math.max(pg.getWidth(),pg.getHeight());
        int w=Math.max(1,Math.round(pg.getWidth()*scale)),h=Math.max(1,Math.round(pg.getHeight()*scale));
        Bitmap page=Bitmap.createBitmap(w,h,Bitmap.Config.ARGB_8888);
        try{
            page.eraseColor(Color.WHITE);
            pg.render(page,null,null,PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY);
            int[] pixels=new int[w*h];
            page.getPixels(pixels,0,w,0,0,w,h);
            int[] rect=Figures.region(pixels,w,h,Math.round(label.centerX()*scale),
                Math.round(label.top*scale),Math.round(label.bottom*scale),f.name.startsWith("Table"));
            if(rect==null)return null;
            return Bitmap.createBitmap(page,rect[0],rect[1],rect[2]-rect[0],rect[3]-rect[1]);
        }finally{page.recycle();}
    }
}
