package app.folioquest.reader;

import android.graphics.Bitmap;
import android.graphics.Color;
import android.graphics.pdf.PdfRenderer;
import android.graphics.pdf.content.PdfPageTextContent;
import android.graphics.pdf.models.selection.PageSelection;
import android.graphics.pdf.models.selection.SelectionBoundary;

/** Review the visible page before relying on its extracted text. */
enum PageQuality {
    PROSE, CHECK_ORIGINAL, ORIGINAL;

    // Android can stop a page string at the first embedded NUL in an
    // equation. Native selection still addresses the rest by character index.
    static String extract(PdfRenderer.Page page){
        StringBuilder text=new StringBuilder();
        for(PdfPageTextContent chunk:page.getTextContents()){
            if(text.length()>0)text.append('\n');
            text.append(chunk.getText());
        }
        // Bound retries and allocation even on malformed fonts.
        int gap=1;
        for(int attempt=0;attempt<64&&text.length()+gap<65536;attempt++){
            int start=text.length()+gap;
            try{
                PageSelection tail=page.selectContent(new SelectionBoundary(start),new SelectionBoundary(65536));
                if(tail==null){
                    // Some equations contain several consecutive unmapped glyphs.
                    if(++gap<=8&&(text.length()<512||text.indexOf("\ufffd")>=0))continue;
                    break;
                }
                StringBuilder suffix=new StringBuilder();
                for(PdfPageTextContent chunk:tail.getSelectedTextContents())suffix.append(chunk.getText());
                if(suffix.length()==0){if(++gap<=8)continue;break;}
                if(suffix.length()>65536-start||text.toString().contentEquals(suffix))break;
                for(int i=0;i<gap;i++)text.append('\ufffd');
                text.append(suffix);gap=1;
            }catch(RuntimeException unavailable){break;}
        }
        return text.toString();
    }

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
