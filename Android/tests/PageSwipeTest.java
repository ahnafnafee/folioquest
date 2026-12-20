package app.folioquest.reader;

public final class PageSwipeTest {
    static void check(boolean condition){if(!condition)throw new AssertionError();}

    public static void main(String[] args){
        PageSwipe s=new PageSwipe(1f,8,500);
        s.begin(200,200,400,0);
        check(s.update(180,202,40)&&s.finish(100,211,120)==1);
        check(s.finish(80,211,130)==0); // Only once per gesture.
        s.begin(200,200,400,0);
        check(s.update(215,199,20)&&s.finish(300,201,100)==-1);
        s.begin(200,200,400,0);
        check(s.finish(240,200,90)==0); // Short horizontal drag.
        s.begin(200,200,400,0);
        check(!s.update(209,212,30)&&s.finish(320,230,150)==0); // Starts vertically.
        s.begin(200,200,400,0);
        check(s.update(220,200,30)&&s.finish(320,280,160)==0); // Ends diagonally.
        s.begin(200,200,400,0);
        check(s.update(320,200,80)&&s.finish(280,200,120)==0); // Reverses.
        s.begin(200,200,400,0);
        check(!s.update(310,200,510)&&s.finish(330,200,540)==0); // Long press.
        s.begin(200,200,400,0);
        check(s.update(220,200,60)&&s.finish(320,200,820)==0); // Paused.
        s.begin(5,200,400,0);
        check(s.finish(130,200,100)==0); // System Back.
        s.begin(200,200,400,0);
        check(s.update(220,200,30));
        s.cancel();
        check(s.finish(310,200,110)==0); // Selection, interaction or additional pointer.
        System.out.println("Reader swipe checks passed");
    }
}
