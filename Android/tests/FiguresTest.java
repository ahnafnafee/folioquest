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
        Figures study=new Figures("Table 1",0);
        study.inspect(0,"Table 1 shows the cadence distribution.\nTable 1.2. A separate table.");
        if(!study.caption.isEmpty())throw new AssertionError("Prose or dotted label mistaken for caption");
        study.inspect(1,"Table 1\u2002Descriptive statistics");
        if(!study.caption.equals("Descriptive statistics")||study.page!=1)throw new AssertionError("Spaced title");
        Figures appendix=new Figures("Table IV",0);
        appendix.inspect(2,"TABLE IV\n\nRider characteristics");
        if(!appendix.caption.equals("Rider characteristics"))throw new AssertionError("Bare Roman label");
        if(!"Figure 2.1a".equals(Figures.link("See ﬁg. 2.1a.")))throw new AssertionError("Ligature");
        if(!"Figure I.14".equals(Figures.link("Figure I.14: Mean error.")))throw new AssertionError("Roman appendix");
        Figures narrow=new Figures("Figure 1",0);
        narrow.inspect(1,"Figure 1. A\nstandard\ncycling\nsystem with\nfeedback.\nnext paragraph");
        if(!narrow.caption.equals("A standard cycling system with feedback."))throw new AssertionError("Narrow caption");
        Figures numbered=new Figures("Table 1",0);
        numbered.inspect(44,"1 Tables\n2 Table 1: Participant demographics");
        if(!numbered.caption.equals("Participant demographics")||numbered.page!=44)throw new AssertionError("Line number");
        Figures isolated=new Figures("Figure 1",0);
        isolated.inspect(26,"26\nFig 1.");
        if(!isolated.caption.equals("Fig 1.")||isolated.page!=26)throw new AssertionError("Label-only page");
        Figures wide=new Figures("Figure 10",0);
        String title="Slip ratio function for each of the two locomotion models";
        wide.inspect(8,"Fig. 10 "+title+"\ntwo different simulations were performed.");
        if(!title.equals(wide.caption))throw new AssertionError("Adjacent column mistaken for caption");
        int[] pixels=new int[600*800];
        java.util.Arrays.fill(pixels,0xffffffff);
        for(int y=100;y<270;y++)java.util.Arrays.fill(pixels,y*600+90,y*600+510,0xff000000);
        int[] crop=Figures.region(pixels,600,800,300,282,294,false);
        if(crop==null||crop[0]>90||crop[2]<510||crop[1]>100||crop[3]>=282)throw new AssertionError("Figure above caption");
        if(Figures.region(pixels,600,800,300,75,87,true)==null)throw new AssertionError("Table below caption");
        java.util.Arrays.fill(pixels,0xffffffff);
        for(int y=100;y<270;y+=14)java.util.Arrays.fill(pixels,y*600+90,y*600+510,0xff000000);
        if(Figures.region(pixels,600,800,300,282,294,false)!=null)throw new AssertionError("Prose crop");
        System.out.println("Figure and table checks passed.");
    }
}
