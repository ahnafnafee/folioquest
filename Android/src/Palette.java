package app.folioquest.reader;

// Keep this order and these colors aligned with PALETTES and TINT on Windows.
final class Palette {
    static final Palette[] ALL={
        new Palette("Paper",0xfff7faf4,0xffffffff,0xff172820,0xff485a50,0xff21523c,0xffe8f0e5,0xffd2ebd4),
        new Palette("Glacier",0xffebf3ff,0xfffaffff,0xff1b2f49,0xff455d79,0xff185692,0xffd5e6fa,0xffc8e3ff),
        new Palette("Apricot",0xffffefe1,0xfffffbf4,0xff39261d,0xff715746,0xff914025,0xfff7dfca,0xffffddc6),
        new Palette("Orbit",0xff191927,0xff25263c,0xfff7f4ff,0xffbdbdd7,0xffc4b6ff,0xff454566,0xff333456),
        new Palette("Forest",0xff111b16,0xff202c23,0xffe1eee3,0xffb6c9bb,0xffa9d9b6,0xff324c3c,0xff253e30),
        new Palette("Slack Light",0xfff9f5fa,0xffffffff,0xff221c24,0xff59475c,0xff611f69,0xffeee3f0,0xfff4e9f6),
        new Palette("Slack Dark",0xff1a101d,0xff29152d,0xfffff5ff,0xffe1c8e5,0xfff3aff9,0xff462747,0xff391d40),
        new Palette("GitHub Light",0xfff6f8fa,0xffffffff,0xff1f2328,0xff424a53,0xff0550ae,0xffeaeef2,0xffddf4ff),
        new Palette("GitHub Dark",0xff0d1117,0xff161b22,0xfff0f6fc,0xffb1bac4,0xff79c0ff,0xff262c36,0xff142b46),
        new Palette("High Contrast Light",0xffffffff,0xffffffff,0xff000000,0xff161616,0xff000000,0xffeeeeee,0xffffffff),
        new Palette("High Contrast Dark",0xff000000,0xff000000,0xffffffff,0xffeeeeee,0xffffff66,0xff202020,0xff000000),
        new Palette("Blue Light",0xfff3f8fc,0xffffffff,0xff051a2d,0xff30445a,0xff003f78,0xffe0edf7,0xffd3e7fa),
        new Palette("Blue Dark",0xff071625,0xff102236,0xfff2f8ff,0xffc5dcf3,0xff95d5ff,0xff20374f,0xff152e48),
    };
    static final Palette DEFAULT=ALL[11];
    final String name;
    final int paper,surface,ink,muted,accent,soft,tint,wordmark,onAccent;
    final boolean dark;
    private Palette(String name,int paper,int surface,int ink,int muted,int accent,int soft,int tint){
        this.name=name;this.paper=paper;this.surface=surface;this.ink=ink;
        this.muted=muted;this.accent=accent;this.soft=soft;this.tint=tint;
        dark=(paper&0xffffff)<0x800000;
        wordmark=dark?accent:0xff000000;
        onAccent=name.equals("Forest")?0xff163522:surface;
    }
    static Palette named(String name){
        for(Palette p:ALL)if(p.name.equals(name))return p;
        return DEFAULT;
    }
}
