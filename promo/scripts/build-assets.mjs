import {createCanvas, GlobalFonts, loadImage} from '@napi-rs/canvas';
import {readFileSync, writeFileSync, mkdirSync, statSync} from 'node:fs';
import {execFileSync, spawn} from 'node:child_process';
import {once} from 'node:events';

const dest='../.github/assets/';
mkdirSync('out',{recursive:true});
if (!GlobalFonts.registerFromPath('../assets/google-sans.ttf','Folio')) throw Error('Missing Google Sans');
// Package the same vector mark for the README, installer and executable.
const svg=readFileSync('../assets/folioquest.svg','utf8');
async function raster(size){
  const image=await loadImage(Buffer.from(svg.replace('<svg ',`<svg width="${size}" height="${size}" `)));
  const canvas=createCanvas(size,size);
  canvas.getContext('2d').drawImage(image,0,0);
  return canvas.toBuffer('image/png');
}
const sizes=[16,24,32,48,64,128,256];
const directory=Buffer.alloc(6+16*sizes.length);
directory.writeUInt16LE(1,2);
directory.writeUInt16LE(sizes.length,4);
const frames=await Promise.all(sizes.map(raster));
let offset=directory.length;
frames.forEach((frame,i)=>{
  const entry=6+16*i;
  directory[entry]=directory[entry+1]=sizes[i]%256;
  directory.writeUInt16LE(1,entry+4);
  directory.writeUInt16LE(32,entry+6);
  directory.writeUInt32LE(frame.length,entry+8);
  directory.writeUInt32LE(offset,entry+12);
  offset+=frame.length;
});
writeFileSync('../assets/folioquest.ico',Buffer.concat([directory,...frames]));
writeFileSync('../assets/folioquest.png',await raster(1024));
const mark=await loadImage('../assets/folioquest.png');
const names=['01-before','02-drag','03-drag','04-drag','05-drag','06-selected','07-figure','08-fit','09-zoom131','10-zoom150','11-pan','12-fit','01-paper','02-github-dark','03-selection'];
// Render the light UI with Blue Light tokens. Leave the source captures intact.
const colors=new Map([[0xf7faf4,0xf3f8fc],[0x172820,0x051a2d],[0x485a50,0x30445a],
  [0x21523c,0x003f78],[0xe8f0e5,0xe0edf7],[0xd2ebd4,0xd3e7fa]]);
