package app.folioquest.reader;

import java.util.List;

public final class ContentsIndexTest {
    static void check(boolean value){if(!value)throw new AssertionError();}
    public static void main(String[] args){
        check(ContentsIndex.heading("2.1 Experimental design").equals("Experimental design"));
        check(ContentsIndex.heading("III. Methods").equals("Methods"));
        check(ContentsIndex.heading("Results:").equals("Results"));
        check(ContentsIndex.heading("RELATED WORK").equals("RELATED WORK"));
        for(String s:new String[]{"DOI: 10.1122/1234","doi.org/10.1234/test","10.1234/paper.2","Figure 3. Signals",
            "ACCEPTED FOR PUBLICATION","https://example.com","ISBN 2024","REFERENCES .... 13","Table 1","42","The participants rode bicycles."}){
            if(ContentsIndex.heading(s)!=null)throw new AssertionError(s);
        }
        String raw="Abstract\nThe riders exercised.\n1 Introduction\nThe game was adaptive.\n2.1 Methods\nCadence was recorded.";
        List<ContentsIndex.Section> sections=ContentsIndex.sections(raw,0);
        check(sections.size()==3);
        check(sections.get(0).passage==0&&sections.get(1).passage==2&&sections.get(2).passage==3);
        check(ContentsIndex.sections("",0).isEmpty());
        System.out.println("Contents headings and destinations passed");
    }
}
