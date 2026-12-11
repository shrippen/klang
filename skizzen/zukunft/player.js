'use strict';
/* Nachbau des Players für beide Entwürfe: ein Lied läuft, eins ist das nächste.
   Pegel kommen aus dem Takt und Aufbau des Liedes, darum bewegt sich alles auch ohne Ton. */
const P = (() => {
  const FADE = 2.5, START_AT = 41;
  // Aufbau je Lied: Name, Anteil, Stärke von Bass, Mitten, Höhen
  const FORM = [['Intro',.1,.15,.5,.3],['Strophe',.2,.7,.5,.35],['Refrain',.16,1,.85,.9],['Strophe',.18,.75,.6,.4],['Bruch',.1,.1,.75,.15],['Refrain',.18,1,.95,1],['Ausklang',.08,.3,.35,.2]];
  const subs = [], heard = [];
  const s = {song:null,next:null,by:'',pos:0,playing:true,hold:false,strip:{bass:0,mid:0,high:0,hp:10,lp:18000},orbit:false};
  let voice = null, role = '', ang = 0;

  const on = f => subs.push(f), emit = w => subs.forEach(f => f(w));
  const db = g => 10 ** (g / 20);
  function sections(){ let t = 0; return FORM.map(f => { const o = {n:f[0],a:t,b:t+f[1],low:f[2],mid:f[3],high:f[4]}; t += f[1]; return o; }); }
  const SEC = sections();
  const secAt = f => SEC.find(x => f < x.b) || SEC[SEC.length-1];

  function applyStrip(){
    if(!voice){ return; }
    const q = s.strip;
    voice.setEQ(q.bass,q.mid,q.high); voice.setHP(q.hp); voice.setLP(q.lp);
  }
  function startVoice(fade){
    voice = K.voice(s.song,{gain:0});
    voice.n = Math.floor(s.pos * s.song.bpm / 15); voice.setGain(.7,fade); role = ''; applyStrip();
  }
  function dropVoice(fade){ if(voice){ voice.stop(fade); voice = null; } }

  function radio(){ const n = K.similar(s.song.id,1,heard.slice(-8))[0]; s.next = n; s.by = 'radio'; }
  function play(song,pos=0,fade=.3){
    dropVoice(fade); s.song = song; s.pos = pos; s.playing = true; s.hold = false;
    heard.push(song.id); radio();
    if(K.ac){ startVoice(fade); }
    emit('song');
  }
  function setNext(song,by){ s.next = song; s.by = by; emit('next'); }
  function toggle(){ s.playing = !s.playing; if(!s.playing){ dropVoice(.2); } emit('state'); }
  function seek(sec){ s.pos = K.clamp(sec,0,s.song.len-.1); if(voice){ voice.n = Math.floor(s.pos*s.song.bpm/15); } }
  function back(){ if(s.pos > 4 || heard.length < 2){ return seek(0); } heard.pop(); play(K.byId(heard.pop())); }
  function setStrip(o){ Object.assign(s.strip,o); applyStrip(); }

  function tick(dt){
    if(!s.playing){ return; }
    if(!voice && K.ac){ startVoice(.2); }
    s.pos += Math.min(dt,1);
    const sec = secAt(s.pos/s.song.len);
    if(voice){
      const r = sec.n + s.song.id;
      if(r !== role){
        role = r; voice.roles = new Set([sec.low>.5&&'drums',sec.low>.25&&'bass','pad',sec.mid>.5&&'lead',sec.high>.5&&'arp'].filter(Boolean));
      }
      if(s.orbit){ ang += dt*1.4; voice.setPan(Math.sin(ang)*.9); } else if(ang){ ang = 0; voice.setPan(0); }
    }
    if(s.pos >= s.song.len - FADE){ if(s.hold){ return seek(0); } play(s.next,0,FADE); }
  }

  /* Pegel 0..1 nach dem Kanalzug */
  function lv(){
    if(!s.playing){ return {low:0,mid:0,high:0}; }
    const b = s.pos*s.song.bpm/60, c = secAt(s.pos/s.song.len), q = s.strip, fr = x => x-Math.floor(x);
    const cut = q.hp > 100 ? .15 : 1, top = q.lp < 5000 ? .12 : 1;
    return {low:Math.min(1,Math.exp(-3.2*fr(b))*c.low*cut*db(q.bass*.5)),
      mid:Math.min(1,c.mid*(.45+.4*Math.abs(Math.sin(b*2.1)*Math.cos(b*.7)))*db(q.mid)),
      high:Math.min(1,Math.exp(-4*fr(b*2))*c.high*top*db(q.high*.7))};
  }
  function spec(n){
    const l = lv(), b = s.pos*s.song.bpm/60;
    return Array.from({length:n},(_,i)=>{ const f=i/(n-1), w=f<.33?K.lerp(l.low,l.mid,f*3):K.lerp(l.mid,l.high,(f-.33)*1.5); return K.clamp(w*(.55+.45*Math.sin(i*1.7+Math.floor(b*4)*2.3))); });
  }
  /* Hüllkurve eines Bandes über das ganze Lied, n Werte */
  function wave(song,band,n){
    const r = K.rnd(song.i*97+band.length*31);
    return Array.from({length:n},(_,i)=>{ const x=secAt(i/n)[band]; return x*(.45+.55*r())*(band==='low'&&i%2?.6:1); });
  }

  /* ---- Cover: ein Motiv aus den Schlagworten ---- */
  const S = 256, arts = {};
  const MOTIF = [['maschine|rausch|zorn','face'],['neon|stadt|bahn','city'],['meer|wasser|nebel','sea'],['feuer|wüste|sommer','sun'],['liebe|wald|kind|morgen','bloom']];
  const motif = t => { for(const g of t.tags){ const m=MOTIF.find(x=>x[0].split('|').includes(g)); if(m){ return m[1]; } } return 'eye'; };
  function art(t,pal,key){
    const k = t.id+key; if(arts[k]){ return arts[k]; }
    const c = document.createElement('canvas'); c.width = c.height = S; const x = c.getContext('2d'), [bg,a,b,d] = pal, r = K.rnd(t.i*31+5);
    const poly=(col,p)=>{ x.fillStyle=col; x.beginPath(); p.forEach((q,i)=>i?x.lineTo(q[0],q[1]):x.moveTo(q[0],q[1])); x.fill(); };
    const disc=(col,X,Y,R)=>{ x.fillStyle=col; x.beginPath(); x.arc(X,Y,R,0,7); x.fill(); };
    const g=x.createLinearGradient(0,0,0,S); g.addColorStop(0,bg); g.addColorStop(1,b); x.fillStyle=g; x.fillRect(0,0,S,S);
    const draw = {
      face(){ disc(a,128,118,112); poly(bg,[[60,256],[74,214],[106,204],[106,176],[152,176],[152,204],[186,214],[200,256]]);
        poly(d,[[84,86],[96,50],[128,38],[160,50],[174,86],[170,140],[150,182],[128,194],[106,182],[88,140]]);
        poly(b,[[128,38],[160,50],[174,86],[170,140],[150,182],[128,194],[138,150],[124,128],[134,96]]);
        poly(bg,[[78,92],[180,86],[178,116],[140,120],[128,110],[116,120],[82,116]]); poly(a,[[90,98],[168,94],[167,102],[90,106]]);
        poly(bg,[[110,160],[128,156],[148,160],[128,168]]); poly(bg,[[84,88],[90,44],[128,24],[168,42],[176,86],[150,60],[112,62]]); },
      city(){ disc(d,176,78,46); for(let l=0;l<3;l++){ for(let X=-10;X<S;){ const w=20+r()*30,h=50+r()*70+l*8; x.fillStyle=[b,a,bg][l]; x.fillRect(X,S-h-(2-l)*42,w,S); if(l===2){ x.fillStyle=d; for(let y=S-h+8;y<S;y+=14){ if(r()>.45){ x.fillRect(X+5,y,w*.5,4); } } } X+=w+r()*9; } } },
      sea(){ disc(a,128,96,60); for(let l=0;l<6;l++){ x.fillStyle=[d,b,a,bg,b,bg][l]; x.beginPath(); x.moveTo(0,S); for(let X=0;X<=S;X+=8){ x.lineTo(X,118+l*24+Math.sin(X*.03+l*1.7+t.i)*13); } x.lineTo(S,S); x.fill(); } },
      sun(){ disc(d,128,120,86); for(let i=0;i<7;i++){ x.fillStyle=bg; x.fillRect(30,112+i*14,196,2+i*1.6); } poly(bg,[[0,256],[0,206],[70,164],[120,206],[180,150],[256,212],[256,256]]); poly(a,[[180,150],[256,212],[256,256],[200,256]]); },
      bloom(){ for(let l=0;l<3;l++){ for(let i=0;i<7;i++){ x.save(); x.translate(128,128); x.rotate(i/7*6.283+l*.4+t.i); x.fillStyle=[b,a,d][l]; x.beginPath(); x.ellipse(0,-(78-l*25),25-l*5,46-l*12,0,0,7); x.fill(); x.restore(); } } disc(bg,128,128,14); },
      eye(){ x.fillStyle=d; x.beginPath(); x.moveTo(14,128); x.quadraticCurveTo(128,20,242,128); x.quadraticCurveTo(128,236,14,128); x.fill(); disc(a,128,128,54); disc(b,128,128,38); disc(bg,128,128,24); disc(d,142,112,9); },
    };
    draw[motif(t)](); arts[k] = c; return c;
  }

  /* Delaunay (Bowyer-Watson) für Mosaik, Wand und Körper */
  function delaunay(pts){
    const n=pts.length, p=pts.concat([[-9e3,-9e3],[9e3*2,-9e3],[0,9e3*2]]); let tr=[[n,n+1,n+2]];
    const inC=(t,q)=>{ const [a,b,c]=t.map(i=>p[i]),D=2*(a[0]*(b[1]-c[1])+b[0]*(c[1]-a[1])+c[0]*(a[1]-b[1])); if(!D){ return true; }
      const A=a[0]**2+a[1]**2,B=b[0]**2+b[1]**2,C=c[0]**2+c[1]**2,X=(A*(b[1]-c[1])+B*(c[1]-a[1])+C*(a[1]-b[1]))/D,Y=(A*(c[0]-b[0])+B*(a[0]-c[0])+C*(b[0]-a[0]))/D;
      return (q[0]-X)**2+(q[1]-Y)**2 < (a[0]-X)**2+(a[1]-Y)**2; };
    for(let i=0;i<n;i++){
      const bad=tr.filter(t=>inC(t,p[i])), ed=new Map();
      bad.forEach(t=>[[0,1],[1,2],[2,0]].forEach(([u,v])=>{ const k=Math.min(t[u],t[v])+'_'+Math.max(t[u],t[v]); ed.set(k,ed.has(k)?null:[t[u],t[v]]); }));
      tr=tr.filter(t=>!bad.includes(t)); ed.forEach(e=>e&&tr.push([e[0],e[1],i]));
    }
    return tr.filter(t=>t.every(i=>i<n));
  }
  const mos={};
  function mosaic(t,pal,key,n=150){
    const k=t.id+key+n; if(mos[k]){ return mos[k]; }
    const src=art(t,pal,key).getContext('2d').getImageData(0,0,S,S).data, r=K.rnd(t.i+9), pts=[[0,0],[S,.1],[.1,S],[S,S-.1]];
    for(let i=1;i<6;i++){ const q=i*S/6; pts.push([q,0],[q+3,S],[0,q],[S,q+3]); }
    for(let i=0;i<n;i++){ pts.push([6+r()*(S-12),6+r()*(S-12)]); }
    const c=document.createElement('canvas'); c.width=c.height=S; const x=c.getContext('2d');
    delaunay(pts).forEach(T=>{ const q=T.map(i=>pts[i]), X=K.clamp((q[0][0]+q[1][0]+q[2][0])/3,0,S-1)|0, Y=K.clamp((q[0][1]+q[1][1]+q[2][1])/3,0,S-1)|0, o=(Y*S+X)*4, f=.78+r()*.4;
      x.fillStyle=x.strokeStyle=`rgb(${src[o]*f|0},${src[o+1]*f|0},${src[o+2]*f|0})`; x.lineWidth=.8; x.beginPath(); q.forEach((z,i)=>i?x.lineTo(...z):x.moveTo(...z)); x.closePath(); x.fill(); x.stroke(); });
    mos[k]=c; return c;
  }

  play(K.byId('t09'),START_AT);
  return {s,on,play,setNext,radio,toggle,seek,back,setStrip,tick,lv,spec,wave,SEC,secAt,art,mosaic,delaunay,heard,skip:()=>play(s.next)};
})();
const $ = q => document.querySelector(q);
const REDUCED = matchMedia('(prefers-reduced-motion: reduce)').matches;
