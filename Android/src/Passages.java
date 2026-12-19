package app.folioquest.reader;

import java.util.ArrayList;
import java.util.List;
import java.util.regex.Pattern;

final class Passages {
    private static final Pattern PROSE=Pattern.compile("(?:\\p{L}{2,}[\\h,]+){3,}\\p{L}+");
    static List<String> parsePage(String raw,int pageNumber){
        String page=raw.trim();
        if(PROSE.matcher(page).find()){
            String number=String.valueOf(pageNumber);
            page=page.replaceFirst("^"+number+"\\h*\\R","")
                     .replaceFirst("\\R\\h*"+number+"$","");
        }
        return parse(page);
    }
    private static final Pattern CLOSING=Pattern.compile("[”’\")]+$");
    private static final Pattern END=Pattern.compile("[.!?。！？]$");
    private static final Pattern CAPTION=Pattern.compile("(?i)^(?:fig(?:ure)?\\.?|table)\\s*(?:[a-z]?\\d+(?:\\.\\d+)*[a-z]?|[ivx]+)\\s*[.:|—–-]\\s*\\S");
    private static final Pattern SHORT=Pattern.compile("(Dr|Mr|Mrs|Ms|Fig|Figs|al|vs|e\\.g|i\\.e|Prof|Eq|Eqs|No)\\.");
    static List<String> parse(String raw) {
        String clean=raw.replace("\u0002","").replace("\u00ad","")
            .replaceAll("(?im)^\\h*abstract\\b[.:—–�\\h-]*","\nAbstract\n");
        List<String> result=new ArrayList<>();
        StringBuilder paragraph=new StringBuilder();
        for(String row:clean.split("\\R")){
            String line=row.trim().replaceAll("\\s+"," ");
            if(line.isEmpty()){
                emit(paragraph,result);
                continue;
            }
            if(line.equals("Abstract") || CAPTION.matcher(line).find() || line.matches("[\\p{Lu}][\\p{Lu}0-9 &-]{3,62}")
                || line.matches("https?://\\S+") || line.matches("\\S+ *=.*[+*/^(√].*")){
                emit(paragraph,result);
                result.add(line);
            }else paragraph.append(line).append(' ');
        }
        emit(paragraph,result);
        return result;
    }
    private static void emit(StringBuilder text,List<String> result){
        String paragraph=text.toString().trim();
        text.setLength(0);
        if(paragraph.isEmpty())return;
        for(String word:paragraph.split("\\s+")){
            if(text.length()>0)text.append(' ');
            text.append(word);
            String clean=CLOSING.matcher(word).replaceFirst("");
            boolean end=END.matcher(clean).find() && !SHORT.matcher(clean).matches();
            if(end||text.length()>900){
                result.add(text.toString());
                text.setLength(0);
            }
        }
        if(text.length()>0)result.add(text.toString());
        text.setLength(0);
    }
}
