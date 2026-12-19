package app.folioquest.reader;

import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
import java.util.regex.*;
import org.json.*;

final class Library {
    private final String base, token;
    String destination() { return base.substring(0,base.length()-"/v1/papers".length()); }
    private static final String DNS_LABEL = "[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?";
    private static final Pattern OPEN_TUNNEL = Pattern.compile(
        "(https://" + DNS_LABEL + "\\." + DNS_LABEL + "\\.opentunnel\\.xyz)#([A-Za-z0-9_.~=+/-]{8,512})");

    Library(String pair, boolean debug) throws IOException {
        Matcher tunnel=OPEN_TUNNEL.matcher(pair);
        if(tunnel.matches()){
            base=tunnel.group(1)+"/v1/papers";
            token=tunnel.group(2);
            return;
        }
        Matcher m = Pattern.compile("http://(100\\.(?:6[4-9]|[7-9][0-9]|1[01][0-9]|12[0-7])\\.(?:0|[1-9][0-9]?|1[0-9]{2}|2[0-4][0-9]|25[0-5])\\.(?:0|[1-9][0-9]?|1[0-9]{2}|2[0-4][0-9]|25[0-5])|10\\.0\\.2\\.2):47836#([A-Za-z0-9_\\-\\.~=+/]{8,512})").matcher(pair);
        if (!m.matches() || (!debug && m.group(1).equals("10.0.2.2")))
            throw new IOException("Paste the pairing link from your PC.");
        base = "http://" + m.group(1) + ":47836/v1/papers";
        token = m.group(2);
    }

    private void request(String path, OutputStream out, int limit) throws IOException {
        HttpURLConnection c=(HttpURLConnection)new URL(base+path).openConnection(Proxy.NO_PROXY);
        try {
            c.setInstanceFollowRedirects(false);
            c.setConnectTimeout(7000);
            c.setReadTimeout(25000);
            c.setUseCaches(false);
            c.setRequestProperty("Authorization","Bearer "+token);
            int code=c.getResponseCode();
            if(code==401||code==403) throw new IOException("Pair again with a current link.");
            if(code!=200) throw new IOException("The library returned HTTP "+code+".");
            try(InputStream in=c.getInputStream()){ copy(in,out,limit); }
        } finally { c.disconnect(); }
    }
    static void copy(InputStream in, OutputStream out, int limit) throws IOException {
        byte[] data=new byte[32768];
        int n;
        while((n=in.read(data))!=-1){
            if((limit-=n)<0) throw new IOException("File too large for this reader.");
            out.write(data,0,n);
        }
    }
    JSONArray list() throws Exception {
        ByteArrayOutputStream bytes=new ByteArrayOutputStream();
        request("",bytes,8000000);
        return new JSONObject(bytes.toString(StandardCharsets.UTF_8.name())).getJSONArray("papers");
    }
    void pdf(String id, OutputStream out) throws IOException {
        if(!id.matches("[a-zA-Z0-9_-]{1,256}")) throw new IOException("Invalid paper ID.");
        request("/"+id,out,256*1024*1024);
    }
}
