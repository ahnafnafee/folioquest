package app.folioquest.reader;

import java.util.Arrays;
import java.util.List;

public final class MathTextTest {
    static void test(String source,String... expected){
        List<MathText.Formula> actual=MathText.scan(source);
        if(actual.size()!=expected.length)throw new AssertionError(source+" expected "+Arrays.toString(expected));
        int end=0;
        for(int i=0;i<expected.length;i++){
            MathText.Formula f=actual.get(i);
            if(!f.latex.equals(expected[i])||f.start<end||!source.substring(f.start,f.end).contains(f.latex))
                throw new AssertionError(source);
            end=f.end;
        }
    }
    public static void main(String[] args){
        test("The length $|z|$ scales \\( x_i^2 \\).","|z|","x_i^2");
        test("$$\\frac{1}{2}$$ and \\[a+b\\]","\\frac{1}{2}","a+b");
        test("$5 and $10 or \\$25");
        test("$5$");
        test("E = mc^2","E = mc^2");
        test("x_i = y^2","x_i = y^2");
        test("v = 3 km^2");
        test("x = the value of y^2");
        test("Unclosed \\(x and $$$$");
        test("\\sqrt{x^2+y^2}","\\sqrt{x^2+y^2}");
        test("x = \\frac{a}{b}","x = \\frac{a}{b}");
        test("This sentence contains \\sqrt{x} in prose");
        test("See C:\\Program Files\\Reader");
        test("$"+"a".repeat(513)+"$");
        test("$(x+y)$, $y$","(x+y)","y");
    }
}
