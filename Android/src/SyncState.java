package app.folioquest.reader;

import java.io.IOException;
import java.util.*;
import org.json.*;

/** The wire record keeps its original anchors. Only the local view is re-indexed. */
final class SyncState {
    interface Pages { List<String> get(int page) throws IOException; }

    private final JSONObject state, marks;
    private final Pages pages;
    private final Map<Integer,List<String>> cache=new HashMap<>();
    private int page,pos;
    private String annotations,learned;
    private final List<Item> projected=new ArrayList<>();

    private static final class Item {
        final String id;
        final Annotations.Mark mark;
        Item(String id,Annotations.Mark mark){this.id=id;this.mark=mark;}
        boolean matches(Annotations.Mark other){
            return mark.page==other.page && mark.pos==other.pos && mark.kind==other.kind
                && (mark.kind==null || (mark.start==other.start && mark.quote.equals(other.quote)));
        }
    }

    SyncState(String key,JSONObject snapshot,Pages pages)throws JSONException,IOException{
        this.pages=pages;
        if(snapshot==null || snapshot.length()==0){
            state=new JSONObject().put("key",key).put("name","").put("marks",new JSONObject())
                .put("progress",progress(0,0,0,""));
        }else{
            if(!key.equals(snapshot.getString("key")))throw new JSONException("Wrong paper");
            state=new JSONObject(snapshot.toString());
        }
        marks=state.getJSONObject("marks");
        project();
    }

    JSONObject json(){return state;}
    int page(){return page;}
    int pos(){return pos;}
    String annotations(){return annotations;}
    String learned(){return learned;}

    private static JSONObject progress(long at,int page,int pos,String text)throws JSONException{
        return new JSONObject().put("at",at).put("page",page).put("pos",pos).put("text",text==null?"":text);
    }

    private List<String> lines(int page)throws IOException{
        if(!cache.containsKey(page)){
            List<String> lines=pages==null?null:pages.get(page);
            cache.put(page,lines==null?Collections.emptyList():lines);
        }
        return cache.get(page);
    }

    private int locate(JSONObject value)throws JSONException,IOException{
        int p=value.getInt("page"),i=value.getInt("pos");
        if(p<0 || i<0)throw new JSONException("Invalid paper location");
        List<String> lines=lines(p);
        if(lines.isEmpty())return i;
        String text=value.getString("text");
        if(!text.isEmpty()){
            if(i<lines.size()&&lines.get(i).equals(text))return i;
            int found=lines.indexOf(text);
            if(found>=0)return found;
        }
        String phrase=value.optString("quote",text);
        int found=-1;
        if(!phrase.isEmpty()){
            for(int k=0;k<lines.size();k++)if(lines.get(k).contains(phrase)){
                if(k==i)return k;
                if(found==-1)found=k;
                else found=-2;
            }
        }
        return found>=0?found:Math.min(i,lines.size()-1);
    }

    private void project()throws JSONException,IOException{
        JSONObject progress=state.getJSONObject("progress");
        page=progress.getInt("page");
        pos=locate(progress);
        projected.clear();
        Annotations a=new Annotations();
        Learned ideas=new Learned();
        ArrayList<String> ids=new ArrayList<>();
        for(Iterator<String> it=marks.keys();it.hasNext();){
            String id=it.next();
            if(!marks.getJSONObject(id).getBoolean("deleted"))ids.add(id);
        }
        ids.sort(Comparator.comparingLong(id->marks.optJSONObject(id).optLong("at")));
        for(String id:ids){
            JSONObject value=marks.getJSONObject(id);
            int p=value.getInt("page"),i=locate(value),start=value.getInt("start");
            String kind=value.getString("kind"),quote=value.getString("quote");
            if(quote.isEmpty())quote=value.getString("text");
            if(quote.isEmpty()||start<0)continue;
            String line=lines(p).isEmpty()?"":lines(p).get(i);
            if(!line.startsWith(quote,start)){
                int index=line.indexOf(quote);
                if(index>=0&&index==line.lastIndexOf(quote))start=index;
            }
            Annotations.Kind type;
            switch(kind){
                case "idea":
                    type=null;
                    if(ideas.marked(p,i))continue;
                    ideas.toggle(p,i,quote);
                    break;
                case "note":case "sticky":type=Annotations.Kind.NOTE;break;
                case "bookmark":type=Annotations.Kind.BOOKMARK;break;
                case "highlight":type=Annotations.Kind.HIGHLIGHT;break;
                case "comment":type=Annotations.Kind.COMMENT;break;
                default:continue;
            }
            Annotations.Mark mark=new Annotations.Mark(p,i,start,quote,type,value.getString("body"));
            if(type!=null)a.all.add(mark);
            projected.add(new Item(id,mark));
        }
        annotations=a.encode();
        learned=ideas.encode();
    }

