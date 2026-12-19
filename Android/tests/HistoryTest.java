package app.folioquest.reader;

import java.io.File;
import java.nio.file.Files;
import java.util.Arrays;

public final class HistoryTest {
    static void check(boolean condition){
        if(!condition)throw new AssertionError();
    }
    static String id(int i){return String.format("%043d",i);}
    public static void main(String[] args)throws Exception{
        File dir=Files.createTempDirectory("folio-history").toFile();
        try{
            for(int i=0;i<10;i++)check(new File(dir,id(i)+".pdf").createNewFile());
            RecentPapers h=new RecentPapers(dir,id(0),"");
            check(h.keys.equals(Arrays.asList(id(0))));
            for(int i=1;i<=8;i++)h.promote(id(i));
            check(h.trim().equals(Arrays.asList(id(0))));
            check(h.keys.size()==8);
            h.promote(id(2));
            check(h.keys.size()==8&&h.keys.get(0).equals(id(2)));
            RecentPapers restored=new RecentPapers(dir,id(2),h.order()+",../test,"+id(11));
            check(restored.keys.equals(h.keys));
            check(!restored.removeCopy("../test"));
            check(restored.removeCopy(id(2))&&!h.pdf(id(2)).exists());
            check(restored.keys.size()==7&&restored.keys.get(0).equals(id(8)));
            check(h.pdf(id(9)).exists());
            RecentPapers heavy=new RecentPapers(dir,"","");
            for(int i=0;i<3;i++){
                Files.write(heavy.pdf(id(i)).toPath(),new byte[256]);
                heavy.promote(id(i));
            }
            check(heavy.trim(512).equals(Arrays.asList(id(0))));
            check(heavy.keys.equals(Arrays.asList(id(2),id(1))));
            System.out.println("History tests passed");
        }finally{
            for(File f:dir.listFiles())f.delete();
            dir.delete();
        }
    }
}
