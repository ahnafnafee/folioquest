import {execFileSync} from 'node:child_process';
import {mkdirSync, copyFileSync, writeFileSync, statSync} from 'node:fs';

const dest = '../.github/assets/';
for (const dir of ['out', 'public/fonts', dest]) mkdirSync(dir, {recursive:true});
for (const font of ['google-sans.ttf','google-sans-mono.ttf']) {
  copyFileSync('../assets/'+font, 'public/fonts/'+font);
}
copyFileSync('../assets/folioquest.png', 'public/mark.png');
if (process.argv.includes('--prepare')) process.exit(0);

function render(action, id, out, ...options) {
  const browser = process.env.REMOTION_BROWSER_EXECUTABLE;
  if (browser) options.push('--browser-executable='+browser);
  execFileSync(process.execPath, ['node_modules/@remotion/cli/remotion-cli.js',
    action, 'src/index.tsx', id, out, '--overwrite', '--log=error', ...options], {stdio:'inherit'});
}
function encode(...args) {
  execFileSync('ffmpeg', ['-v','error','-y',...args], {stdio:'inherit'});
}

render('still','Preview','out/preview.png');
render('still','Social',dest+'social-preview.png');
encode('-i','out/preview.png','-c:v','libwebp','-quality','95',dest+'folioquest-preview.webp');
render('render','Teaser','out/silent.mp4','--concurrency=4','--codec=h264','--crf=17');

// A quiet eight-beat phrase for each four-second scene.
const rate = 44100;
const samples = new Float32Array(20*rate);
const chords = [[50,57,64,66,69],[47,54,62,66,69],[43,50,59,62,69],[45,52,59,62,64],[50,57,62,66,74]];
chords.forEach((chord, bar) => {
  for (const [beat, key] of [[0,0],[0,2],[1,1],[2,3],[3.5,4],[5,2],[6,3]]) {
    if (bar===4 && beat>3.5) break;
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
const film=dest+'folioquest-demo.mp4';
encode('-i','out/silent.mp4','-f','s16le','-ar',String(rate),'-ac','1','-i','out/music.pcm',
  '-c:v','copy','-c:a','aac','-b:a','160k','-movflags','+faststart','-shortest',film);
encode('-ss','6.5','-i',film,'-frames:v','1','-c:v','libwebp','-quality','92',dest+'trailer-poster.webp');
const gif=dest+'folioquest-demo.gif';
encode('-i',film,'-filter_complex',
  '[0:v]fps=10,scale=720:-2:flags=lanczos,split[v][p];[p]palettegen=max_colors=96:stats_mode=diff[pal];[v][pal]paletteuse=dither=none:diff_mode=rectangle',
  '-loop','0',gif);
if (statSync(gif).size>8000000) throw Error('GIF exceeds 8 MB');
