package app.folioquest.reader;

import static app.folioquest.reader.Annotations.*;

public final class AnnotationsTest {
    static void check(boolean result){if(!result)throw new AssertionError();}
    public static void main(String[] args)throws Exception{
        String passage="\uD83D\uDEB2 fast, then fast again";
        int start=passage.lastIndexOf("fast");
        Mark m=selection(2,3,passage,start-1,6,0);
        check(m.start==start&&m.quote.equals("fast")&&m.end()==start+4);
        check(m.matches(2,3,passage)&&!m.matches(2,2,passage)&&!m.matches(0,3,passage));
        check(!m.matches(2,3,"fast"));
        check(selection(2,3,passage,0,2,3)==null);
        check(selection(2,3,passage,0,-1,2)==null);
        check(selection(2,3,passage,0,2,200)==null);
        Annotations marks=new Annotations();
        for(Kind kind:Kind.values())marks.put(m.with(kind,kind.written()?"line 1\nline 2":""));
        marks.put(m);
        marks.put(m.with(Kind.BOOKMARK,""));
        marks.put(selection(2,3,passage,0,3,7));
        marks=Annotations.decode(marks.encode());
        check(marks.all.size()==5&&marks.all.get(0).start==3);
        check(marks.all.get(1).body.equals("line 1\nline 2"));
        Mark first=marks.all.remove(1);
        marks.put(first.with(first.kind,"edited"));
        check(Annotations.decode(marks.encode()).all.get(4).body.equals("edited"));
        marks.all.clear();
        check(Annotations.decode(marks.encode()).all.isEmpty());
    }
}
