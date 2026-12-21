package app.folioquest.reader;

import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
import org.json.JSONObject;

// Run in its own JVM. No network requests or real pairing codes.
public final class PcModelsTest {
    private static Fake connection;
    private static int code=200, checks;
    private static boolean legacy,timeout;
    private static String response;
    private static final class Fake extends HttpURLConnection {
        final ByteArrayOutputStream body=new ByteArrayOutputStream();
        Fake(URL url){super(url);}
        public void connect(){}
        public boolean usingProxy(){return false;}
        public void disconnect(){}
        public int getResponseCode()throws IOException{
            if(timeout)throw new SocketTimeoutException();
            return legacy&&url.getPath().equals("/health")?404:code;
        }
        public InputStream getErrorStream(){return getInputStream();}
        public InputStream getInputStream(){return new ByteArrayInputStream(response.getBytes(StandardCharsets.UTF_8));}
        public OutputStream getOutputStream(){return body;}
    }
    private static void check(boolean ok){
        checks++;
        if(!ok)throw new AssertionError("Failed PC model check "+checks);
    }
    private static void bridge(int port)throws Exception{
        // The synthetic Node sidecar only announces its URL. Route it to the isolated
        // bridge listener instead of resolving or contacting that host.
        URL.setURLStreamHandlerFactory(protocol->"https".equals(protocol)?new URLStreamHandler(){
            protected URLConnection openConnection(URL u){throw new AssertionError("Unexpected proxy");}
            protected URLConnection openConnection(URL u,Proxy proxy)throws IOException{
                check(proxy==Proxy.NO_PROXY);
                return new URL("http","127.0.0.1",port,u.getPath()).openConnection(proxy);
            }
        }:null);
        String link=new BufferedReader(new InputStreamReader(System.in,StandardCharsets.UTF_8)).readLine();
        check(link.startsWith("https://")&&link.contains(".test.opentunnel.xyz#"));
        Library pc=new Library(link,false);
        check(pc.status()==Library.Status.ONLINE);
        check(pc.list().getJSONObject(0).getString("title").equals("sample"));
        Library.Catalog catalog=pc.providers();
        check(catalog.selectedId.equals("p0")&&catalog.selectedModel.equals("demo"));
        check(pc.explain(catalog.selectedId,catalog.selectedModel,2,"sample Ω").equals("one Ω"));
        System.out.println("Java bridge round trip passed.");
    }
    public static void main(String[] args)throws Exception{
        if(args.length>0){bridge(Integer.parseInt(args[0]));return;}
        URL.setURLStreamHandlerFactory(protocol->"http".equals(protocol)?new URLStreamHandler(){
            protected URLConnection openConnection(URL u){throw new AssertionError("Unexpected proxy");}
            protected URLConnection openConnection(URL u,Proxy p){
                check(p==Proxy.NO_PROXY);
                return connection=new Fake(u);
            }
        }:null);
        String link="http://100.64.0.8:47836#test-token";
        Library pc=new Library(link,false);
        check(pc.pairingId().equals(new Library(link,false).pairingId()));
        check(!pc.pairingId().equals(new Library(link+"2",false).pairingId()));
        check(!pc.pairingId().equals(new Library(link.replace(".8:",".9:"),false).pairingId()));
        response="{\"ok\":true}";
        check(pc.status()==Library.Status.ONLINE);
        check(connection.getURL().getPath().equals("/health")&&connection.getRequestMethod().equals("GET"));
        check(connection.getRequestProperty("Authorization").equals("Bearer test-token"));
        check(!connection.getInstanceFollowRedirects()&&!connection.getUseCaches());
        check(connection.getConnectTimeout()==4000&&connection.getReadTimeout()==4000);
        for(String invalid:new String[]{"{}","<html>Disconnected</html>","{\"ok\":false}","{\"ok\":\"true\"}"," ".repeat(1025)+response}){
            response=invalid;check(pc.status()==Library.Status.OFFLINE);
        }
        response="{\"ok\":true}";
        for(int status:new int[]{301,403,429,502,503}){
            code=status;check(pc.status()==Library.Status.OFFLINE);
        }
        code=423;check(pc.status()==Library.Status.PAUSED);
        code=401;check(pc.status()==Library.Status.REPAIR);
        code=200;timeout=true;check(pc.status()==Library.Status.OFFLINE);
        timeout=false;check(pc.status()==Library.Status.ONLINE);
        check(new Library(link,false).status()==Library.Status.ONLINE);
        legacy=true;check(pc.status()==Library.Status.OFFLINE);
        check(connection.getURL().getPath().equals("/v1/providers"));
        response="{\"providers\":[]}";check(pc.status()==Library.Status.ONLINE);
        code=403;check(pc.status()==Library.Status.OFFLINE);
        response="{\"error\":\"PC explanations are off.\"}";check(pc.status()==Library.Status.ONLINE);
        legacy=false;code=200;
        response="{\"providers\":[{\"id\":\"a\",\"name\":\"PC\",\"models\":[\"m1\",\"m1\",\"m2\"]}],"
            +"\"selected\":{\"id\":\"a\",\"model\":\"m2\"}}";
        Library.Catalog list=pc.providers();
        check(connection.getURL().toString().equals("http://100.64.0.8:47836/v1/providers"));
        check(connection.getRequestMethod().equals("GET")&&connection.body.size()==0);
        check(connection.getRequestProperty("Authorization").equals("Bearer test-token"));
        check(!connection.getInstanceFollowRedirects());
        check(list.providers.size()==1&&list.providers.get(0).models.size()==2);
        check(list.offers("a","PC","m1")&&!list.offers("a","Changed","m1")&&!list.offers("a","PC","gone"));
        check(list.selectedId.equals("a")&&list.selectedModel.equals("m2"));
        response=response.replace("\"model\":\"m2\"","\"model\":\"gone\"");
        check(pc.providers().selectedId.isEmpty());
        response="{\"answer\":\"One|||Two\"}";
        String prompt=Model.prompt(null,0,0,"Cadence",0,"Why?","Private surrounding words");
        check(pc.explain("a","m2",0,prompt).equals("One|||Two"));
        check(connection.getRequestMethod().equals("POST"));
        check(connection.getURL().getPath().equals("/v1/explain"));
        check(connection.getReadTimeout()==170000&&!connection.getInstanceFollowRedirects());
        check(connection.getRequestProperty("Authorization").equals("Bearer test-token"));
        String data=connection.body.toString("UTF-8");
        check(!data.contains("test-token")&&!data.contains("Private surrounding words"));
        JSONObject body=new JSONObject(data);
        check(body.length()==4&&body.getString("provider").equals("a")&&body.getString("model").equals("m2")
            &&body.getInt("task")==0&&body.getString("prompt").equals(prompt));
        for(int status:new int[]{301,401,403,404,413,500}){
            code=status;
            try{pc.providers();throw new AssertionError("Accepted status "+status);}
            catch(IOException expected){
                check(!expected.getMessage().contains("test-token"));
                if(status==403)check(expected.getMessage().contains("sharing"));
                if(status==404)check(expected.getMessage().contains("Update"));
            }
        }
        code=200;
        for(String invalid:new String[]{"{}", "null","{\"providers\":[]}"}){
            response=invalid;
            try{pc.providers();throw new AssertionError("Accepted unusable model list");}
            catch(IOException expected){check(!expected.getMessage().contains("test-token"));}
        }
        System.out.println(checks+" paired PC model checks passed.");
    }
}
