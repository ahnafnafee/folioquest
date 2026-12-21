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
    // Coordinates are in rendered pixels. Require a graphic separated from prose by
    // whitespace. Leave ambiguous layouts to the full-page viewer.
    static int[] region(int[] pixels,int w,int h,int cx,int top,int bottom,boolean table){
        if(cx<0||cx>=w||top<=0||bottom<=top||bottom>=h)return null;
        int unit=Math.max(3,bottom-top);
        int edge=table?bottom:top,dir=table?1:-1;
        int left=0,right=w;
        // A continuous white gutter alongside the caption separates two-column papers.
        if(Math.abs(cx-w/2)>w/9){
            int gap=0;
            for(int x=w*46/100;x<w*54/100;x++){
                boolean white=true;
                for(int y=Math.max(0,top-(table?0:h/5));y<Math.min(h,bottom+(table?h/5:0));y+=2){
                    if(ink(pixels[y*w+x])){white=false;break;}
                }
                gap=white?gap+1:0;
                if(gap>=w/55){
                    if(cx<w/2)right=x-gap/2;else left=x-gap/2;
                    break;
                }
            }
        }
        int first=-1,last=-1,min=right,max=left,run=0,longest=0,lines=0;
        for(int d=1;d<h*2/3;d++){
            int y=edge+dir*d;
            if(y<0||y>=h)break;
            int lo=right,hi=left,count=0;
            for(int x=left;x<right;x++){
                if(ink(pixels[y*w+x])){lo=Math.min(lo,x);hi=x;count++;}
            }
            if(hi<lo){
                run=0;
                if(first<0&&d>unit*5)return null;
                if(last>=0&&d-last>unit*1.1)break;
                continue;
            }
            if(first<0)first=d;
            min=Math.min(min,lo);max=Math.max(max,hi);last=d;
            longest=Math.max(longest,++run);
            if(count>(right-left)/3)lines++;
        }
        if(last-first<unit*3||max-min<w/7||last>=h*2/3-1)return null;
        if(longest<unit*1.6&&(!table||lines<3))return null;
        int a=edge+dir*first,b=edge+dir*last,pad=unit/2;
        return new int[]{Math.max(left,min-pad),Math.max(0,Math.min(a,b)-pad),
            Math.min(right,max+pad+1),Math.min(h,Math.max(a,b)+pad+1)};
    }
    private static boolean ink(int pixel){
        return ((pixel>>16)&255)+(pixel>>8&255)+(pixel&255)<690;
    }
}
