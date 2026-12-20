package app.folioquest.reader;

import java.util.*;
import java.util.regex.Pattern;

/** Local PDF headings with destinations in the same passage stream as the reader. */
final class ContentsIndex {
    static final class Section {
        final String title;
        final int passage;
        Section(String title,int passage){this.title=title;this.passage=passage;}
    }
    private static final Pattern METADATA=Pattern.compile(
        "(?i)\\b(?:doi|orcid|isbn|issn|arxiv|pmid|copyright|received|accepted|published|vol\\.?|keywords?|proceedings|preprint|correspondence|fig(?:ure)?s?|tables?|pages?)\\b|@|https?[:/]|www\\.|10\\.\\d{4,9}/|©|\\.{3}");
    private static final Pattern NUMBER=Pattern.compile("^(?:\\d{1,2}(?:\\.\\d{1,2}){0,3}|[IVX]{1,5})[.)]?\\s+");
    private static final Pattern COMMON=Pattern.compile(
        "(?i)abstract|introduction|background|motivation|related work|literature review|prior work|research questions?|materials and methods|methods?|methodology|participants|procedure|study design|data collection|(?:statistical |data )?analysis|results?|findings|discussion|limitations|future work|conclusions?|acknowledg(?:e)?ments?|references|bibliography|appendix(?: [A-Z])?|supplementary material");
    static String heading(String raw){
        String line=raw.replace("\u00ad","").trim().replaceAll("\\s+"," ");
        if(line.length()<3||line.length()>84||METADATA.matcher(line).find())return null;
        String name=NUMBER.matcher(line).replaceFirst("").replaceFirst("[:.]$","").trim();
        if(COMMON.matcher(name).matches())return name;
        if(!name.matches("\\p{Lu}[\\p{L}\\p{M}0-9 &'’()–-]{2,}")||name.split(" ").length>9)return null;
        if(NUMBER.matcher(line).find()||name.contains(" ")&&name.equals(name.toUpperCase(Locale.ROOT)))return name;
        return null;
    }
    static List<Section> sections(String raw,int page){
        List<Section> found=new ArrayList<>();
        List<String> parts=Passages.parsePage(raw,page+1);
        if(parts.isEmpty())return found;
        int start=0;
        Set<String> seen=new HashSet<>();
        for(String line:raw.split("\\R")){
            String name=heading(line);
            if(name==null||Passages.needsOriginal(name)||!seen.add(name.toLowerCase(Locale.ROOT)))continue;
            for(int i=start;i<parts.size();i++){
                if(parts.get(i).contains(name)){
                    found.add(new Section(name,i));start=i;break;
                }
            }
            if(found.size()==16)break;
        }
        return found;
    }
}
