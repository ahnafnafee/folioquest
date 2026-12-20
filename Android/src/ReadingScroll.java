package app.folioquest.reader;

import android.view.*;
import android.widget.*;

/** Only the reading viewport accepts swipes. Dialogs, zoom, and navigation
 * controls receive their own touch streams as usual. */
final class ReadingScroll extends ScrollView {
    private final Reader reader;
    private final PageSwipe swipe;
    private boolean captured;
    private int initialScroll;

    ReadingScroll(Reader reader){
        super(reader);
        this.reader=reader;
        swipe=new PageSwipe(getResources().getDisplayMetrics().density,
            ViewConfiguration.get(reader).getScaledTouchSlop(),ViewConfiguration.getLongPressTimeout());
    }

    @Override public boolean dispatchTouchEvent(MotionEvent event){
        int action=event.getActionMasked();
        float x=event.getX(),y=event.getY();
        if(action==MotionEvent.ACTION_DOWN){
            captured=false;
            initialScroll=getScrollY();
            swipe.begin(x,y,getWidth(),event.getEventTime());
            if(event.getToolType(0)!=MotionEvent.TOOL_TYPE_FINGER||reader.touchesGuide(event))swipe.cancel();
        }
        if(action==MotionEvent.ACTION_CANCEL||event.getPointerCount()!=1||
           getScrollY()!=initialScroll||reader.selectingPassage()||!hasWindowFocus())swipe.cancel();
        if(action==MotionEvent.ACTION_MOVE){
            for(int i=0;i<event.getHistorySize();i++){
                swipe.update(event.getHistoricalX(i),event.getHistoricalY(i),event.getHistoricalEventTime(i));
            }
            if(swipe.update(x,y,event.getEventTime())&&!captured){
                // Cancel a pending long press or image tap before consuming horizontal motion.
                MotionEvent cancel=MotionEvent.obtain(event);
                cancel.setAction(MotionEvent.ACTION_CANCEL);
                super.dispatchTouchEvent(cancel);
                cancel.recycle();
                captured=true;
            }
        }else if(action==MotionEvent.ACTION_UP){
            int direction=swipe.finish(x,y,event.getEventTime());
            if(captured&&direction!=0&&isAttachedToWindow())reader.move(direction);
        }
        return captured||super.dispatchTouchEvent(event);
    }
}
