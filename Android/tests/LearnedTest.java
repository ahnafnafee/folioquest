package app.folioquest.reader;

public class LearnedTest {
    static void check(boolean ok){if(!ok)throw new AssertionError();}
    public static void main(String[] args)throws Exception{
        Learned x=Learned.decode("[]");
        check(x.previous(0,0)==null);
        x.toggle(4,1,"A cadence signal.");
        check(x.marked(4,1)&&x.previous(4,1)==null);
        x.toggle(0,0,"Cadence and power.");
        x=Learned.decode(x.encode());
        check(x.count()==2&&x.marked(0,0));
        check(x.previous(1,0).same(0,0));
        check(Learned.cue(x.previous(0,0),"CADENCE matters").equals("Shared idea · cadence"));
        check(Learned.cue(x.previous(0,0),"Other results").equals("Last idea · A cadence signal."));
        x.toggle(0,0,"Cadence and power.");
        check(!x.marked(0,0)&&x.count()==1&&x.previous(0,0).same(4,1));
        System.out.println("Learned idea checks passed.");
    }
}