async function capture(name){
  const img=await loadImage('public/frames/'+name+'.png');
  if(name==='02-github-dark')return img;
  const canvas=createCanvas(img.width,img.height),ctx=canvas.getContext('2d');
  ctx.drawImage(img,0,0);
  const pixels=ctx.getImageData(0,0,img.width,img.height),d=pixels.data;
  for(let i=0;i<d.length;i+=4){
    const rgb=colors.get(d[i]<<16|d[i+1]<<8|d[i+2]);
    if(rgb===undefined){
      // Carry antialiasing and selection handles into the blue palette.
      // Keep the plotted series in the figure viewer as captured.
      if((name==='01-before'||name==='01-paper'||name==='03-selection')&&d[i+1]>Math.max(d[i],d[i+2])){
        const chroma=d[i+1]-d[i];
        d[i+2]=d[i+1]+chroma*.6;
        d[i+1]-=chroma*.25;
      }
      continue;
    }
    d[i]=rgb>>16;d[i+1]=(rgb>>8)&255;d[i+2]=rgb&255;
  }
  ctx.putImageData(pixels,0,0);
  return canvas;
}
const captures=await Promise.all(names.map(capture));
const ink='#092954',blue='#0757bd',sky='#bfdeff',paper='#f3f8ff',gold='#ffbc46';
const cuts=[
  [paper,ink,blue,'Read papers.','One idea at a time.','Windows and Android'],
  [sky,ink,blue,'Stuck on','a phrase?','Select the words to ask about.'],
  [ink,paper,gold,'Look closer.','Keep your place.','Zoom in on a figure,|then return to the text.'],
  ['#dfedff',ink,blue,'Start on PC.','Read on the go.','Pair with Android to sync|your place and notes.']
];
const ease=t=>1-(1-Math.max(0,Math.min(1,t)))**4;
function box(c,x,y,w,h,r,color){
  c.beginPath();c.roundRect(x,y,w,h,r);c.fillStyle=color;c.fill();
}
function label(c,s,x,y,size,weight,color,limit){
  c.font=weight+' '+size+'px Folio';
  c.letterSpacing=(-size*(weight>=650?.035:.012)).toFixed(2)+'px';
  c.fillStyle=color;c.fillText(s,x,y,limit);
}
function ribbon(c,x,y,k,angle){
  c.save();c.translate(x,y);c.rotate(angle);c.scale(k,k);
  c.beginPath();c.moveTo(0,0);c.lineTo(58,0);c.lineTo(58,104);c.lineTo(29,81);c.lineTo(0,104);c.closePath();
  c.fillStyle=gold;c.fill();c.restore();
}
// Open pages echo the two halves of the app mark.
function book(c,x,y,k,t,dark){
  c.save();c.translate(x,y);c.scale(k,k);
  for(const side of [-1,1]){
    c.save();c.scale(side,1);
    for(let n=0;n<4;n++){
      c.save();c.rotate(.16-.103*n-.04*ease(t/.9));c.translate(0,-270);
      c.beginPath();c.moveTo(0,20);c.quadraticCurveTo(165,-58,367,-38);
      c.lineTo(367,425);c.quadraticCurveTo(175,405,0,520);c.closePath();
      c.fillStyle=(dark?['#123e7b','#1759a8','#2772d2','#4e94ed']:['#0757bd','#478eea','#89bfff','#c4e2ff'])[n];
      c.fill();c.restore();
    }
    c.restore();
  }
  c.restore();
}
function device(c,id,x,y,h,angle=0){
  const img=captures[id],w=h*img.width/img.height,b=h*.013;
  c.save();c.translate(x,y);c.rotate(angle);
  c.save();c.shadowColor='#001b4248';c.shadowBlur=32;c.shadowOffsetY=22;
  box(c,-w/2-b,-h/2-b,w+b*2,h+b*2,h*.072,'#091629');c.restore();
  box(c,-w/2-b*.86,-h/2-b*.86,w+b*1.72,h+b*1.72,h*.07,'#31425b');
  box(c,-w/2-b*.68,-h/2-b*.68,w+b*1.36,h+b*1.36,h*.068,'#071325');
  box(c,-w/2,-h/2,w,h,h*.062,paper);c.clip();c.drawImage(img,-w/2,-h/2,w,h);
  box(c,-h*.011,-h*.487,h*.022,h*.022,h*.011,'#0a1019');
  c.restore();
}
function desktop(c,id,x,y,w){
  const img=captures[id],h=w*.682;
  c.save();c.translate(x,y);
  c.save();c.shadowColor='#05204f40';c.shadowBlur=36;c.shadowOffsetY=24;
  box(c,-w/2-8,-h/2-8,w+16,h+16,32,'#091f40');c.restore();
  box(c,-w/2,-h/2,w,h,25,paper);c.clip();
  c.drawImage(img,-w/2,-h/2-w*.035,w,w*img.height/img.width);
  c.restore();
}
function scene(c,i,t,portrait=false,social=false){
  const [bg,fg,accent,a,b,sub]=cuts[i],W=portrait?1080:1600,H=portrait?1920:social?800:900;
  const start=ease(t/.78),drift=Math.sin(Math.min(t,1.16)*1.35),x=portrait?74:84;
  c.save();c.fillStyle=bg;c.fillRect(0,0,W,H);
  const cy=portrait?1250:H/2;
  c.save();c.translate(portrait?(i===2?606:i===3?580:540):1190,cy+(1-start)*60);
  if(portrait&&i!==1)c.scale(1.15,1.15);
  if(social)c.scale(.91,.91);
  if(i===0||i===3)book(c,0,65,.98,t,false);
  if(i===0){
    device(c,13,144+24*(1-start),10+drift*6,694,.136+.1*(1-start));
    device(c,12,-134-24*(1-start),-10-drift*6,756,-.104-.05*(1-start));
    ribbon(c,224+24*(1-start),-329+drift*6,1,.136+.1*(1-start));
  }else if(i===1){
    const h=portrait?1040:1260+160*ease(t/2);
    device(c,t<1?12:14,portrait?0:-28,0,h,0);
    if(t>.45&&t<1.1){
      const pulse=(t-.45)/.65;
      c.globalAlpha=1-pulse;
      box(c,-71-30*pulse,-77-30*pulse,60+60*pulse,60+60*pulse,60,blue);
    }
  }else if(i===2){
    const step=t<.85?6:t<1.1?7:t<1.32?8:t<2.1?9:t<3.32?10:11;
    desktop(c,step,-55,0,portrait?776:845);
  }else{
    desktop(c,0,-110,-40,690);
    device(c,12,165+20*(1-start),50-8*drift,660,.07*start);
  }
  c.restore();
  const y=portrait?115:cy-220;
  c.drawImage(mark,x,y,78,78);
  label(c,'FolioQuest',x+100,y+60,58,700,fg,450);
  const size=portrait?108:i===0?83:82;
  const max=portrait?950:i===0?742:665;
  c.translate(0,22*(1-start));
  label(c,a,x,y+(portrait?231:225),size,700,fg,max);
  label(c,b,x,y+(portrait?344:315),size,700,accent,max);
  const lines=sub.split('|');
  lines.forEach((s,n)=>label(c,s,x,y+(portrait?448:420)+n*(portrait?60:49),portrait?46:39,500,fg,max));
  c.restore();
}
function still(file,i,w,h,t=1.7){
  const canvas=createCanvas(w,h),c=canvas.getContext('2d');
  c.scale(w/1600,w/1600);scene(c,i,t,false,h===w/2);
  writeFileSync(file,canvas.toBuffer(file.endsWith('.webp')?'image/webp':'image/png',94));
}
still(dest+'social-preview.png',0,1280,640);
still(dest+'trailer-poster.webp',0,1920,1080);
for(let i=0;i<4;i++)still('out/scene'+i+'.png',i,800,450);
if(process.argv.includes('--sample'))process.exit(0);
function encode(...args){
  execFileSync('ffmpeg',['-v','error','-y',...args],{stdio:'inherit'});
}
async function film(w,h,output){
  const portrait=h>w;
  const canvas=createCanvas(w,h),c=canvas.getContext('2d');
  c.scale(w/(portrait?1080:1600),w/(portrait?1080:1600));
  const proc=spawn('ffmpeg',['-v','error','-y','-f','rawvideo','-pix_fmt','rgba','-s',w+'x'+h,
    '-r','30','-i','-','-c:v','libx264','-crf','16','-preset','veryfast','-threads','4','-pix_fmt','yuv420p',output],
    {stdio:['pipe','inherit','inherit']});
  const done=once(proc,'close');
  for(let i=0;i<4;i++){
    let data;
    for(let f=0;f<120;f++){
      if(f<=60||i===2){
        scene(c,i,f/30,portrait);
        data=canvas.data();
      }
      if(!proc.stdin.write(data))await once(proc.stdin,'drain');
    }
    console.log(output,'scene',i+1);
  }
  proc.stdin.end();
  if((await done)[0])throw Error(output);
}
await film(1920,1080,'out/landscape.mp4');
await film(1080,1920,'out/vertical.mp4');

