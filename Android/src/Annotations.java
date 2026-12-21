package app.folioquest.reader;

import org.json.*;
import java.util.*;

/** UTF-16 offsets match Android selection handles and retain repeated occurrences. */
final class Annotations {
    enum Kind {
        HIGHLIGHT("Highlight"), BOOKMARK("Bookmark"), COMMENT("Comment"), NOTE("Sticky note");
        final String label;
        Kind(String label){this.label=label;}
        boolean written(){return this==COMMENT||this==NOTE;}
    }

    static final class Mark {
        final int page,pos,start;
        final String quote,body;
        final Kind kind;
        Mark(int page,int pos,int start,String quote,Kind kind,String body){
            this.page=page;this.pos=pos;this.start=start;this.quote=quote;this.kind=kind;this.body=body;
        }
        Mark with(Kind kind,String body){return new Mark(page,pos,start,quote,kind,body);}
        boolean matches(int page,int pos,String passage){
            return this.page==page&&this.pos==pos&&passage.startsWith(quote,start);
        }
        int end(){return start+quote.length();}
    }

    final List<Mark> all=new ArrayList<>();
    static Mark selection(int page,int pos,String passage,int offset,int a,int b){
        int left=offset+Math.min(a,b),right=offset+Math.max(a,b);
        if(a<0||b<0||offset<0||right>passage.length())return null;
        while(left<right&&Character.isWhitespace(passage.charAt(left)))left++;
        while(right>left&&Character.isWhitespace(passage.charAt(right-1)))right--;
        return left==right?null:new Mark(page,pos,left,passage.substring(left,right),Kind.HIGHLIGHT,"");
    }
    void put(Mark mark){
        if(!mark.kind.written())all.removeIf(m->m.kind==mark.kind&&m.page==mark.page&&m.pos==mark.pos
            &&m.start==mark.start&&m.quote.equals(mark.quote));
        all.add(mark);
        all.sort(Comparator.comparingInt((Mark m)->m.page).thenComparingInt(m->m.pos).thenComparingInt(m->m.start));
    }
    String encode()throws JSONException{
        JSONArray entries=new JSONArray();
        for(Mark m:all)entries.put(new JSONObject().put("page",m.page).put("pos",m.pos).put("start",m.start)
                .put("quote",m.quote).put("kind",m.kind.name()).put("body",m.body));
        return entries.toString();
    }
    static Annotations decode(String data)throws JSONException{
        Annotations result=new Annotations();
        JSONArray entries=new JSONArray(data);
        for(int i=0;i<entries.length();i++){
            JSONObject o=entries.getJSONObject(i);
            Mark mark=new Mark(o.getInt("page"),o.getInt("pos"),o.getInt("start"),o.getString("quote"),
                Kind.valueOf(o.getString("kind")),o.getString("body"));
            if(mark.page<0||mark.pos<0||mark.start<0||mark.quote.isEmpty())throw new JSONException("Invalid annotation");
            result.all.add(mark);
        }
        return result;
    }
}
