'use strict';
/* Gemeinsame Bausteine der Klickdummys: eine Fantasie-Bibliothek, ein kleiner Synth als Stimme
   und Nachbauten der klang-Aufrufe (nearest, similar, describe, path). Kein Ton vor dem ersten Tipp. */
const K = (() => {
  const RAW = [
    ['Regen auf Beton','Yuki Marlow',84,.32,.28,'regen stadt nacht'],
    ['Neonfluss','Kōji Aster',118,.66,.55,'neon stadt nacht tanz'],
    ['Glockenmeer','Halden',62,.18,.46,'meer glocke ruhe nebel'],
    ['Schwarzer Sommer','Mira Tessen',128,.84,.35,'sommer rausch tanz zorn'],
    ['Tempelstaub','Ōkami Duo',72,.25,.40,'tempel stein ruhe wüste'],
    ['Letzter Zug','Linea Nord',96,.45,.30,'bahn nacht sehnsucht stadt'],
    ['Morgenrot','Sanae',100,.52,.82,'morgen sommer liebe wald'],
    ['Eisfeld','Polar Kind',90,.40,.20,'winter schnee nebel stein'],
    ['Maschinenherz','Kabel & Kern',132,.90,.45,'maschine rausch tanz neon'],
    ['Kirschblatt','Aya Rin',76,.30,.74,'liebe morgen kind wasser'],
    ['Wüstenfunk','Sahar Quartett',108,.62,.66,'wüste feuer tanz sommer'],
    ['Nebelhorn','Tiefsee 9',58,.15,.25,'meer nebel nacht glocke'],
    ['Funken','Brandt',140,.88,.60,'feuer zorn tanz rausch'],
    ['Kinderzimmer','Ulla Weiß',104,.35,.88,'kind liebe morgen'],
    ['Betonwald','Echo Gruppe',112,.58,.38,'stadt wald maschine nebel'],
    ['Tee im Schnee','Hanami',68,.22,.62,'schnee ruhe tempel liebe winter'],
    ['Brandung','Salz',120,.70,.70,'meer sommer wasser tanz'],
    ['Stahlgesang','Kabel & Kern',126,.80,.28,'maschine zorn stein nacht'],
    ['Laternen','Yuki Marlow',92,.42,.58,'nacht liebe stadt tempel'],
    ['Sternwarte','Halden',80,.28,.52,'nacht ruhe glocke'],
    ['Grünes Licht','Mira Tessen',116,.64,.78,'neon liebe tanz morgen'],
    ['Aschewolke','Ōkami Duo',98,.55,.22,'feuer wüste zorn nebel'],
    ['Bambusflöte','Sanae',70,.20,.70,'wald wasser ruhe tempel'],
    ['Letzte Runde','Linea Nord',124,.76,.48,'stadt rausch tanz sehnsucht']];
  const WAVES = ['triangle','sine','sawtooth','square'];
  const T = RAW.map((r,i) => ({id:'t'+String(i+1).padStart(2,'0'),i,t:r[0],a:r[1],bpm:r[2],e:r[3],v:r[4],tags:r[5].split(' '),
    root:40+(i*5)%12,y:2012+(i*7)%13,len:170+(i*53)%110,w:WAVES[i%3 === 2 ? 0 : i%3],hue:Math.round(250-r[4]*210)}));
  const byId = id => T.find(t => t.id === id);
  const d2 = (a,b) => ((a.v-b.v)**2 + (a.e-b.e)**2 + ((a.bpm-b.bpm)/80)**2);

  /* ---- klang-Aufrufe als Nachbau ---- */
  function nearest(v,e,skip=[]){ return T.filter(t=>!skip.includes(t.id)).sort((a,b)=>((a.v-v)**2+(a.e-e)**2)-((b.v-v)**2+(b.e-e)**2))[0]; }
  function similar(id,n=4,skip=[]){ const s=byId(id); return T.filter(t=>t.id!==id&&!skip.includes(t.id)).sort((a,b)=>d2(a,s)-d2(b,s)).slice(0,n); }
  function describe(text,n=5){
    const w = text.toLowerCase().split(/[^a-zäöüß]+/).filter(Boolean);
    return T.map(t=>({t,s:w.reduce((s,x)=>s+(t.tags.some(g=>g.startsWith(x.slice(0,5)))?1:0)+(t.t.toLowerCase().includes(x)&&x.length>3?1:0),0)+ (1-t.i/100)*.01}))
      .sort((a,b)=>b.s-a.s).slice(0,n).map(x=>x.t);
  }
  function path(a,b,steps=4){
    const A=byId(a),B=byId(b),out=[A],used=[a,b];
    for(let k=1;k<=steps;k++){ const f=k/(steps+1); const p=nearest(A.v+(B.v-A.v)*f,A.e+(B.e-A.e)*f,used); used.push(p.id); out.push(p); }
    out.push(B); return out;
  }
  const byTempo = (bpm,skip=[]) => T.filter(t=>!skip.includes(t.id)).sort((a,b)=>Math.abs(a.bpm-bpm)-Math.abs(b.bpm-bpm))[0];

  /* ---- Audio ---- */
  let ac,master,an,comp,noiseBuf,muted=false; const voices=new Set();
  function ensure(){
    if(!ac){
      ac=new (window.AudioContext||window.webkitAudioContext)();
      master=ac.createGain(); comp=ac.createDynamicsCompressor(); an=ac.createAnalyser(); an.fftSize=512; an.smoothingTimeConstant=.7;
      master.connect(comp); comp.connect(an); an.connect(ac.destination);
      noiseBuf=ac.createBuffer(1,ac.sampleRate*2,ac.sampleRate); const d=noiseBuf.getChannelData(0); for(let i=0;i<d.length;i++){d[i]=Math.random()*2-1;}
      setInterval(tick,25);
    }
    if(ac.state==='suspended'){ ac.resume(); }
    const h=document.getElementById('hint'); if(h){h.hidden=true;}
    return ac;
  }
  function rng(seed){ let s=seed>>>0; return ()=>(s=(s*1664525+1013904223)>>>0)/4294967296; }
  const SC={maj:[0,2,4,7,9,12,14,16],min:[0,3,5,7,10,12,15,17],dor:[0,2,3,5,7,9,10,12]};
  function note(t,fr,d,type,vol,dest,att=.01){
    const o=ac.createOscillator(),g=ac.createGain(); o.type=type; o.frequency.value=fr;
    g.gain.setValueAtTime(0,t); g.gain.linearRampToValueAtTime(vol,t+att); g.gain.exponentialRampToValueAtTime(.0001,t+Math.max(d,att+.02));
    o.connect(g); g.connect(dest); o.start(t); o.stop(t+d+.05);
  }
  function kick(t,dest){ const o=ac.createOscillator(),g=ac.createGain(); o.frequency.setValueAtTime(150,t); o.frequency.exponentialRampToValueAtTime(42,t+.12);
    g.gain.setValueAtTime(.7,t); g.gain.exponentialRampToValueAtTime(.001,t+.3); o.connect(g); g.connect(dest); o.start(t); o.stop(t+.32); }
  function hat(t,dest,vol=.12,len=.05,f=7000){ const s=ac.createBufferSource(); s.buffer=noiseBuf; const h=ac.createBiquadFilter(); h.type='highpass'; h.frequency.value=f;
    const g=ac.createGain(); g.gain.setValueAtTime(vol,t); g.gain.exponentialRampToValueAtTime(.001,t+len); s.connect(h); h.connect(g); g.connect(dest); s.start(t,Math.random(),len+.02); }
  function mkPattern(tr){
    const r=rng(tr.i*977+13), sc=tr.v>.62?SC.maj:tr.v<.4?SC.min:SC.dor, dens=.25+tr.e*.5;
    return {sc, bass:Array.from({length:16},(_,s)=>s%4===0||r()<dens*.4?[0,0,3,4,2][Math.floor(r()*5)]:-1),
      lead:Array.from({length:32},()=>r()<.55-tr.e*.15?-1:Math.floor(r()*8)), r};
  }
  function step(v,t,n){
    const tr=v.tr,P=v.pat,s=n%16,bar=Math.floor(n/16),spb=60/(tr.bpm*v.rate)/4,R=v.roles,fr=m=>440*2**((m+v.semi-69)/12);
    const dest=v.bus;
    if(R.has('drums')){
      if(tr.e>.6?s%4===0:(s===0||s===10||(tr.e>.35&&s===7))){ kick(t,dest); }
      if(tr.e>.35&&(s===4||s===12)){ hat(t,dest,.16,.12,1800); }
      if(tr.e>.4&&s%4===2){ hat(t,dest); }
      if(tr.e>.78&&s%2===1){ hat(t,dest,.06,.03); }
    }
    if(R.has('bass')&&P.bass[s]>=0){ note(t,fr(tr.root+P.sc[P.bass[s]]),spb*3.4,'triangle',.34,dest,.01); }
    if(R.has('pad')&&s===0&&bar%2===0){ [0,2,4].forEach(k=>note(t,fr(tr.root+24+P.sc[k]),spb*30,'sine',.05,dest,spb*6)); }
    if(R.has('lead')){ const d=P.lead[(bar%2)*16+s]; if(d>=0){ note(t,fr(tr.root+24+P.sc[d]),spb*2.4,tr.w,.1,dest,.01); } }
    if(R.has('arp')&&s%2===0){ note(t,fr(tr.root+36+P.sc[[0,2,4,2][(s/2)%4]]),spb*1.6,'triangle',.07,dest,.005); }
    if(v.onBeat&&s%4===0){ const w=Math.max(0,(t-ac.currentTime)*1000); setTimeout(()=>v.onBeat&&v.onBeat(n/4),w); }
  }
  function tick(){
    const lim=ac.currentTime+.14;
    voices.forEach(v=>{
      if(v.t<ac.currentTime){ v.t=ac.currentTime+.02; }
      while(v.t<lim){
        step(v,v.t,v.n); v.t+=60/(v.tr.bpm*v.rate)/4; v.n++;
        if(v.lb>0&&v.n>=v.lb){ v.n=v.la; }
      }
    });
  }
  /* Eine Stimme: Lied als Synth. o: gain, pos [x,y,z] (klang: +y vorn, +x rechts), pan, lp, hp, rate, roles, bpm, root */
  function voice(tr,o={}){
    ensure();
    const trk=Object.assign({},tr,o.bpm?{bpm:o.bpm}:{},o.root?{root:o.root}:{});
    const bus=ac.createGain(), hp=ac.createBiquadFilter(), lp=ac.createBiquadFilter(), out=ac.createGain();
    hp.type='highpass'; hp.frequency.value=o.hp||10; lp.type='lowpass'; lp.frequency.value=o.lp||18000;
    out.gain.value=0; const eq=[['lowshelf',160],['peaking',900],['highshelf',3200]].map(([ty,f])=>{const b=ac.createBiquadFilter(); b.type=ty; b.frequency.value=f; b.Q.value=.7; return b;});
    bus.connect(eq[0]); eq[0].connect(eq[1]); eq[1].connect(eq[2]); eq[2].connect(hp); hp.connect(lp); lp.connect(out);
    let pn; if(o.pos){ pn=ac.createPanner(); pn.panningModel='HRTF'; pn.distanceModel='inverse'; pn.refDistance=1; pn.rolloffFactor=1; out.connect(pn); }
    else { pn=ac.createStereoPanner(); pn.pan.value=o.pan||0; out.connect(pn); }
    pn.connect(master);
    const v={tr:trk,pat:mkPattern(tr),bus,rate:o.rate||1,semi:0,roles:new Set(o.roles||['drums','bass','pad','lead']),t:0,n:0,la:0,lb:0,onBeat:o.onBeat,gain:0};
    const tc=x=>x===undefined?.15:x;
    v.setGain=(g,c)=>{ v.gain=g; out.gain.setTargetAtTime(g,ac.currentTime,tc(c)/3); };
    v.setLP=(f,c)=>lp.frequency.setTargetAtTime(f,ac.currentTime,tc(c)/3);
    v.setHP=(f,c)=>hp.frequency.setTargetAtTime(f,ac.currentTime,tc(c)/3);
    v.setPos=(x,y,z=0)=>{ if(pn.positionX){ pn.positionX.setTargetAtTime(x,ac.currentTime,.1); pn.positionY.setTargetAtTime(z,ac.currentTime,.1); pn.positionZ.setTargetAtTime(-y,ac.currentTime,.1); } };
    v.setPan=p=>{ if(pn.pan){ pn.pan.setTargetAtTime(p,ac.currentTime,.1); } };
    v.setEQ=(l,m,h)=>[l,m,h].forEach((g,i)=>eq[i].gain.setTargetAtTime(g,ac.currentTime,.06));
    v.setRate=r=>{ v.rate=r; };
    v.setSemi=s=>{ v.semi=s; };
    v.loop=(a,b)=>{ v.la=a; v.lb=b; };
    v.stop=(c=.3)=>{ out.gain.setTargetAtTime(0,ac.currentTime,c/3); setTimeout(()=>{voices.delete(v); try{out.disconnect();pn.disconnect();}catch(e){}},c*1000+400); };
    if(o.pos){ v.setPos(...o.pos); pn.positionX&&(pn.positionX.value=o.pos[0],pn.positionY.value=o.pos[2]||0,pn.positionZ.value=-o.pos[1]); }
    voices.add(v); v.setGain(o.gain===undefined?.7:o.gain,.05);
    return v;
  }
  function noise(vol=0){ ensure(); const s=ac.createBufferSource(); s.buffer=noiseBuf; s.loop=true; const f=ac.createBiquadFilter(); f.type='bandpass'; f.frequency.value=2500; f.Q.value=.4;
    const g=ac.createGain(); g.gain.value=vol; s.connect(f); f.connect(g); g.connect(master); s.start(); return {g,f,set:(x)=>g.gain.setTargetAtTime(x,ac.currentTime,.05),stop:()=>{try{s.stop();}catch(e){}}}; }
  function blip(fr=660,d=.15,type='sine',vol=.15){ if(!ac||muted){return;} note(ac.currentTime+.005,fr,d,type,vol,master,.005); }
  function click(vol=.2){ if(!ac||muted){return;} hat(ac.currentTime+.003,master,vol,.012,2500); }
  function level(){ if(!an){return 0;} const d=new Uint8Array(an.fftSize); an.getByteTimeDomainData(d); let s=0; for(const x of d){ s+=((x-128)/128)**2; } return Math.min(1,Math.sqrt(s/d.length)*3.2); }
  function spec(n=32){ const out=new Array(n).fill(0); if(!an){return out;} const d=new Uint8Array(an.frequencyBinCount); an.getByteFrequencyData(d);
    for(let k=0;k<n;k++){ const a=Math.floor(2*(d.length/2)**(k/n)), b=Math.max(a+1,Math.floor(2*(d.length/2)**((k+1)/n))); let s=0; for(let j=a;j<b;j++){s+=d[j];} out[k]=s/(b-a)/255; } return out; }
  function stopAll(){ voices.forEach(v=>v.stop(.2)); }

  /* ---- Oberfläche ---- */
  const col = n => getComputedStyle(document.documentElement).getPropertyValue('--'+n).trim();
  function api(name,arg){ const el=document.getElementById('api'); if(!el){return;} const s=typeof arg==='string'?arg:JSON.stringify(arg); el.textContent='app.'+name+'('+(s||'')+')'; }
  function loop(fn){ let t0=performance.now(); const f=t=>{ fn((t-t0)/1000,t/1000); t0=t; requestAnimationFrame(f); }; requestAnimationFrame(f); }
  function cv(c,onSize){ const o={c,x:c.getContext('2d'),w:0,h:0,dpr:1};
    const fit=()=>{ const r=c.getBoundingClientRect(); o.dpr=Math.min(2,window.devicePixelRatio||1); o.w=r.width; o.h=r.height; c.width=Math.max(1,r.width*o.dpr); c.height=Math.max(1,r.height*o.dpr); o.x.setTransform(o.dpr,0,0,o.dpr,0,0); onSize&&onSize(o); };
    new ResizeObserver(fit).observe(c); fit();
    o.pt=e=>{ const r=c.getBoundingClientRect(); return {x:e.clientX-r.left,y:e.clientY-r.top}; };
    return o; }
  const hsl=(h,s,l,a=1)=>`hsla(${h},${s}%,${l}%,${a})`;
  const trackCol=(t,l=60,a=1)=>hsl(t.hue,75,l,a);
  const lerp=(a,b,f)=>a+(b-a)*f, clamp=(x,a=0,b=1)=>Math.max(a,Math.min(b,x));
  const rnd=(seed)=>rng(seed);
  const mmss=s=>Math.floor(s/60)+':'+String(Math.floor(s%60)).padStart(2,'0');
  function wire(){
    const b=document.getElementById('snd');
    const sync=()=>{ if(b){ b.setAttribute('aria-pressed',String(!muted)); b.textContent=muted?'Ton aus':'Ton an'; } };
    if(b){ b.addEventListener('click',()=>{ ensure(); muted=!muted; master.gain.setTargetAtTime(muted?0:1,ac.currentTime,.05); sync(); }); }
    document.addEventListener('pointerdown',()=>{ ensure(); if(master&&!muted){ master.gain.value=1; } sync(); },{once:true,capture:true});
    sync();
  }
  document.addEventListener('DOMContentLoaded',wire);
  return {T,byId,nearest,similar,describe,path,byTempo,ensure,voice,noise,blip,click,level,spec,stopAll,col,api,loop,cv,hsl,trackCol,lerp,clamp,rnd,mmss,get ac(){return ac;},get muted(){return muted;}};
})();
