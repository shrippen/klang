"""Song -> script -> path. Writes frames.bin (60 a second), way.bin (every 2 m), things.bin, plan.png."""
import numpy as np, matplotlib; matplotlib.use("Agg"); import matplotlib.pyplot as plt
FPS,G,HZ=60,9.81,100
b=np.load("beats.npy"); P=np.load("bands.npz")["P"]; T=len(P)/HZ
n=int(T*FPS); t=np.arange(n)/FPS; bars=b[0::4]
def sm(v,s):
    r=int(4*s*FPS)+1; w=np.exp(-.5*(np.arange(-r,r+1)/FPS/s)**2); return np.convolve(np.pad(v,r,mode="edge"),w/w.sum(),"valid")
def S(a,c,x): u=np.clip((x-a)/(c-a),0,1); return u*u*(3-2*u)
rms=np.sqrt((P**2).mean(1)); dbf=20*np.log10(np.interp(t,np.arange(len(rms))/HZ,rms)/rms.max()+1e-4)
lo,hi=np.percentile(sm(dbf,.8),[8,98]); E=np.clip((sm(dbf,.8)-lo)/(hi-lo),0,1); qs=np.sort(sm(dbf,.8)); E0=E; E=.45*E+.55*np.searchsorted(qs,sm(dbf,.8))/n
# ---- script: breaks, returns, phrases
low=E0<.35; edges=np.flatnonzero(np.diff(low.astype(int)))
near=lambda x: bars[np.abs(bars-x).argmin()]
breaks=[]
for i in edges:
    if low[i+1] and t[i]>20:
        j=[k for k in edges if k>i and not low[k+1]]
        if j and t[j[0]]-t[i]>5 and t[j[0]]<T-30: breaks.append((near(t[i]),near(t[j[0]]+.4)))
rise=[sm(dbf,.15)[int((z+1.2)*FPS)]-sm(dbf,.15)[int((z-1)*FPS)] for _,z in breaks]
JUMP=breaks[int(np.argmax(rise))][1]; FLY=4*np.median(np.diff(b)); print("breaks",breaks,"rise",np.round(rise,1),"jump",JUMP,"fly",round(FLY,2))
ph=[]; marks=sorted({bars[0],*[x for br in breaks for x in br]}); marks.append(T)
for a,c in zip(marks,marks[1:]):
    i=[x for x in bars if a-.01<=x<c-9]; ph+= i[0::8] if len(i) else [a]
ph=sorted(set(ph)); ph=[p for k,p in enumerate(ph) if k==0 or p-ph[k-1]>8.5 or any(abs(p-m)<.1 for m in marks)]; pe=ph+[T]
en=np.array([E[int(a*FPS):int(c*FPS)].mean() for a,c in zip(pe,pe[1:])])
kind=["break" if any(abs(a-x)<.1 for x,_ in breaks) else "way" for a in ph]
order=sorted([k for k in range(len(ph)) if kind[k]=="way" and 60<ph[k]<T-45 and abs(ph[k]-JUMP)>1],key=lambda k:-en[k]); peaks=[]
for k in order:
    if len(peaks)<4 and all(abs(ph[k]-ph[j])>45 for j in peaks): peaks.append(k)
for k in peaks: kind[k]="mark"
# ---- speed and slope
v=9+17*sm(E,1.2)**1.4
for x,z in breaks: v*=1-.25*S(x,x+2,t)*(1-S(z-.6,z,t))
v+=7*S(JUMP-.5,JUMP+.3,t)*(1-S(JUMP+3,JUMP+16,t)); v*=S(-1,5,t)*(1-.9*S(T-9,T-2,t))
bar=np.interp(t,bars,np.arange(len(bars)))
grade=-.42*(sm(E,1.5)-sm(E,9))-.05*sm(E,2)*np.sin(np.pi*bar)       # what changes tilts; waves over two bars
for x,z in breaks: grade+=.09*S(x-1,x+2,t)*(1-S(z-1.5,z,t))
top=JUMP
want=np.interp(t,[0,60,top-10,top,T],[0,15,225,245,30])
for k_ in peaks: want+=32*S(ph[k_]-20,ph[k_]-2,t)*(1-S(ph[k_]-1,pe[k_+1]-2,t))
# ---- turns: the best of many throws
def lay(rng):
    k=np.zeros(n); mk=[]
    for i,(a,c) in enumerate(zip(pe,pe[1:])):
        A,C=int(a*FPS),min(int(c*FPS),n); m=C-A; u=np.linspace(0,1,m); long=(v[A:C]).sum()/FPS; e=en[i]
        if kind[i]=="mark":
            turn=np.radians(rng.uniform(120,185)); w=S(0,.12,u)*(1-S(.86,1,u)); w/=w.mean(); k[A:C]=-turn/long*w; mk.append((i,A,C))
        elif kind[i]=="break": k[A:C]=rng.uniform(-1,1)*np.radians(18)/long
        else:
            half=max(1,round((c-a)/(2.27*(2 if e>.75 else 4)))); bias=np.radians(rng.uniform(-60,130))/long
            k[A:C]=bias*np.sin(np.pi*u)**.5*1.2+rng.choice([-1,1])*np.sin(np.pi*half*u)*(.0035+.0045*e)
    k*=1-S(JUMP-3,JUMP-1,t)*(1-S(JUMP+FLY+1,JUMP+FLY+3,t))
    k=sm(k,.5); th=np.cumsum(k*v)/FPS; return k,th,np.cumsum(v*np.cos(th))/FPS,np.cumsum(v*np.sin(th))/FPS,mk
