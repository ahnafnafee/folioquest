package app.folioquest.reader;

import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
import java.security.*;
import java.util.*;
import java.util.regex.*;
import org.json.*;

final class Library {
    private final String base, token;
    String destination() { return base.substring(0,base.length()-"/v1/papers".length()); }
    private static final String DNS_LABEL = "[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?";
    private static final String TUNNEL_HOST = "https://" + DNS_LABEL + "\\." + DNS_LABEL + "\\.opentunnel\\.xyz";
    private static final Pattern OPEN_TUNNEL = Pattern.compile(
        "(" + TUNNEL_HOST + ")#([A-Za-z0-9_.~=+/-]{8,512})");

    Library(String pair, boolean debug) throws IOException {
        Matcher tunnel=OPEN_TUNNEL.matcher(pair);
        if(tunnel.matches()){
            base=tunnel.group(1)+"/v1/papers";
            token=tunnel.group(2);
            return;
        }
        if(pair.matches(TUNNEL_HOST+"/?#?"))
            throw new IOException("Missing pairing code. Scan the QR on your PC or copy the full link including # and the code.");
        Matcher m = Pattern.compile("http://(100\\.(?:6[4-9]|[7-9][0-9]|1[01][0-9]|12[0-7])\\.(?:0|[1-9][0-9]?|1[0-9]{2}|2[0-4][0-9]|25[0-5])\\.(?:0|[1-9][0-9]?|1[0-9]{2}|2[0-4][0-9]|25[0-5])|10\\.0\\.2\\.2):47836#([A-Za-z0-9_\\-\\.~=+/]{8,512})").matcher(pair);
        if (!m.matches() || (!debug && m.group(1).equals("10.0.2.2")))
            throw new IOException("Paste the pairing link from your PC.");
        base = "http://" + m.group(1) + ":47836/v1/papers";
        token = m.group(2);
    }

    // Scope the chosen PC model to this pairing, including token rotations at the same address.
    String pairingId(){
        try{
            byte[] hash=MessageDigest.getInstance("SHA-256").digest((base+"#"+token).getBytes(StandardCharsets.UTF_8));
            return Base64.getUrlEncoder().withoutPadding().encodeToString(hash);
        }catch(NoSuchAlgorithmException impossible){throw new AssertionError(impossible);}
    }

