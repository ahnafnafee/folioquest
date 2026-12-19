import React from "react";
import {AbsoluteFill, Composition, Img, delayRender, continueRender, registerRoot, staticFile, useCurrentFrame} from "remotion";

const pine="#0a2924", mint="#aff1ce", paper="#f8f7eb", gold="#ffc979";
const frames = ["01-before","02-drag","03-drag","04-drag","05-drag","06-selected",
  "07-figure","08-fit","09-zoom131","10-zoom150","11-pan","12-fit"];
const ease=(n:number)=>1-(1-Math.min(1,Math.max(0,n)))**3;
function Fonts(){
  const [handle]=React.useState(()=>delayRender("Loading typefaces"));
  React.useEffect(()=>{
    Promise.all([document.fonts.load("760 48px Sans"), document.fonts.load("400 24px Mono")])
      .then(()=>continueRender(handle));
  },[handle]);
  return null;
}

const Sheet=({children,light=false}:{children:React.ReactNode, light?:boolean})=>
  <AbsoluteFill style={{background:light?paper:pine,color:light?pine:paper,fontFamily:"Sans",overflow:"hidden"}}>
    <style>{`@font-face{font-family:Sans;src:url('${staticFile('fonts/google-sans.ttf')}');font-weight:100 900}
      @font-face{font-family:Mono;src:url('${staticFile('fonts/google-sans-mono.ttf')}')}`}</style>
    <Fonts/>{children}
  </AbsoluteFill>;

function Leaves({t=0}:{t?:number}){
  return <svg viewBox="0 0 1920 1080" preserveAspectRatio="none" width="100%" height="100%" style={{position:"absolute",maskImage:"linear-gradient(to bottom,transparent 63%,black 88%)"}}>
    {Array.from({length:18},(_,i)=>{
      const d= i*17, wave=Math.sin(t/54+i*.11)*34;
      return <path key={i} d={`M -100 ${875+d} Q 345 ${1155+d+wave} 871 ${858+d} T 2050 ${664+d+wave}`}
        fill="none" stroke={i===4?gold:mint} strokeWidth={i===4?3:1.7} opacity={i===4 ? .46 : .14}/>;
    })}
  </svg>
}

function Window({idx,width,style={}}:{idx:number,width:number,style?:React.CSSProperties}){
  return <div style={{position:"absolute",width,height:width*597/900,overflow:"hidden",borderRadius:width*.023,
    boxShadow:"0 24px 54px #001b1699,0 0 0 2px #86ac98",background:paper,...style}}>
    <Img src={staticFile("frames/"+frames[idx]+".png")} style={{width:"100%",marginTop:"-3.45%"}}/>
  </div>
}

function Phone({shot,h,style={}}:{shot:string,h:number,style?:React.CSSProperties}){
  return <div style={{position:"absolute",height:h,width:h*1280/2856,borderRadius:h*.064,overflow:"hidden",background:pine,
    boxShadow:"0 0 0 7px #101b19,0 0 0 9px #86ac98,0 22px 52px #00181288",...style}}>
    <Img src={staticFile("frames/"+shot+".png")} style={{width:"100%"}}/>
  </div>
}

const Brand=({size}:{size:number})=><div style={{display:"flex",gap:size*.31,alignItems:"center",fontWeight:760,fontSize:size,letterSpacing:"-.043em"}}>
  <Img src={staticFile("mark.png")} style={{width:size*1.25,height:size*1.25}}/>FolioQuest
</div>;

function Hero(){
  return <Sheet><Leaves/>
    <Window width={1080} idx={5} style={{left:56,top:92}}/>
    <Phone h={760} shot="02-github-dark" style={{right:60,top:70}}/>
  </Sheet>
}

function Social(){
  return <Sheet light>
    <div style={{position:"absolute",left:66,top:112}}>
      <Brand size={43}/>
      <div style={{fontSize:75,fontWeight:770,lineHeight:1.04,letterSpacing:"-.055em",marginTop:48}}>One paper.<br/>One idea<br/>at a time.</div>
      <div style={{marginTop:38,fontSize:26}}>Windows & Android</div>
    </div>
    <Window width={702} idx={5} style={{left:514,top:85,boxShadow:"0 12px 36px #16312622,0 0 0 2px #7a9f90"}}/>
  </Sheet>
}

const scenes=[
  ["FOCUS", "One paper.", "One idea", "at a time.", "Move through the original text at your own pace."],
  ["EXPLAIN SELECTION", "Just these", "words.", "", "Highlight a phrase. Add a question if you like."],
  ["FIGURES", "Follow", "the figure.", "", "Zoom in, then return to the same passage."],
  ["ANDROID", "A paper", "in your", "pocket.", "Open a PDF on your phone and read offline."],
];

function Film(){
  const f=useCurrentFrame();
  const scene=Math.floor(f/120), local=f%120;
  const enter=scene===0 ? 1 : ease(local/15);
  const exit=scene===4?0:ease((local-111)/9);
  const pos={opacity:enter*(1-exit),transform:`translateY(${(1-enter)*42-exit*22}px)`};
  const reverse=scene===1||scene===3;
  const idx=scene===0?0:scene===1?(local<20?0:Math.min(5,1+Math.floor((local-20)/6))):
    local<27?6:local<41?7:local<55?8:local<70?9:local<95?10:11;
  const lines=scenes[scene];
  return <Sheet><Leaves t={f}/>
    {scene<4?<AbsoluteFill style={pos}>
      <div style={{position:"absolute",left:reverse?1180:100,top:207,width:670}}>
        <div style={{fontFamily:"Mono",fontSize:29,letterSpacing:3,color:gold,marginBottom:34}}>{lines[0]}</div>
        {lines.slice(1,4).map((line,i)=>
          <div key={i} style={{color:i===0?paper:mint,fontSize:123,fontWeight:760,lineHeight:1.01,letterSpacing:"-.057em",
            transform:`translateY(${(1-ease((local-i*3)/16))*26}px)`}}>{line}</div>)}
        <div style={{fontSize:42,lineHeight:1.25,marginTop:38,maxWidth:590,letterSpacing:"-.02em"}}>{lines[4]}</div>
      </div>
      {scene===3?<>
        <Phone h={820} shot="02-github-dark" style={{left:130,top:94}}/>
        <Phone h={840} shot="03-selection" style={{left:576,top:140,transform:`translateY(${(1-ease((local-6)/20))*50}px)`}}/>
      </>:<Window idx={idx} width={1000} style={{left:reverse?82:838,top:198}}/>}
    </AbsoluteFill>:<AbsoluteFill style={{...pos,alignItems:"center",justifyContent:"center",paddingBottom:90}}>
      <Brand size={148}/>
      <div style={{fontSize:52,letterSpacing:"-.025em",marginTop:52}}>Read offline on Windows and Android.</div>
      <div style={{fontFamily:"Mono",fontSize:37,marginTop:32,color:mint}}>github.com/ahnafnafee/folioquest</div>
    </AbsoluteFill>}
  </Sheet>
}
const Root=()=> <>
  <Composition id="Teaser" width={1920} height={1080} fps={30} durationInFrames={600} component={Film}/>
  <Composition id="Preview" width={1600} height={900} fps={30} durationInFrames={1} component={Hero}/>
  <Composition id="Social" width={1280} height={640} fps={30} durationInFrames={1} component={Social}/>
</>;
registerRoot(Root);