best=None
for seed in range(6000):
    rng=np.random.default_rng(seed); k,th,x,z,mk=lay(rng); q=slice(None,None,45); X,Z,TT=x[q],z[q],t[q]
    cx,cz=(X.max()+X.min())/2,(Z.max()+Z.min())/2; box=max(np.ptp(X),np.ptp(Z))/2
    d=np.hypot(X[:,None]-X,Z[:,None]-Z); s=np.cumsum(v)[q]/FPS; far=np.abs(s[:,None]-s)>650
    dm=np.where(far,d,9e9).min(); cost=max(0,box-1500)*2+max(0,330-dm)*8
    for i,A,C in mk:
        M=(A+C)//2; R=1/abs(k[M]); c=(x[M]+R*np.sin(th[M]),z[M]-R*np.cos(th[M])); o=(TT<t[A]-3)|(TT>t[C-1]+3); cost+=max(0,R+60-np.hypot(X-c[0],Z-c[1])[o].min())*6+max(0,R-190)*3
    j=int((JUMP+FLY/2)*FPS); f=(np.cos(th[j]),np.sin(th[j])); al=(X-x[j])*f[0]+(Z-z[j])*f[1]; la=np.abs(-(X-x[j])*f[1]+(Z-z[j])*f[0]); hit=(np.abs(al)<60)&(la<900)&(np.abs(TT-JUMP)>6); cost+=hit.sum()*300
    if best is None or cost<best[0]: best=(cost,seed,dm,box,cx,cz)
cost,seed,dm,box,cx,cz=best; print("seed",seed,"cost",round(cost),"nearest",round(dm),"half box",round(box))
k,th,x,z,mk=lay(np.random.default_rng(seed)); x-=cx; z-=cz
# ---- height, the leap in it
y=np.zeros(n); h=0.
ja,jb=int(JUMP*FPS),int((JUMP+FLY)*FPS); vy=0
for i in range(n):
    if ja<=i<jb: vy=grade[ja-1]*v[ja-1]-G*(i-ja)/FPS if i>ja else grade[ja-1]*v[ja-1]; h+=vy/FPS
    else:
        g=grade[i]+np.clip((want[i]-h)*.003,-.09,.09)
        if i>=jb: g+= (vy/v[jb]-g)*(1-S(jb,jb+2.6*FPS,i))
        grade[i]=g; h+=g*v[i]/FPS
    y[i]=h
s=np.cumsum(v)/FPS; vyy=np.gradient(y)*FPS; pitch=np.arctan2(vyy,v); ay=sm(np.gradient(sm(vyy,.08))*FPS,.05); ay[ja:jb]=-G
lat=v*v*k; bank=sm(np.clip(np.arctan(.85*lat/G),-.5,.5),.35)       # + leans right
# ---- in the carriage: a lamp that hangs, a cup that floats
feel=np.maximum(G+ay,0.); lamp=np.zeros(n); w=a_=0.; cup=np.zeros(n); cv=0.; c_=0.
al=np.gradient(v)*FPS
for i in range(n):
    for _ in range(4):
        dt=1/FPS/4; w+=(-(feel[i]*np.sin(a_)+al[i]*np.cos(a_))/.35-1.1*w)*dt; a_+=w*dt
    if i==ja: w+=.9; cv=.13
    lamp[i]=a_
    cv+=(-.02 if feel[i]<2 else -9.)/FPS; c_+=cv/FPS
    if c_<0: c_=0; cv=-cv*.35 if cv<-.3 else 0
    cup[i]=c_
shock=np.where(t>JUMP+FLY,-.11*np.exp(-np.maximum(t-JUMP-FLY,0)*5)*np.cos((t-JUMP-FLY)*26),0)
# ---- the land's shape along the way (left depth, wall away, wall height, right rise, woods)
def shape(name):
    return dict(calm=(22,240,30,16,.5),way=(48,330,50,30,1.),mark=(85,900,10,34,.4),gorge=(9,15,75,60,0.),ridge=(150,900,0,-120,0.),plateau=(5,420,40,3,0.),deep=(70,420,90,45,.8))[name]
