package app.folioquest.reader;
import org.json.*;
import java.util.*;

public class SyncStateTest {
    static void check(boolean condition){if(!condition)throw new AssertionError();}
    public static void main(String[] args)throws Exception {
        String text="\u03b1\ud83d\ude80 pace pace";
        String key="test";
        SyncState.Pages pages=p->Arrays.asList("intro",text);
        SyncState phone=new SyncState(key,null,pages);
        Annotations a=new Annotations();
        a.put(new Annotations.Mark(2,1,text.lastIndexOf("pace"),"pace",Annotations.Kind.COMMENT,"A"));
        Learned ideas=new Learned();
        ideas.toggle(2,1,text);
        JSONObject wire=phone.capture(100,2,1,text,a.encode(),ideas.encode());
        JSONObject records=wire.getJSONObject("marks");
        check(records.length()==2);
        String comment="";
        for(Iterator<String> it=records.keys();it.hasNext();){
            String id=it.next();
            if(records.getJSONObject(id).getString("kind").equals("comment"))comment=id;
        }
        check(records.getJSONObject(comment).getInt("start")==9);
        JSONObject retried=new SyncState(key,null,pages).capture(105,2,1,text,a.encode(),ideas.encode());
        check(retried.getJSONObject("marks").has(comment));
        SyncState reopened=new SyncState(key,wire,pages);
        check(reopened.page()==2&&reopened.pos()==1);
        check(Learned.decode(reopened.learned()).marked(2,1));
        JSONObject saved=reopened.capture(200,2,1,text,a.encode(),ideas.encode());
        check(saved.getJSONObject("progress").getLong("at")==100);
        check(saved.getJSONObject("marks").getJSONObject(comment).getLong("at")==100);
        a.all.set(0,a.all.get(0).with(Annotations.Kind.COMMENT,"B"));
        reopened.capture(300,2,1,text,a.encode(),ideas.encode());
        check(saved.getJSONObject("marks").getJSONObject(comment).getString("body").equals("B"));
        JSONObject note=new JSONObject(records.getJSONObject(comment).toString());
        note.put("pos",0).put("kind","note").put("quote",text).put("start",0).put("body","desktop");
        records.put("pc",note);
        wire.getJSONObject("progress").put("pos",0).put("at",500);
        reopened.merge(wire);
        check(reopened.pos()==1);
        check(Annotations.decode(reopened.annotations()).all.size()==2);
        JSONObject combined=reopened.capture(600,2,1,text,reopened.annotations(),reopened.learned());
        check(combined.getJSONObject("progress").getLong("at")==500);
        check(combined.getJSONObject("marks").getJSONObject("pc").getString("kind").equals("note"));
        reopened.capture(700,2,1,text,"[]","[]");
        reopened.merge(wire);
        check(reopened.annotations().equals("[]")&&reopened.learned().equals("[]"));
        try{reopened.merge(new JSONObject().put("key","other"));throw new AssertionError();}
        catch(JSONException expected){}
        System.out.println("Sync state checks passed");
    }
}
