package app.folioquest.reader;

import android.app.Activity;
import android.app.ActivityManager;
import android.content.ComponentName;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.os.Bundle;
import java.util.ArrayList;
import java.util.List;

/** Launch into a stable task so Recents never has to reopen a disabled alias. */
public final class Launcher extends Activity {
    @Override protected void onCreate(Bundle state){
        super.onCreate(state);
        startActivity(Intent.makeMainActivity(new ComponentName(this,Reader.class))
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK|Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED));
        finish();
    }

    private static ComponentName alias(Activity activity,Palette palette){
        return new ComponentName(activity,Launcher.class.getName()+palette.name.replace(" ",""));
    }

    static void update(Reader reader,Palette palette){
        PackageManager pm=reader.getPackageManager();
        ComponentName chosen=alias(reader,palette);
        try{
            int icon=pm.getActivityInfo(chosen,PackageManager.MATCH_DISABLED_COMPONENTS).getIconResource();
            reader.setTaskDescription(new ActivityManager.TaskDescription.Builder().setLabel("FolioQuest")
                .setIcon(icon).setPrimaryColor(palette.accent).setBackgroundColor(palette.paper).build());
            List<PackageManager.ComponentEnabledSetting> changes=new ArrayList<>();
            for(Palette p:Palette.ALL){
                ComponentName component=alias(reader,p);
                int current=pm.getComponentEnabledSetting(component);
                boolean enabled=current==PackageManager.COMPONENT_ENABLED_STATE_DEFAULT?
                    p==Palette.DEFAULT:current==PackageManager.COMPONENT_ENABLED_STATE_ENABLED;
                boolean wanted=component.equals(chosen);
                if(enabled!=wanted){
                    int next=wanted?PackageManager.COMPONENT_ENABLED_STATE_ENABLED:
                        PackageManager.COMPONENT_ENABLED_STATE_DISABLED;
                    changes.add(new PackageManager.ComponentEnabledSetting(component,next,PackageManager.DONT_KILL_APP));
                }
            }
            // One atomic transaction prevents a zero-icon or dual-icon state mid-switch.
            if(!changes.isEmpty())pm.setComponentEnabledSettings(changes);
        }catch(PackageManager.NameNotFoundException|SecurityException|IllegalArgumentException failure){
            reader.notice("Theme applied. Android could not change the launcher icon.");
        }
    }
}