par=np.zeros((n,5)); par[:]=shape("calm")
gorge=np.zeros(n)
for i,(a,c) in enumerate(zip(pe,pe[1:])):
    m=(t>=a)&(t<c); nm={"mark":"mark","break":"plateau"}.get(kind[i],"calm" if en[i]<.35 else "deep" if a>JUMP-1 else "way"); par[m]=shape(nm)
    if kind[i]=="mark" and kind[i-1]!="break": g=(t>=a-9.1)&(t<a); par[g]=shape("gorge"); gorge[g]=1
br=breaks[int(np.argmax(rise))]; m=(t>=br[0])&(t<JUMP+FLY+1); par[m]=shape("ridge")
par=np.stack([sm(par[:,j],.45) for j in range(5)],1)
# ---- out
frames=np.stack([x,y,z,th,pitch,bank,v,lamp,cup,shock,E,S(br[0],br[0]+3,t)*(1-S(JUMP,JUMP+1.5,t))+sum(.8*S(p,p+2,t)*(1-S(q,q+3,t)) for p,q in breaks if q!=JUMP),sm(gorge,.4),(t>=JUMP)&(t<JUMP+FLY),np.interp(t,b,np.arange(len(b))),t],1).astype("<f4")
frames.tofile("frames.bin")
u=np.arange(0,s[-1],2.); it=lambda a:np.interp(u,s,a)
ga=y.copy(); way=np.stack([it(x),it(ga),it(z),it(th),*[it(par[:,j]) for j in range(5)],it(t)],1).astype("<f4"); way.tofile("way.bin")
rows=[]; put=lambda kind_,px,py,pz,ang,size,seed: rows.append((kind_,px,py,pz,ang,size,seed,0))
at=lambda tt: [np.interp(tt,t,a) for a in (x,y,z,th)]
for c,i in enumerate(sorted(peaks)):
    A,C=[(p,q,r) for p,q,r in mk if p==i][0][1:]; M=(A+C)//2; R=len(k[A:C])/len(k[A:C])/abs(k[M]); px,pz=x[M]+R*np.sin(th[M]),z[M]-R*np.cos(th[M]); put(1,px,y[A:C].mean(),pz,0,1+.28*c,R)
    for bb in b[(b>=pe[i])&(b<pe[i+1])]:
        X_,Y_,Z_,H_=at(bb); f=.34; put(2,X_+(px-X_)*f,Y_,Z_+(pz-Z_)*f,H_,1+.6*(np.argmin(np.abs(b-bb))%4==0),np.argmin(np.abs(b-bb)))
gb=np.sort(np.concatenate([b,(b[1:]+b[:-1])/2]))
for bb in gb:
    if np.interp(bb,t,gorge)>.5: put(3,*at(bb),1,0)
for j,bb in enumerate(b):
    e=np.interp(bb,t,E); i=np.searchsorted(ph,bb+.01)-1
    if i>=0 and kind[i]=="way" and np.interp(bb,t,gorge)<.01 and not(br[0]<bb<JUMP+4): put(4,*at(bb),1,j)
j=int((JUMP+FLY/2)*FPS); put(5,x[j],y[ja],z[j],th[j],s[jb]-s[ja],0)
np.array(rows,"<f4").tofile("things.bin")
for a,c,e,q in zip(pe,pe[1:],en,kind): print(f"{a:6.1f}-{c:6.1f} {e:.2f} {q}")
print(f"way {s[-1]:.0f} m, height {y.min():.0f}..{y.max():.0f}, grade {np.tan(pitch).min():.2f}..{np.tan(pitch).max():.2f}, bank {np.degrees(bank).min():.0f}..{np.degrees(bank).max():.0f}, yaw {np.degrees(abs(k*v)).max():.0f}/s, leap {s[jb]-s[ja]:.0f} m long {y[ja]-y[jb]:.0f} m deep, down to {np.degrees(pitch).min():.0f} deg")
fig,ax=plt.subplots(1,3,figsize=(20,6)); ax[0].scatter(x,z,c=E,s=3,cmap="turbo"); ax[0].invert_yaxis(); ax[0].set_aspect("equal")
for r in rows:
    if r[0]==1: ax[0].plot(r[1],r[3],"k^",ms=10)
for a,q in zip(ph,kind): i=int(a*FPS); ax[0].text(x[i],z[i],f"{a:.0f}{q[0]}",fontsize=8)
ax[1].plot(t,y,"k"); ax[1].twinx().plot(t,E,lw=.7); ax[2].plot(t,v); ax[2].plot(t,np.degrees(bank)); plt.tight_layout(); plt.savefig("plan.png",dpi=60)
