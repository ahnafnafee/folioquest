package app.folioquest.reader;

import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** Match numbered references without interpreting the contents of an image. */
final class Figures {
    private static final Pattern REFERENCE=Pattern.compile(
        "(?i)\\b(fig(?:ure)?s?\\.?|tables?)\\h*([a-z]?\\d+(?:\\.\\d+)*[a-z]?|[ivx]+)\\b");
    private static final Pattern CAPTION=Pattern.compile("^\\h*[.:|—–-]\\h*(.*)$");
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
            String line=lines[i].trim();
            Matcher m=REFERENCE.matcher(line);
            if(!m.lookingAt()||!name.equalsIgnoreCase(label(m)))continue;
            String rest=line.substring(m.end());
            Matcher c=CAPTION.matcher(rest);
            if(!c.matches()&&!rest.trim().isEmpty())continue;
            String title=rest.trim().isEmpty()?"":c.group(1);
            if(title.isEmpty()&&i+1<lines.length&&link(lines[i+1])==null)title=lines[i+1].trim();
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
