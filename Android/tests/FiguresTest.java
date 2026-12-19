package app.folioquest.reader;

public class FiguresTest {
    public static void main(String[] args){
        Figures f=new Figures(Figures.link("See Fig. 1."),3);
        f.inspect(3,"The text in Figure 1 shows cadence.");
        f.inspect(4,"Figure 10. Unrelated.\nTable 1. Also unrelated.");
        if(!f.caption.isEmpty())throw new AssertionError();
        f.inspect(5,"Figure 1. A change in cadence.");
        if(f.page!=5||!f.caption.equals("A change in cadence.")||f.descriptionPage!=3
            ||!f.description.equals("The text in Figure 1 shows cadence."))throw new AssertionError();
        if(Passages.parse("Figure 1. Caption here.\nTable 1. Data").size()!=2)throw new AssertionError();
        if(!"Table IV".equals(Figures.link("From Table IV.")))throw new AssertionError();
        System.out.println("Figure and table checks passed.");
    }
}