// A quiet eight-beat phrase for each four-second scene.
const rate = 44100;
const samples = new Float32Array(16*rate);
const chords = [[50,57,64,66,69],[47,54,62,66,69],[43,50,59,62,69],[50,57,62,66,74]];
chords.forEach((chord, bar) => {
  for (const [beat, key] of [[0,0],[0,2],[1,1],[2,3],[3.5,4],[5,2],[6,3]]) {
    if (bar===3 && beat>3.5) break;
    const start = Math.round(rate*(bar*4+beat/2));
    const omega = Math.PI*2*440*2**((chord[key]-69)/12);
    for(let i=start;i<Math.min(samples.length,start+rate*4);i++){
      const t=(i-start)/rate;
      const envelope=(1-Math.exp(-95*t))*Math.exp(-(key===0?1.35:2.3)*t);
      samples[i]+=envelope*(Math.sin(omega*t)+.17*Math.sin(2.002*omega*t)+.06*Math.sin(3*omega*t));
    }
  }
});
const pcm=Buffer.alloc(samples.length*2);
samples.forEach((v,i)=>pcm.writeInt16LE(Math.round(24000*Math.tanh(v*.46)*Math.min(1,(samples.length-i)/rate)),i*2));
writeFileSync('out/music.pcm',pcm);
for(const [cut,file] of [['landscape','demo'],['vertical','story']]){
  encode('-i','out/'+cut+'.mp4','-f','s16le','-ar',String(rate),'-ac','1','-i','out/music.pcm',
    '-c:v','copy','-c:a','aac','-b:a','160k','-movflags','+faststart','-shortest',dest+'folioquest-'+file+'.mp4');
}
encode('-i','out/landscape.mp4','-vf','fps=12,scale=960:-2:flags=lanczos','-c:v','libwebp_anim',
  '-quality','80','-compression_level','3','-loop','0',dest+'folioquest-preview.webp');
if(statSync(dest+'folioquest-preview.webp').size>5000000)throw Error('Preview exceeds 5 MB');
