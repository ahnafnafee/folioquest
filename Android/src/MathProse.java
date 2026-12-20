package app.folioquest.reader;

import android.app.Dialog;
import android.graphics.*;
import android.text.*;
import android.text.style.ReplacementSpan;
import android.view.*;
import android.widget.*;
import java.util.List;
import static app.folioquest.reader.MathText.*;

final class MathProse extends TextView {
    static {System.loadLibrary("folioquest_android");}
    private final Reader reader;
    private int available;
    private float downX,downY;
    MathProse(Reader reader,String value,int sp,int color,boolean bold){
        super(reader);this.reader=reader;
        setTextColor(color);setTextSize(sp);
        setTypeface(Typeface.create(reader.font,bold?700:450,false));
        setLineSpacing(0,1.17f);
        setPadding(0,reader.dp(6),0,reader.dp(6));
        bind(value);
    }
    void bind(String value){
        List<Formula> parts=scan(value);
        if(parts.isEmpty()){setText(value);return;}
        SpannableString content=new SpannableString(value);
        int size=Math.min(96,Math.max(12,Math.round(getTextSize())));
        int budget=2_000_000;
        for(Formula f:parts){
            int[] data=renderMath(f.latex,size,getCurrentTextColor());
            if(data==null||data.length<3||data[0]<=0||data[1]<=0||
                    (long)data[0]*data[1]!=data.length-2||data.length-2>budget)continue;
            budget-=data.length-2;
            Bitmap image=Bitmap.createBitmap(data,2,data[0],data[0],data[1],Bitmap.Config.ARGB_8888);
            content.setSpan(new Equation(image,f.latex),f.start,f.end,Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
        }
        setText(content);
    }
    @Override protected void onMeasure(int width,int height){
        available=Math.max(1,MeasureSpec.getSize(width)-getCompoundPaddingLeft()-getCompoundPaddingRight());
        super.onMeasure(width,height);
    }
    private final class Equation extends ReplacementSpan {
        final Bitmap image;
        final Rect bounds=new Rect();
        final RectF hit=new RectF();
        Equation(Bitmap image,String source){
            this.image=image;
            setContentDescription(source);
        }
        @Override public int getSize(Paint p,CharSequence s,int start,int end,Paint.FontMetricsInt fm){
            int width=Math.min(image.getWidth(),Math.max(1,available));
            int height=Math.max(1,Math.round(width*(float)image.getHeight()/image.getWidth()));
            int top=Math.round((p.ascent()+p.descent()-height)/2);
            bounds.set(0,top,width,top+height);
            if(fm!=null){
                p.getFontMetricsInt(fm);
                fm.top=fm.ascent=Math.min(fm.ascent,top);
                fm.bottom=fm.descent=Math.max(fm.descent,top+height);
            }
            return width;
        }
        @Override public void draw(Canvas c,CharSequence s,int start,int end,float x,int top,int y,int bottom,Paint p){
            hit.set(bounds);
            hit.offset(x+getCompoundPaddingLeft()-getScrollX(),y+getTotalPaddingTop()-getScrollY());
            c.save();
            c.translate(x,y);
            c.drawBitmap(image,null,bounds,p);
            c.restore();
        }
    }
    @Override public boolean onTouchEvent(MotionEvent e){
        boolean handled=super.onTouchEvent(e);
        if(e.getActionMasked()==MotionEvent.ACTION_DOWN){downX=e.getX();downY=e.getY();}
        if(e.getActionMasked()==MotionEvent.ACTION_UP&&!hasSelection()&&isTextSelectable()
                &&e.getEventTime()-e.getDownTime()<ViewConfiguration.getLongPressTimeout()
                &&Math.hypot(e.getX()-downX,e.getY()-downY)<ViewConfiguration.get(reader).getScaledTouchSlop()
                &&getText() instanceof Spanned){
            Spanned s=(Spanned)getText();
            int at=getOffsetForPosition(e.getX(),e.getY());
            if(at>=0)for(Equation eq:s.getSpans(at,at,Equation.class)){
                if(eq.hit.contains(e.getX(),e.getY())){enlarge(eq);return true;}
            }
        }
        return handled;
    }
    private void enlarge(Equation eq){
        Bitmap image=eq.image;
        Dialog dialog=new Dialog(reader);
        LinearLayout box=reader.stack(16);
        box.setBackgroundColor(reader.palette.paper);
        HorizontalScrollView pan=new HorizontalScrollView(reader);
        pan.setFillViewport(true);
        ImageView view=new ImageView(reader);
        view.setContentDescription(eq.getContentDescription());
        view.setScaleType(ImageView.ScaleType.FIT_CENTER);
        view.setImageBitmap(image);
        pan.addView(view,image.getWidth()*2,image.getHeight()*2);
        box.addView(pan);
        reader.action(box,"Close",0,false,dialog::dismiss);
        ScrollView scroll=new ScrollView(reader);scroll.addView(box);
        dialog.setContentView(scroll);
        dialog.show();
    }
}
