package app.folioquest.reader;

import android.graphics.*;

/** Reuse the 128-unit artwork in assets/folioquest.svg with the current palette. */
final class BookIcon {
    static Bitmap render(Palette p,int size){
        Bitmap icon=Bitmap.createBitmap(size,size,Bitmap.Config.ARGB_8888);
        Canvas canvas=new Canvas(icon);canvas.scale(size/128f,size/128f);
        Paint paint=new Paint(Paint.ANTI_ALIAS_FLAG);
        paint.setColor(p.accent);
        canvas.drawRoundRect(2,2,126,126,30,30,paint);
        Path path=new Path();
        path.moveTo(21,30);path.quadTo(43,28,60,40);path.lineTo(60,99);path.quadTo(44,88,21,89);path.close();
        boolean branded=p==Palette.DEFAULT;
        paint.setColor(branded?0xfffafdff:p.surface);canvas.drawPath(path,paint);
        path.reset();path.moveTo(68,40);path.quadTo(85,28,107,30);path.lineTo(107,89);path.quadTo(84,88,68,99);path.close();
        paint.setColor(branded?0xffb4dbff:p.tint);canvas.drawPath(path,paint);
        path.reset();path.moveTo(79,31);path.lineTo(99,31);path.lineTo(99,79);path.lineTo(89,71);path.lineTo(79,79);path.close();
        paint.setColor(p.accent);canvas.drawPath(path,paint);
        path.reset();path.moveTo(83,24);path.lineTo(95,24);path.lineTo(95,69);path.lineTo(89,64);path.lineTo(83,69);path.close();
        paint.setColor(branded?0xffffbc55:p.onAccent);canvas.drawPath(path,paint);
        return icon;
    }
}
