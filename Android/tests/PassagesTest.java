package app.folioquest.reader;
import java.util.Arrays;
public class PassagesTest {
    static void check(String text,String... expected){
        if(!Passages.parse(text).equals(Arrays.asList(expected)))throw new AssertionError(text);
    }
    public static void main(String[] args){
        check("RIGHT COLUMN\nWhy did the difficulty change?","RIGHT COLUMN","Why did the difficulty change?");
        check("Title\r\nAbstract. Exercise games\r\ncan be fun. Why?", "Title","Abstract","Exercise games can be fun.","Why?");
        check("ABSTRACT—A test.","Abstract","A test.");
        check("  \n");
        String prose="The first group cycled faster.";
        if(!Passages.parsePage("1\n"+prose,1).equals(Arrays.asList(prose)))throw new AssertionError();
        if(!Passages.parsePage(prose+"\r\n2\n",2).equals(Arrays.asList(prose)))throw new AssertionError();
        if(!Passages.parsePage(prose+"\n3",2).equals(Arrays.asList(prose,"3")))throw new AssertionError();
        if(!Passages.parsePage("1",1).equals(Arrays.asList("1")))throw new AssertionError();
        check("Most researchÐincluding studies\n[12±14]Ðfocuses on adaptation.",
              "Most research—including studies [12–14]—focuses on adaptation.");
        check("Mean 146.13±17.64, [5±2], ±3.","Mean 146.13±17.64, [5±2], ±3.");
        check("Ðorđe, 1ª and 2º.","Ðorđe, 1ª and 2º.");
        check("ªStudy title,º in Proc.","“Study title,” in Proc.");
        if(!Passages.needsOriginal("a � b")||!Passages.needsOriginal("x\ue064")||
           !Passages.needsOriginal("n \u0001 3")||Passages.needsOriginal("β ± σ\nΔv ≤ 3"))
            throw new AssertionError("Unmapped symbol check");
        System.out.println("Passage and symbol checks passed.");
    }
}
