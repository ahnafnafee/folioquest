package app.folioquest.reader;

import android.content.Context;
import android.view.View;
import android.widget.LinearLayout;

/**
 * Adapts dynamic Android content to Rune. LinearLayout provides the Android
 * LayoutParams API only. Both measurement and placement use Rune flex layout.
 * All dimensions crossing JNI are physical pixels, including system insets.
 */
final class RuneStack extends LinearLayout {
    static { System.loadLibrary("folioquest_android"); }
    private int[] bounds;

    RuneStack(Context context){
        super(context);
        setBaselineAligned(false);
    }

    private native void solve(int width,int height,int minHeight,boolean row,int[] children);

    private static int exact(int value){
        return MeasureSpec.makeMeasureSpec(Math.max(0,value),MeasureSpec.EXACTLY);
    }

    // Index zero is the Rune container. Gone children keep zero-sized slots
    // to preserve child indices while ListView changes its empty-state view.
    private int measureLeaf(int index,int width){
        if(index==0)return 0;
        View child=getChildAt(index-1);
        if(child.getVisibility()==GONE)return 0;
        child.measure(exact(width),MeasureSpec.UNSPECIFIED);
        return child.getMeasuredHeight();
    }
    private void place(int[] rectangles){bounds=rectangles;}

    @Override protected void onMeasure(int widthSpec,int heightSpec){
        int width=MeasureSpec.getMode(widthSpec)==MeasureSpec.UNSPECIFIED?
            getResources().getDisplayMetrics().widthPixels:MeasureSpec.getSize(widthSpec);
        int innerWidth=Math.max(1,width-getPaddingLeft()-getPaddingRight());
        int padding=getPaddingTop()+getPaddingBottom();
        int height=MeasureSpec.getMode(heightSpec)==MeasureSpec.EXACTLY?
            Math.max(0,MeasureSpec.getSize(heightSpec)-padding):-1;
        boolean row=getOrientation()==HORIZONTAL;
        int count=getChildCount();
        int[] specs=new int[count*4];
        for(int i=0;i<count;i++){
            View child=getChildAt(i);
            if(child.getVisibility()==GONE)continue;
            LayoutParams params=(LayoutParams)child.getLayoutParams();
            int w=params.width;
            int weight=Math.round(params.weight);
            if(row&&w==LayoutParams.WRAP_CONTENT&&weight==0){
                child.measure(MeasureSpec.makeMeasureSpec(innerWidth,MeasureSpec.AT_MOST),MeasureSpec.UNSPECIFIED);
                w=child.getMeasuredWidth();
            }
            if(row&&w==LayoutParams.MATCH_PARENT)weight=1;
            specs[4*i]=w;
            specs[4*i+1]=params.height;
            specs[4*i+2]=weight;
            specs[4*i+3]=params.topMargin;
        }
        solve(innerWidth,height,Math.max(0,getSuggestedMinimumHeight()-padding),row,specs);
        for(int i=0;i<count;i++){
            View child=getChildAt(i);
            if(child.getVisibility()==GONE)continue;
            int j=4*(i+1);
            child.measure(exact(bounds[j+2]-bounds[j]),exact(bounds[j+3]-bounds[j+1]));
        }
        setMeasuredDimension(resolveSize(width,widthSpec),resolveSize(bounds[3]+padding,heightSpec));
    }

    @Override protected void onLayout(boolean changed,int left,int top,int right,int bottom){
        int x=getPaddingLeft(),y=getPaddingTop();
        for(int i=0;i<getChildCount();i++){
            View child=getChildAt(i);
            if(child.getVisibility()==GONE)continue;
            int j=4*(i+1);
            child.layout(bounds[j]+x,bounds[j+1]+y,bounds[j+2]+x,bounds[j+3]+y);
        }
    }
}
