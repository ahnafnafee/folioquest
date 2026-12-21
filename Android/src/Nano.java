package app.folioquest.reader;

import com.google.mlkit.genai.common.DownloadCallback;
import com.google.mlkit.genai.common.FeatureStatus;
import com.google.mlkit.genai.prompt.*;
import com.google.mlkit.genai.prompt.java.GenerativeModelFutures;
import java.io.IOException;
import java.util.concurrent.TimeUnit;

// AICore owns model storage and accelerator selection. Never retry against a remote provider.
final class Nano {
    static String prepare(boolean download){
        GenerativeModel model=null;
        try{
            model=Generation.INSTANCE.getClient();
            GenerativeModelFutures client=GenerativeModelFutures.from(model);
            int status=client.checkStatus().get(15,TimeUnit.SECONDS);
            if(status==FeatureStatus.DOWNLOADABLE){
                if(!download)return "download";
                client.download(new DownloadCallback(){}).get(20,TimeUnit.MINUTES);
                status=client.checkStatus().get(15,TimeUnit.SECONDS);
            }
            if(status==FeatureStatus.AVAILABLE)return "ready";
            if(status==FeatureStatus.DOWNLOADING)return "Still downloading. Select Gemini Nano again when ready.";
            return "Gemini Nano is unavailable. Check Android and AICore updates.";
        }catch(InterruptedException e){
            Thread.currentThread().interrupt();
            return "Setup stopped.";
        }catch(Exception | LinkageError e){
            return "Could not prepare Gemini Nano. Check AICore and try again.";
        }finally{if(model!=null)model.close();}
    }

    static String explain(String instructions,String prompt)throws IOException{
        GenerativeModel model=null;
        try{
            model=Generation.INSTANCE.getClient();
            GenerativeModelFutures client=GenerativeModelFutures.from(model);
            if(client.checkStatus().get(15,TimeUnit.SECONDS)!=FeatureStatus.AVAILABLE)
                throw new IOException("Gemini Nano is unavailable. Check Settings → Models.");
            GenerateContentRequest request=new GenerateContentRequest.Builder(new TextPart(instructions+"\n\n"+prompt)).build();
            int limit=client.getTokenLimit().get(10,TimeUnit.SECONDS);
            if(prompt.length()>limit*8L||client.countTokens(request).get(15,TimeUnit.SECONDS).getTotalTokens()>=limit)
                throw new IOException("Too much text for Gemini Nano. Choose a shorter context.");
            GenerateContentResponse reply=client.generateContent(request).get(90,TimeUnit.SECONDS);
            if(reply.getCandidates().isEmpty())throw new IOException("No on-device answer. Try a shorter question.");
            return reply.getCandidates().get(0).getText();
        }catch(IOException e){throw e;}
        catch(InterruptedException e){
            Thread.currentThread().interrupt();
            throw new IOException("Stopped.");
        }catch(Exception | LinkageError e){
            throw new IOException("Gemini Nano could not answer. Keep the app open and try a shorter passage.");
        }finally{if(model!=null)model.close();}
    }
}
