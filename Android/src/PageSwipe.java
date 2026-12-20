package app.folioquest.reader;

/** One decision per finger gesture. A rejected drag cannot become a swipe later. */
final class PageSwipe {
    private final int slop,holdMillis;
    private final float density;
    private boolean tracking;
    private int direction;
    private float x,y,distance,peak;
    private long start;

    PageSwipe(float density,int slop,int holdMillis){
        this.density=density;
        this.slop=slop;
        this.holdMillis=holdMillis;
    }
    void begin(float x,float y,int width,long time){
        this.x=x;this.y=y;start=time;direction=0;peak=0;
        distance=Math.max(56*density,Math.min(104*density,width*.18f));
        // Reserve both screen edges for Android's system Back gesture.
        tracking=x>=16*density&&width-x>=16*density;
    }
    void cancel(){tracking=false;}
    boolean update(float nextX,float nextY,long time){
        if(!tracking)return false;
        float dx=nextX-x,dy=Math.abs(nextY-y),travel=Math.abs(dx);
        if(direction==0){
            if(time-start>=holdMillis){cancel();return false;}
            if(Math.max(travel,dy)<slop)return false;
            if(travel<2*dy){cancel();return false;}
            direction=dx<0?1:-1;
        }
        if(time-start>750||travel<2*dy||dx*direction>=0||peak-travel>2*slop){
            cancel();return false;
        }
        peak=Math.max(peak,travel);
        return true;
    }
    int finish(float endX,float endY,long time){
        int result=update(endX,endY,time)&&peak>=distance?direction:0;
        cancel();
        return result;
    }
}
