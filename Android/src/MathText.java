package app.folioquest.reader;

import java.util.ArrayList;
import java.util.List;
import java.util.regex.Pattern;

/** Local math typesetting. Spans leave the underlying text and selection offsets intact. */
final class MathText {
    static native int[] renderMath(String latex,int pixelSize,int argb);
    static final int LIMIT=512;
    private static final Pattern COMMAND=Pattern.compile(
        "\\\\(?:[dt]?frac|sqrt|sum|prod|int|lim|begin|left|vec|mathbf|mathbb|binom|sin|cos|log|exp)\\b");
    static final class Formula {
        final int start,end;
        final String latex;
        Formula(int start,int end,String latex){this.start=start;this.end=end;this.latex=latex;}
    }
    private static boolean escaped(String s,int offset){
        int n=0;
        while(offset>0&&s.charAt(--offset)=='\\')n++;
        return n%2!=0;
    }
    static List<Formula> scan(String source){
        List<Formula> formulas=new ArrayList<>();
        if(source.indexOf('$')<0&&source.indexOf('\\')<0&&source.indexOf('=')<0)return formulas;
        for(int i=0;i<source.length()&&formulas.size()<24;i++){
            char initial=source.charAt(i);
            if(initial!='$'&&initial!='\\')continue;
            String close;
            if(initial=='$')close=source.startsWith("$$",i)?"$$":"$";
            else if(source.startsWith("\\(",i))close="\\)";
            else if(source.startsWith("\\[",i))close="\\]";
            else continue;
            if(escaped(source,i))continue;
            int from=i+close.length(),until=from;
            for(;until<source.length()&&until-from<=LIMIT;until++){
                if(source.startsWith(close,until)&&!escaped(source,until))break;
            }
            if(until>=source.length()||until-from>LIMIT){i=from-1;continue;}
            String expr=source.substring(from,until).trim();
            if(close.equals("$")&&(Character.isWhitespace(source.charAt(from))
                    ||Character.isWhitespace(source.charAt(until-1))||expr.contains("\n")
                    ||expr.matches("[0-9., ]+")))continue;
            if(!expr.isEmpty())formulas.add(new Formula(i,until+close.length(),expr));
            i=until+close.length()-1;
        }
        // Accept a lone formula without delimiters. Don't reinterpret prose, URLs or prices.
        if(formulas.isEmpty()&&source.length()<=LIMIT&&source.indexOf('$')<0){
            String line=source.trim();
            boolean simple=line.matches("[A-Za-z](?:_[A-Za-z0-9])?\\s*=\\s*[A-Za-z0-9() +*/^_{.}-]+")
                    &&(line.contains("^")||line.contains("_"))&&!line.matches(".*[A-Za-z]{3}.*")
                    &&!line.matches(".*\\d\\s*[A-Za-z]{2}.*")&&!line.endsWith(".");
            if((simple||COMMAND.matcher(line).lookingAt()||line.matches("[A-Za-z](?:_[0-9A-Za-z]+)?\\s*=.*\\\\[a-zA-Z]+.*"))
                    &&!line.contains("://")&&!line.matches(".*\\b[a-zA-Z]{3,}\\s+[a-zA-Z]{3,}\\b.*")){
                int start=source.indexOf(line);
                formulas.add(new Formula(start,start+line.length(),line));
            }
        }
        return formulas;
    }

}