    void merge(JSONObject incoming)throws JSONException,IOException{
        if(!state.getString("key").equals(incoming.getString("key")))throw new JSONException("Wrong paper");
        JSONObject next=incoming.getJSONObject("progress");
        if(next.getLong("at")>=state.getJSONObject("progress").getLong("at"))state.put("progress",next);
        JSONObject remote=incoming.getJSONObject("marks");
        for(Iterator<String> it=remote.keys();it.hasNext();){
            String id=it.next();
            JSONObject value=remote.getJSONObject(id);
            if(!marks.has(id)||value.getLong("at")>=marks.getJSONObject(id).getLong("at"))marks.put(id,value);
        }
        project();
    }

    // Match identical entries first so edits to duplicate comments keep their own IDs.
    private static Item take(List<Item> pending,Annotations.Mark mark,boolean exact){
        for(Iterator<Item> it=pending.iterator();it.hasNext();){
            Item item=it.next();
            if(item.matches(mark)&&(!exact||item.mark.body.equals(mark.body))){
                it.remove();
                return item;
            }
        }
        return null;
    }

    JSONObject capture(long updated,int p,int i,String text,String annotations,String learned)throws JSONException,IOException{
        JSONObject old=state.getJSONObject("progress");
        i=Math.max(0,i);
        if(p>=0 && (page!=p || pos!=i || old.getLong("at")==0))
            state.put("progress",progress(Math.max(updated,old.getLong("at")+1),p,i,text));

        List<Item> pending=new ArrayList<>(projected);
        List<Annotations.Mark> local=Annotations.decode(annotations).all;
        JSONArray ideas=new JSONArray(learned);
        for(int n=0;n<ideas.length();n++){
            JSONArray idea=ideas.getJSONArray(n);
            local.add(new Annotations.Mark(idea.getInt(0),idea.getInt(1),0,idea.getString(2),null,""));
        }
        for(Iterator<Annotations.Mark> it=local.iterator();it.hasNext();){
            if(take(pending,it.next(),true)!=null)it.remove();
        }
        for(Annotations.Mark mark:local){
            Item existing=take(pending,mark,false);
            if(existing!=null){
                JSONObject previous=marks.getJSONObject(existing.id);
                previous.put("body",mark.body).put("at",Math.max(updated,previous.getLong("at")+1));
                continue;
            }
            String kind=mark.kind==null?"idea":mark.kind==Annotations.Kind.NOTE?"sticky":mark.kind.name().toLowerCase(Locale.ROOT);
            List<String> lines=lines(mark.page);
            String line=mark.pos<lines.size()?lines.get(mark.pos):mark.kind==null?mark.quote:"";
            // Replaying an upload after a timeout must keep the same identity.
            // Distinct creations (including re-adding a deleted mark) get new IDs.
            String seed=new JSONArray().put(state.getString("key")).put(kind).put(mark.page)
                .put(mark.pos).put(mark.start).put(mark.quote).put(mark.body).toString();
            String id;
            int occurrence=0;
            do{
                id=UUID.nameUUIDFromBytes((seed+":"+occurrence++).getBytes(java.nio.charset.StandardCharsets.UTF_8)).toString();
            }while(marks.has(id));
            marks.put(id,progress(updated,mark.page,mark.pos,line)
                .put("kind",kind).put("start",mark.start).put("quote",mark.quote)
                .put("body",mark.body).put("deleted",false));
        }
        for(Item removed:pending){
            JSONObject value=marks.getJSONObject(removed.id);
            value.put("deleted",true).put("at",Math.max(updated,value.getLong("at")+1));
        }
        project();
        return state;
    }
}
