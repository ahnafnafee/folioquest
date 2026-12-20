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
        // Preserve the indices used by saved places and the contents view.
        result.replaceAll(Passages::repairPunctuation);
        return result;
    }
    // One page image covers a whole run of unreadable formula fragments.
    // Keep the underlying indices for the contents list and saved locations.
    static int adjacent(List<String> items,int pos,int direction){
        if(direction!=1&&direction!=-1)throw new IllegalArgumentException("Expected previous or next");
        int next=pos+direction;
        if(showPrinted(items.get(pos))){
            while(next>=0&&next<items.size()&&showPrinted(items.get(next)))next+=direction;
        }
        return next;
    }
    static boolean showPrinted(String text){
        if(needsOriginal(text))return true;
        // A text layer does not record which symbols sit above an integral or sum.
        if(text.indexOf('=')<0||text.indexOf('\\')>=0||text.indexOf('$')>=0)return false;
        for(int i=0;i<text.length();i++)if("∫∬∭∮∑∏√∂∇".indexOf(text.charAt(i))>=0)return true;
        return false;
    }
    static boolean needsOriginal(String text){
        for(int i=0;i<text.length();i++){
            char c=text.charAt(i);
            if(c=='\ufffd'||c=='\uff00'||Character.getType(c)==Character.PRIVATE_USE||
                    Character.isISOControl(c)&&!Character.isWhitespace(c))return true;
        }
        return false;
    }
    private static final Pattern BAD_DASH=Pattern.compile("(?<=[a-zA-Z\\]])Ð(?=[a-zA-Z])");
    private static final Pattern BAD_RANGE=Pattern.compile("\\[([0-9]+)±([0-9]+)\\]");
    private static final Pattern BAD_QUOTE=Pattern.compile("(?<!\\S)ª([a-zA-Z].*?)º(?=$|[\\s.,;:)])");
    private static String repairPunctuation(String text){
        if(text.contains("://"))return text;
        if(text.indexOf('Ð')>=0)text=BAD_DASH.matcher(text).replaceAll("—");
        if(text.indexOf('ª')>=0)text=BAD_QUOTE.matcher(text).replaceAll("“$1”");
        if(text.indexOf('±')<0)return text;
        java.util.regex.Matcher ranges=BAD_RANGE.matcher(text);
        StringBuffer out=new StringBuffer();
        while(ranges.find()){
            try{
                int first=Integer.parseInt(ranges.group(1)),last=Integer.parseInt(ranges.group(2));
                if(first>0&&first<last)ranges.appendReplacement(out,"[$1–$2]");
            }catch(NumberFormatException ignored){ /* Not a citation number. */ }
        }
        return ranges.appendTail(out).toString();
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
