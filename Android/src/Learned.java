package app.folioquest.reader;

import org.json.*;
import java.util.*;
import java.util.regex.*;

/** Reader-chosen ideas in the order they were marked, independent of reading order. */
final class Learned {
    static final class Idea {
        final int page,pos;
        final String quote;
        Idea(int page,int pos,String quote){this.page=page;this.pos=pos;this.quote=quote;}
        boolean same(int p,int i){return p==page&&i==pos;}
        String key(){return page+"/"+pos;}
    }
    private final LinkedHashMap<String,Idea> ideas=new LinkedHashMap<>();
    int count(){return ideas.size();}
    boolean marked(int page,int pos){return ideas.containsKey(page+"/"+pos);}
    void toggle(int page,int pos,String text){
        Idea idea=new Idea(page,pos,text);
        if(ideas.remove(idea.key())==null)ideas.put(idea.key(),idea);
    }
    Idea previous(int page,int pos){
        Idea last=null;
        for(Idea i:ideas.values())if(!i.same(page,pos))last=i;
        return last;
    }
    static Learned decode(String json)throws JSONException{
        Learned result=new Learned();
        JSONArray entries=new JSONArray(json);
        for(int i=0;i<entries.length();i++){
            JSONArray a=entries.getJSONArray(i);
            Idea idea=new Idea(a.getInt(0),a.getInt(1),a.getString(2));
            result.ideas.put(idea.key(),idea);
        }
        return result;
    }
    String encode(){
        JSONArray entries=new JSONArray();
        for(Idea i:ideas.values())entries.put(new JSONArray().put(i.page).put(i.pos).put(i.quote));
        return entries.toString();
    }
    private static final Pattern WORD=Pattern.compile("\\p{L}{5,}");
    private static final Set<String> STOP=new HashSet<>(Arrays.asList(
        "there","their","these","those","however","other","where","which","using","about","would","while",
        "study","paper","results","figure","participants","through","between","during","before","after","could",
        "different","previous","because","therefore","based","within","first","second","present","following"));
    private static Set<String> terms(String text){
        Matcher matcher=WORD.matcher(text.toLowerCase(Locale.ROOT));
        Set<String> words=new LinkedHashSet<>();
        while(matcher.find())if(!STOP.contains(matcher.group()))words.add(matcher.group());
        return words;
    }
    static String cue(Idea last,String current){
        Set<String> words=terms(current);
        words.retainAll(terms(last.quote));
        String best="";
        for(String word:words)if(word.length()>best.length())best=word;
        if(!best.isEmpty())return "Shared idea · "+best;
        String quote=last.quote.trim().replaceAll("\\s+"," ");
        if(quote.codePointCount(0,quote.length())>50)quote=quote.substring(0,quote.offsetByCodePoints(0,49))+"…";
        return "Last idea · "+quote;
    }
}
