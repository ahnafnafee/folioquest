package app.folioquest.reader;

import java.io.IOException;

public class PairingTest {
    private static int checks;
    private static void check(String link, boolean debug, boolean expected) {
        boolean accepted;
        try {
            new Library(link,debug);
            accepted=true;
        } catch (IOException rejected) {
            accepted=false;
        }
        checks++;
        if (accepted!=expected) throw new AssertionError("Unexpected pairing result for case "+checks);
    }
    public static void main(String[] args) {
        String suffix=":47836#test-token";
        for(String ip:new String[]{"100.64.0.0","100.127.255.255","100.81.255.1"})
            check("http://"+ip+suffix,false,true);
        check("http://10.0.2.2"+suffix,true,true);
        for(String ip:new String[]{"100.63.0.0","100.128.0.1","127.0.0.1","10.0.2.2",
                "100.111.256.1","100.64.0.1@localhost","100.64.0.1/anything","100.064.0.1"})
            check("http://"+ip+suffix,false,false);
        String host="reader-one.id42.opentunnel.xyz";
        String url="https://"+host;
        check(url+"#test-token",false,true);
        check("https://a.b.opentunnel.xyz#test-token",true,true);
        for(String bad:new String[]{"http://"+host,"https://opentunnel.xyz",
                "https://reader.opentunnel.xyz","https://extra."+host,url+".evil.org",
                url+"@example.org","https://user@"+host,url+":8080",url+":443",url+"/",
                url+"/path",url+"?redirect=example.org",url+"#duplicate",url+".",
                "https://-bad.id.opentunnel.xyz","https://bad-.id.opentunnel.xyz",
                "https://bad.id.opentunnel-xyz","https://bad..opentunnel.xyz",
                "https://bad.id.opentunne1.xyz","https://"+"a".repeat(64)+".id.opentunnel.xyz"})
            check(bad+"#test-token",true,false);
        check(url+"#tiny",false,false);
        for(String bare:new String[]{url,url+"/",url+"#"}){
            try{
                new Library(bare,false);
                throw new AssertionError("Accepted an address without a code");
            }catch(IOException expected){
                if(!expected.getMessage().contains("Missing pairing code") || expected.getMessage().contains(host))
                    throw new AssertionError("Missing private pairing guidance");
                checks++;
            }
        }
        System.out.println(checks+" pairing checks passed.");
    }
}