    private HttpURLConnection open(String path,int connect,int read)throws IOException{
        if(Thread.currentThread().isInterrupted())throw new InterruptedIOException();
        HttpURLConnection c=(HttpURLConnection)new URL(destination()+path).openConnection(Proxy.NO_PROXY);
        c.setInstanceFollowRedirects(false);
        c.setConnectTimeout(connect);
        c.setReadTimeout(read);
        c.setUseCaches(false);
        c.setRequestProperty("Authorization","Bearer "+token);
        return c;
    }
    enum Status {
        PAUSED("Paused"), CHECKING("Checking…"), ONLINE("Online"), OFFLINE("Offline"), REPAIR("Pair again");
        final String label;
        Status(String label){this.label=label;}
    }
    Status status(){
        try{
            for(String path:new String[]{"/health","/v1/providers"}){
                boolean legacy=path.equals("/v1/providers");
                HttpURLConnection c=open(path,4000,4000);
                try{
                    int code=c.getResponseCode();
                    if(code==423)return Status.PAUSED;
                    if(code==401)return Status.REPAIR;
                    // Old bridges have no heartbeat. Avoid enumerating the entire PDF folder.
                    if(!legacy&&code==404)continue;
                    if(code!=200&&!(legacy&&code==403))return Status.OFFLINE;
                    ByteArrayOutputStream bytes=new ByteArrayOutputStream();
                    try(InputStream in=code==200?c.getInputStream():c.getErrorStream()){
                        if(in==null)return Status.OFFLINE;
                        copy(in,bytes,legacy?4000000:1024);
                    }
                    JSONObject data=new JSONObject(bytes.toString(StandardCharsets.UTF_8.name()));
                    boolean valid=legacy
                        ? code==403?"PC explanations are off.".equals(data.opt("error")):data.optJSONArray("providers")!=null
                        : Boolean.TRUE.equals(data.opt("ok"));
                    return valid?Status.ONLINE:Status.OFFLINE;
                }finally{c.disconnect();}
            }
        }catch(IOException|JSONException ignored){}
        return Status.OFFLINE;
    }
    private void request(String path, OutputStream out, int limit, byte[] body) throws IOException {
        boolean ai=path.equals("/v1/providers")||path.equals("/v1/explain");
        HttpURLConnection c=open(path,7000,body!=null&&ai?170000:25000);
        try {
            if(body!=null){
                c.setRequestMethod("POST");
                c.setRequestProperty("Content-Type","application/json");
                c.setDoOutput(true);
                c.setFixedLengthStreamingMode(body.length);
                try(OutputStream sink=c.getOutputStream()){sink.write(body);}
            }
            int code=c.getResponseCode();
            if(code==423)throw new IOException("PC sharing paused. Reopen FolioQuest on your PC.");
            if(ai&&code==403)throw new IOException("Enable model sharing on your PC, then choose a shared model.");
            if(ai&&code==429)throw new IOException("Your PC is busy. Try again in a moment.");
            if(ai&&code==404)throw new IOException("Update FolioQuest on your PC to share models.");
            if(ai&&code==400)throw new IOException("Check the selected PC model and context size.");
            if(ai&&code==413)throw new IOException("Choose a smaller context and try again.");
            if(ai&&code>=500)throw new IOException("Check the provider and model on your PC.");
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
    JSONObject syncIndex() throws IOException,JSONException {
        ByteArrayOutputStream bytes=new ByteArrayOutputStream();
        request("/v1/sync",bytes,8000000,null);
        return new JSONObject(bytes.toString(StandardCharsets.UTF_8.name()));
    }
    JSONObject sync(String id,JSONObject state)throws IOException,JSONException{
        if(!id.matches("[0-9a-f]{64}"))throw new IOException("Invalid paper ID.");
        ByteArrayOutputStream bytes=new ByteArrayOutputStream();
        request("/v1/sync/"+id,bytes,8000000,state.toString().getBytes(StandardCharsets.UTF_8));
        return new JSONObject(bytes.toString(StandardCharsets.UTF_8.name()));
    }
    JSONArray list() throws Exception {
        ByteArrayOutputStream bytes=new ByteArrayOutputStream();
        request("/v1/papers",bytes,8000000,null);
        return new JSONObject(bytes.toString(StandardCharsets.UTF_8.name())).getJSONArray("papers");
    }
    void pdf(String id, OutputStream out) throws IOException {
        if(!id.matches("[a-zA-Z0-9_-]{1,256}")) throw new IOException("Invalid paper ID.");
        request("/v1/papers/"+id,out,256*1024*1024,null);
    }

    static final class Provider {
        final String id,name;
        final List<String> models;
        Provider(String id,String name,List<String> models){this.id=id;this.name=name;this.models=models;}
    }
    static final class Catalog {
        final List<Provider> providers=new ArrayList<>();
        String selectedId="",selectedModel="";
        boolean offers(String id,String name,String model){
            for(Provider p:providers)
                if(p.id.equals(id)&&p.name.equals(name)&&p.models.contains(model))return true;
            return false;
        }
        Catalog(JSONObject json)throws JSONException,IOException{
            JSONArray rows=json.getJSONArray("providers");
            JSONObject selected=json.optJSONObject("selected");
            Set<String> ids=new HashSet<>();
            for(int i=0;i<rows.length();i++){
                JSONObject row=rows.getJSONObject(i);
                String id=value(row.get("id")),name=value(row.get("name"));
                if(!ids.add(id))throw new IOException("Duplicate PC provider. Refresh the list.");
                JSONArray names=row.getJSONArray("models");
                Set<String> models=new LinkedHashSet<>();
                for(int n=0;n<names.length();n++)models.add(value(names.get(n)));
                if(models.isEmpty())continue;
                providers.add(new Provider(id,name,new ArrayList<>(models)));
                if(selected!=null&&id.equals(selected.optString("id"))&&models.contains(selected.optString("model"))){
                    selectedId=id;selectedModel=selected.optString("model");
                }
            }
            if(providers.isEmpty())throw new IOException("Choose a model in FolioQuest on your PC first.");
        }
        private static String value(Object raw)throws IOException{
            if(!(raw instanceof String)||((String)raw).trim().isEmpty()||((String)raw).length()>1024)
                throw new IOException("Invalid model list from PC.");
            return (String)raw;
        }
    }
    private JSONObject json(String path,byte[] body)throws IOException,JSONException{
        ByteArrayOutputStream bytes=new ByteArrayOutputStream();
        request(path,bytes,body==null?4000000:1048576,body);
        return new JSONObject(bytes.toString(StandardCharsets.UTF_8.name()));
    }
    Catalog providers()throws IOException{
        try{return new Catalog(json("/v1/providers",null));}
        catch(JSONException e){throw new IOException("Could not read the model list from your PC.");}
    }
    String explain(String provider,String model,int task,String prompt)throws IOException{
        try{
            byte[] payload=new JSONObject().put("provider",provider).put("model",model).put("task",task)
                .put("prompt",prompt).toString().getBytes(StandardCharsets.UTF_8);
            Object response=json("/v1/explain",payload).get("answer");
            if(!(response instanceof String)||((String)response).trim().isEmpty())
                throw new IOException("Your PC returned no explanation.");
            return ((String)response).trim();
        }catch(JSONException e){throw new IOException("Could not read the explanation from your PC.");}
    }
}
