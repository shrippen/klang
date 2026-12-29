import numpy as np, sys
SR=44100; x=np.fromfile("song.f32",np.float32); H=441; N=2048
k=(len(x)-N)//H; idx=np.arange(k)
W=np.hanning(N).astype(np.float32)
f=np.fft.rfftfreq(N,1/SR); e=np.geomspace(40,14000,33); 
M=np.stack([(f>=a)&(f<max(b,a+22)) for a,b in zip(e,e[1:])],1).astype(np.float32); M/=np.maximum(M.sum(0),1)
P=np.zeros((k,32),np.float32)
for i in range(0,k,2000):
    j=idx[i:i+2000]; F=np.abs(np.fft.rfft(x[j[:,None]*H+np.arange(N)]*W,axis=1)); P[j]=np.sqrt((F**2)@M)
D=np.log1p(200*P/P.max()); fl=np.maximum(D[2:]-D[:-2],0); fl=np.vstack([fl[:1],fl[:1],fl])[:k]
on=fl.sum(1); low=fl[:,:8].sum(1)
on=(on-np.convolve(on,np.ones(101)/101,"same")).clip(0); on/=on.std()
bpm0=105.976; p=6000/bpm0
g=np.exp(-.5*(np.arange(-8,9)/2.5)**2); loc=np.convolve(on,g,"same")
C=loc.copy(); B=np.full(k,-1)
off=np.arange(int(p*.7),int(p*1.4)); pen=-60*np.log(off/p)**2
for i in range(off[-1],k):
    s=C[i-off]+pen; j=s.argmax(); C[i]+=s[j]; B[i]=i-off[j]
i=k-int(p)+C[k-int(p):].argmax(); b=[]
while i>0: b.append(i); i=B[i]
b=np.array(b[::-1])*H/SR+N/2/SR
np.save("beats.npy",b); np.savez("bands.npz",P=P,on=on,low=low)
ib=np.diff(b); print("beats",len(b),"bpm med",60/np.median(ib),"spread",ib.std(), b[:6])
# meter
bi=((b-N/2/SR)*SR/H).astype(int).clip(0,k-1); a=np.array([low[max(0,i-3):i+4].max() for i in bi]); h=np.array([D[i] for i in bi])
hc=np.linalg.norm(np.diff(h,axis=0),axis=1)
for m in (3,4,6,8): print(m,[round(float(a[o::m].mean()),2) for o in range(m)],[round(float(hc[o::m].mean()),2) for o in range(m)])
db=20*np.log10(np.array([np.sqrt((x[int(t*SR):int((t+1)*SR)]**2).mean()) for t in range(len(x)//SR)])+1e-6)
for r in range(0,len(db),20): print(r,np.round(db[r:r+20]).astype(int))
