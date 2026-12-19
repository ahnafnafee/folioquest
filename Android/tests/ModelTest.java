package app.folioquest.reader;

import java.io.IOException;
import java.util.Arrays;
import java.util.List;
import java.util.Collections;

public final class ModelTest {
    private static int checks;
    interface Test {void run()throws IOException;}
    static void reject(Test test) {
        checks++;
        try{test.run();throw new AssertionError("Unexpected acceptance in check "+checks);}
        catch(IOException expected){}
    }
    static void check(boolean ok){
        checks++;
        if(!ok)throw new AssertionError("Failed check "+checks);
    }
    public static void main(String[] args)throws IOException{
        for(String valid:new String[]{Model.DEFAULT_BASE,"https://models.example.org:8443/apis/v1/",
            "https://example.org/chat/completions","http://100.64.0.0:1234/v1","http://100.127.255.255/v1"})
            check(new Model(valid,"sample","")!=null);
        for(String bad:new String[]{"","http://example.com","http://100.63.0.1:3001","http://100.128.0.1",
                "http://100.064.1.1","http://100.64.1.999","http://100.64.1.1@other.example",
                "http://10.0.2.2","https://example.org/path?query","https://example.org#id",
                "https://example.org:0","https://example.org:65536","file:///local"})
            reject(()->new Model(bad,"sample",""));
        reject(()->new Model(Model.DEFAULT_BASE," ",""));
        reject(()->new Model(Model.DEFAULT_BASE,"sample","bad\r\nvalue"));
        Model.Pages pages=n->switch(n){
            case 0 -> Arrays.asList("older","second","third");
            case 1 -> Collections.emptyList();
            case 2 -> Arrays.asList("first","target","future");
            default -> Arrays.asList("end");
        };
        check(Model.context(n->{throw new AssertionError();},4,2,1,0).isEmpty());
        String recent=Model.context(pages,4,2,1,1);
        check(recent.equals("Page 1\nsecond\nPage 1\nthird\nPage 3\nfirst\n"));
        check(Model.context(pages,4,0,0,1).isEmpty());
        String prior=Model.context(pages,4,2,1,2);
        check(prior.equals("Page 1\nolder\nsecond\nthird\nPage 3\nfirst\n"));
        String all=Model.context(pages,4,2,1,3);
        check(all.equals(prior+"future\nPage 4\nend\n"));
        reject(()->Model.context(pages,4,2,3,3));
        reject(()->Model.context(pages,4,2,1,4));
        reject(()->Model.context(n->Arrays.asList("target","x".repeat(400001)),1,0,0,3));
        String full="Unselected before. Cadence varies. Unselected after.";
        String selected=Model.prompt(null,2,1,"Cadence",0,"What changes?",full);
        check(selected.equals("Question: What changes?\nTarget on page 3:\nCadence\nAdditional paper excerpts:\n"));
        check(!selected.contains("Unselected"));
        check(Model.prompt(null,2,1,"Cadence",1,"",full).contains("Full passage on page 3:\n"+full));
        check(Model.prompt(null,2,1,"Cadence",0,"",null).equals(Model.prompt(null,2,1,"Cadence",0,"",full)));
        reject(()->Model.prompt(null,2,1,"Cadence",5,"",full));
        reject(()->Model.prompt(null,2,1,"Cadence",1,"","x".repeat(400001)));
        System.out.println(checks+" offline model and scope checks passed");
    }
}
