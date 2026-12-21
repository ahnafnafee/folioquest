package app.folioquest.reader;

import android.app.Dialog;
import android.content.res.ColorStateList;
import android.graphics.*;
import android.graphics.drawable.RippleDrawable;
import android.view.*;
import android.widget.*;

/** Keeps the original reader hierarchy and its scroll position intact. */
final class Lightbox extends Dialog {
    private final Reader reader;
    private final LinearLayout bar;
    private final TextView level;
    Lightbox(Reader r,Bitmap image,int number){this(r,image,"Page "+number);}
    Lightbox(Reader r,Bitmap image,String title){
        super(r,android.R.style.Theme_Material_NoActionBar_Fullscreen);
        reader=r;
        Window w=getWindow();
        w.setBackgroundDrawableResource(android.R.color.transparent);
        w.addFlags(WindowManager.LayoutParams.FLAG_DIM_BEHIND);
        w.setDimAmount(.65f);
        w.setDecorFitsSystemWindows(false);
        LinearLayout panel=r.stack(0);
        panel.setBackgroundColor(0xff000000|((r.palette.dark?r.palette.paper:r.palette.ink)&0xffffff));
        panel.setOnApplyWindowInsetsListener((v,insets)->{
            Insets safe=insets.getInsets(WindowInsets.Type.systemBars()|WindowInsets.Type.displayCutout());
            v.setPadding(safe.left,safe.top,safe.right,safe.bottom);return insets;
        });
        bar=r.stack(0);bar.setOrientation(LinearLayout.HORIZONTAL);
        bar.setBackgroundColor(r.palette.paper);
        bar.setGravity(Gravity.CENTER_VERTICAL);bar.setPadding(r.dp(10),r.dp(4),r.dp(6),r.dp(4));
        TextView label=r.metadata(title,r.palette.ink);
        label.setGravity(Gravity.CENTER);
        label.setBackgroundColor(r.palette.paper);
        panel.addView(label,Reader.FILL,Reader.WRAP);
        level=r.metadata("100%",r.palette.ink);
        bar.addView(level,new LinearLayout.LayoutParams(0,Reader.WRAP,1));
        Page page=new Page(image);
        control("Zoom out",R.drawable.ic_zoom_out,()->page.zoom(.67f));
        control("Zoom in",R.drawable.ic_zoom_in,()->page.zoom(1.5f));
        control("Fit to screen",R.drawable.ic_maximize_2,()->page.zoom(0));
        control("Close viewer",R.drawable.ic_x,this::dismiss);
        panel.addView(page,new LinearLayout.LayoutParams(Reader.FILL,0,1));
        panel.addView(bar,Reader.FILL,Reader.WRAP);
        setContentView(panel);
        w.setLayout(Reader.FILL,Reader.FILL);
    }
    private void control(String label,int icon,Runnable action){
        ImageButton b=new ImageButton(reader);
        b.setImageResource(icon);b.setColorFilter(reader.palette.accent);
        b.setBackground(new RippleDrawable(ColorStateList.valueOf(0x18000000|(reader.palette.accent&0xffffff)),
            reader.shape(reader.palette.soft,24),reader.shape(Color.WHITE,24)));
        b.setContentDescription(label);b.setOnClickListener(v->action.run());
        b.setStateListAnimator(null);b.setElevation(0);b.setTranslationZ(0);
        LinearLayout.LayoutParams size=new LinearLayout.LayoutParams(reader.dp(48),reader.dp(48));
        size.setMarginStart(reader.dp(4));
        bar.addView(b,size);
    }
    final class Page extends View {
        final Bitmap image;
        final Paint filter=new Paint(Paint.FILTER_BITMAP_FLAG);
        final RectF bounds=new RectF();
        final ScaleGestureDetector pinch;
        final GestureDetector gestures;
        float scale=1,dx,dy;
        Page(Bitmap bitmap){
            super(reader);image=bitmap;
            setContentDescription("Original page. Tap to zoom or pinch and drag.");
            setClickable(true);
            pinch=new ScaleGestureDetector(reader,new ScaleGestureDetector.SimpleOnScaleGestureListener(){
                @Override public boolean onScale(ScaleGestureDetector detector){
                    zoomAt(detector.getScaleFactor(),detector.getFocusX(),detector.getFocusY());return true;
                }
            });
            gestures=new GestureDetector(reader,new GestureDetector.SimpleOnGestureListener(){
                @Override public boolean onDown(MotionEvent e){return true;}
                @Override public boolean onSingleTapUp(MotionEvent e){
                    if(!bounds.contains(e.getX(),e.getY()))dismiss();
                    else if(scale>1)performClick();
                    else zoomAt(2,e.getX(),e.getY());
                    return true;
                }
                @Override public boolean onScroll(MotionEvent e,MotionEvent current,float x,float y){
                    if(!pinch.isInProgress()&&current.getPointerCount()==1){dx-=x;dy-=y;update();}
                    return true;
                }
            });
        }
        @Override public boolean performClick(){super.performClick();zoom(scale>1?0:2);return true;}
        @Override public boolean onGenericMotionEvent(MotionEvent event){
            if(event.getActionMasked()==MotionEvent.ACTION_SCROLL&&event.isFromSource(InputDevice.SOURCE_CLASS_POINTER)){
                float delta=event.getAxisValue(MotionEvent.AXIS_VSCROLL);
                if(delta!=0){
                    zoomAt((float)Math.pow(1.2,delta),event.getX(),event.getY());
                    return true;
                }
            }
            return super.onGenericMotionEvent(event);
        }
        @Override public boolean onTouchEvent(MotionEvent event){
            pinch.onTouchEvent(event);gestures.onTouchEvent(event);return true;
        }
        void zoom(float factor){zoomAt(factor,getWidth()/2f,getHeight()/2f);}
        void zoomAt(float factor,float x,float y){
            float next=Math.max(1,Math.min(6,scale*factor));
            dx+=(x-getWidth()/2f-dx)*(1-next/scale);
            dy+=(y-getHeight()/2f-dy)*(1-next/scale);
            scale=next;update();
        }
        private void update(){
            float w=getWidth(),h=getHeight();
            float fit=scale*Math.min(w/image.getWidth(),h/image.getHeight());
            float width=fit*image.getWidth(),height=fit*image.getHeight();
            float limitX=Math.max(0,(width-w)/2),limitY=Math.max(0,(height-h)/2);
            dx=Math.max(-limitX,Math.min(limitX,dx));
            dy=Math.max(-limitY,Math.min(limitY,dy));
            bounds.set(0,0,width,height);bounds.offset((w-width)/2+dx,(h-height)/2+dy);
            String value=Math.round(scale*100)+"%";
            if(!value.contentEquals(level.getText()))level.setText(value);
            invalidate();
        }
        @Override protected void onSizeChanged(int w,int h,int oldW,int oldH){update();}
        @Override protected void onDraw(Canvas canvas){canvas.drawBitmap(image,null,bounds,filter);}
    }
}
