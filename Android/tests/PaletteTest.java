package app.folioquest.reader;

public class PaletteTest {
    static double component(int channel){
        double value=(channel&255)/255.0;
        return value<=0.04045?value/12.92:Math.pow((value+.055)/1.055,2.4);
    }
    static double light(int rgb){
        return .2126*component(rgb>>16)+.7152*component(rgb>>8)+.0722*component(rgb);
    }
    static void contrast(Palette p,int a,int b){
        double x=light(a),y=light(b);
        double ratio=(Math.max(x,y)+.05)/(Math.min(x,y)+.05);
        if(ratio<4.5)throw new AssertionError(p.name+" "+Integer.toHexString(a)+" on "+Integer.toHexString(b)+" "+ratio);
    }
    public static void main(String[] args){
        if(!Palette.DEFAULT.name.equals("Blue Light")||Palette.named("missing")!=Palette.DEFAULT
            ||Palette.named("Paper")!=Palette.ALL[0])throw new AssertionError("Theme fallback");
        for(Palette p:Palette.ALL){
            if(Palette.named(p.name)!=p||p.wordmark!=(p.dark?p.accent:0xff000000))throw new AssertionError(p.name);
            contrast(p,p.wordmark,p.paper);
            contrast(p,p.onAccent,p.accent);
            for(int bg:new int[]{p.paper,p.soft,p.tint}){
                contrast(p,p.ink,bg);contrast(p,p.accent,bg);
            }
            contrast(p,p.muted,p.paper);contrast(p,p.muted,p.soft);
        }
        System.out.println(Palette.ALL.length+" palettes passed");
    }
}
