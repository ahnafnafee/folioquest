package app.folioquest.reader;

import android.view.View;
import android.widget.TextView;
import java.io.IOException;
import java.util.concurrent.*;
import java.util.function.Consumer;

/** Only probe while a PC status is visible. Never persist reachability. */
final class PcStatus {
    private final Reader reader;
    private final ExecutorService worker=Executors.newSingleThreadExecutor();
    private final Runnable poll=this::probe;
    private boolean resumed;
    private int epoch;
    private TextView label;
    private Consumer<Library.Status> update;
    private Future<?> active;

    PcStatus(Reader reader){this.reader=reader;}

    void watch(TextView view,Consumer<Library.Status> render){
        render.accept(Library.Status.CHECKING);
        view.addOnAttachStateChangeListener(new View.OnAttachStateChangeListener(){
            public void onViewAttachedToWindow(View v){
                stop();
                label=view;
                update=render;
                if(resumed)probe();
            }
            public void onViewDetachedFromWindow(View v){
                if(v!=label)return;
                stop();
                label=null;
                update=null;
            }
        });
    }
    void resume(){
        resumed=true;
        if(label!=null)probe();
    }
    void pause(){
        resumed=false;
        stop();
        if(update!=null)update.accept(Library.Status.CHECKING);
    }
    private void stop(){
        epoch++;
        if(active!=null)active.cancel(true);
        if(label!=null)label.removeCallbacks(poll);
    }
    void close(){
        pause();
        worker.shutdownNow();
    }
    private void probe(){
        if(!resumed||label==null)return;
        int current=++epoch;
        final Library server;
        try{server=reader.paired();}
        catch(IOException invalid){update.accept(Library.Status.REPAIR);return;}
        active=worker.submit(()->{
            Library.Status state=server.status();
            reader.runOnUiThread(()->{
                if(current!=epoch)return;
                update.accept(state);
                label.postDelayed(poll,state==Library.Status.REPAIR?30000:10000);
            });
        });
    }
}
