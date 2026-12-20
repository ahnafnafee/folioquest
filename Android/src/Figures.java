package app.folioquest.reader;

import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** Match numbered references without interpreting the contents of an image. */
final class Figures {
    private static final Pattern REFERENCE=Pattern.compile(
        "(?i)\\b((?:fi|ﬁ)g(?:ure)?s?\\.?|tables?)\\h*([a-z]?\\d+(?:\\.\\d+)*[a-z]?|[ivx]+(?:\\.\\d+)*)\\b");
    private static final Pattern CAPTION=Pattern.compile("^\\h*(?:[.:|—–-]\\h*|(?=\\p{Lu}|\\([a-z]\\)))(.*)$");
    private static final Pattern LINE_NUMBER=Pattern.compile("^\\d{1,3}\\h+");
    static String label(Matcher m){
        return (m.group(1).equalsIgnoreCase("table")||m.group(1).equalsIgnoreCase("tables")?"Table ":"Figure ")+m.group(2);
    }
    static String link(String text){
        Matcher m=REFERENCE.matcher(text);
        return m.find()?label(m):null;
    }
    final String name;
    int page, descriptionPage;
    String caption="",description="";
    Figures(String label,int origin){name=label;page=origin;}
    void inspect(int index,String raw){
        String[] lines=raw.split("\\R");
        for(int i=0;i<lines.length;i++){
            String original=lines[i].trim();
            String line=LINE_NUMBER.matcher(original).replaceFirst("");
            Matcher m=REFERENCE.matcher(line);
            if(!m.lookingAt()||!name.equalsIgnoreCase(label(m)))continue;
            String rest=line.substring(m.end());
            if(!original.equals(line)&&!rest.matches("^\\h*[.:|—–-].*"))continue;
            Matcher c=CAPTION.matcher(rest);
            if(!c.matches()&&!rest.trim().isEmpty())continue;
            String title=rest.trim().isEmpty()?"":c.group(1);
            int next=i+1;
            if(title.isEmpty()){
                while(next<lines.length&&lines[next].trim().isEmpty())next++;
                if(next<lines.length&&link(lines[next])==null)title=lines[next++].trim();
                if(title.isEmpty()&&caption.isEmpty()){
                    boolean standalone=true;
                    for(int other=0;other<lines.length;other++){
                        if(other!=i&&lines[other].codePoints().anyMatch(Character::isLetter)){
                            standalone=false;
                            break;
                        }
                    }
                    if(standalone)title=line;
                }
            }
            // Avoid pulling prose from an adjacent column into a long title.
            int limit=name.length()+title.length()+2<32?12:0;
            for(int end=Math.min(next+limit,lines.length);next<end&&!title.isEmpty();next++){
                if(".!?:;".indexOf(title.charAt(title.length()-1))>=0)break;
                String continuation=lines[next].trim();
                if(continuation.isEmpty()||!Character.isLowerCase(continuation.codePointAt(0))
                    ||REFERENCE.matcher(continuation).lookingAt()
                    ||title.length()+continuation.length()>450)break;
                title+=" "+continuation;
            }
            if(!title.isEmpty()&&caption.isEmpty()){
                caption=title;page=index;
            }
        }
        if(!description.isEmpty())return;
        for(String passage:Passages.parse(raw)){
            Matcher m=REFERENCE.matcher(passage);
            while(m.find()){
                if(!name.equalsIgnoreCase(label(m)))continue;
                String rest=passage.substring(m.end());
                if(m.start()==0&&(CAPTION.matcher(rest).matches()||rest.trim().isEmpty()))continue;
                if(passage.length()>name.length()+12){
                    description=passage;descriptionPage=index;return;
                }
            }
        }
    }
}
