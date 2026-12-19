package app.folioquest.reader;

import java.io.File;
import java.util.ArrayList;
import java.util.List;

/** Newest first. Only SHA-256 names created by the importer can be removed. */
final class RecentPapers {
    static final int LIMIT=8;
    static final long MAX_BYTES=512L*1024*1024;
    final List<String> keys=new ArrayList<>();
    final File dir;

    RecentPapers(File dir,String last,String order){
        this.dir=dir;
        append(last); // The single saved document from earlier versions.
        for(String id:order.split(","))append(id);
    }
    static boolean valid(String id){return id.matches("[A-Za-z0-9_-]{43}");}
    private void append(String id){
        if(valid(id)&&!keys.contains(id)&&pdf(id).isFile())keys.add(id);
    }
    File pdf(String id){return new File(dir,id+".pdf");}
    String order(){return String.join(",",keys);}
    void promote(String id){
        if(!valid(id)||!pdf(id).isFile())throw new IllegalArgumentException();
        keys.remove(id);
        keys.add(0,id);
    }
    List<String> trim(){
        return trim(MAX_BYTES);
    }
    List<String> trim(long remaining){
        int n=0;
        while(n<keys.size()&&n<LIMIT){
            long bytes=pdf(keys.get(n)).length();
            if(bytes>remaining)break;
            remaining-=bytes;
            n++;
        }
        List<String> tail=keys.subList(n,keys.size());
        List<String> dropped=new ArrayList<>(tail);
        tail.clear();
        return dropped;
    }
    boolean removeCopy(String id){
        if(!valid(id))return false;
        File f=pdf(id);
        if(f.exists()&&(!f.isFile()||!f.delete()))return false;
        keys.remove(id);
        return true;
    }
}
