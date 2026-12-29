import numpy as np
P=np.load("bands.npz")["P"]; b=np.load("beats.npy"); F=np.fromfile("frames.bin","<f4").reshape(-1,16)
t=F[:,15]; T=np.arange(len(P))/100+.02
Q=np.stack([np.interp(t,T,P[:,i]) for i in range(32)],1); Q=(Q/np.percentile(P,99.7,axis=0)).clip(0,1)**.7
m=lambda a,c:Q[:,a:c].mean(1); rms=np.sqrt((P**2).mean(1)); l=np.interp(t,T,rms); l=(l/np.percentile(l,99.5)).clip(0,1)
np.concatenate([np.stack([l,m(0,8),m(8,20),m(20,32)],1),Q],1).astype("<f4").tofile("feed.bin"); print(len(F),Q.mean(),l.mean())
