package app.folioquest.reader;

import java.util.*;
import static app.folioquest.reader.Catalog.Order.*;

public final class CatalogTest {
    static void check(boolean ok){if(!ok)throw new AssertionError();}
    static Catalog.Paper paper(String file,String title,String author,int year,String venue){
        return new Catalog.Paper(file,file,0,title,author,year,venue);
    }
    public static void main(String[] args){
        List<Catalog.Paper> old=new ArrayList<>();
        for(int n=1;n<=61;n++)old.add(paper(n+". Trial "+n,"","",0,""));
        Catalog c=new Catalog(old);
        check(c.order==NUMBER&&c.descending&&c.fields.equals(EnumSet.of(NUMBER,TITLE)));
        check(c.current().size()==24&&c.current().get(0).number==61&&c.pages()==3);
        c.page=1;check(c.current().get(0).number==37);
        c.page=2;check(c.current().get(0).number==13&&c.current().size()==13);
        c.sort(NUMBER,false);check(c.page==0&&c.current().get(0).number==1);
        c.restore("","AUTHOR",false);check(c.order==NUMBER);
        c.restore("No matches","",false);check(c.pages()==0&&c.current().isEmpty());
        c=new Catalog(new ArrayList<>(Arrays.asList(
            paper("10. Zebras","","Ada",2021,"Games"),
            paper("3 - Flow","","Lee",2023,"Games"),
            paper("002_Flow analysis","","Cora",2020,"Study"),
            paper("5. Filename","Measuring flow","Young",2024,"Science"),
            paper("Examples","","",0,"Flow"))));
        c.sort(TITLE,false);check(c.current().get(0).title.equals("Examples")&&c.current().get(4).title.equals("Zebras"));
        for(Catalog.Order order:Arrays.asList(NUMBER,AUTHOR,YEAR))
            for(boolean desc:new boolean[]{true,false}){
                c.sort(order,desc);check(c.current().get(4).title.equals("Examples"));
            }
        c.restore("Flow","",false);
        check(c.order==RELEVANCE&&c.current().size()==4);
        for(int i=0;i<4;i++)check(c.current().get(i).number==new int[]{3,2,5,0}[i]);
        c.restore("LEE 2023 games","YEAR",true);check(c.order==YEAR&&c.current().size()==1);
        c.restore("","TITLE",false);check(!c.fields.contains(RELEVANCE)&&c.order==TITLE);
        c.restore("Filename","",true);check(c.current().get(0).title.equals("Measuring flow"));
        System.out.println("Catalog tests passed");
    }
}
