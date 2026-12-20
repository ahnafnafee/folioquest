package app.folioquest.reader;

import android.graphics.Bitmap;
import android.graphics.Color;
import android.graphics.pdf.PdfRenderer;

/** Review the visible page before relying on its extracted text. */
enum PageQuality {
    PROSE, CHECK_ORIGINAL, ORIGINAL;

    static PageQuality inspect(PdfRenderer.Page page,CharSequence text){
        if(text.length()==0)return ORIGINAL;
        int w=500,h=Math.max(1,Math.min(900,Math.round(500f*page.getHeight()/page.getWidth())));
        Bitmap sample=Bitmap.createBitmap(w,h,Bitmap.Config.ARGB_8888);
        try{
            sample.eraseColor(Color.WHITE);
            page.render(sample,null,null,PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY);
            int[] row=new int[w];
            int paired=0,cross=0,ink=0;
            for(int y=h/10;y<h*9/10;y++){
                sample.getPixels(row,0,w,0,y,w,1);
                int left=0,right=0,middle=0;
                for(int x=30;x<470;x++){
                    int green=Color.green(row[x]);
                    if(green<235)ink++;
                    if(green>=195)continue;
                    if(x<244)left++;else if(x>=256)right++;else middle++;
                }
                if(left>=8 && right>=8){paired++;if(middle>0)cross++;}
            }
            // A persistent central gutter suggests interleaved columns.
            if(text.length()>250 && paired>32 && cross*12<paired)return ORIGINAL;
            int chars=0;
            for(int i=0;i<text.length();i++){
                if(!Character.isWhitespace(text.charAt(i)))chars++;
            }
            // A sparse text layer over dense ink can be a truncated equation
            // or a page with illustrations. Keep a shortcut for borderline cases.
            double coverage=ink/(440.0*Math.max(1,h*9/10-h/10));
            if(chars<250 && coverage>.04 && chars<1500*coverage)return ORIGINAL;
            if(coverage>.015 && chars<16000*coverage)return CHECK_ORIGINAL;
            return PROSE;
        }finally{sample.recycle();}
    }
}
