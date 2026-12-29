import numpy as np, json
F=np.fromfile("frames.bin","<f4").reshape(-1,16)[::12]; T=np.fromfile("things.bin","<f4").reshape(-1,8)
r=lambda a,n=1:[round(float(v),n) for v in a]
json.dump(dict(dt=.2,x=r(F[:,0]),z=r(F[:,2]),y=r(F[:,1]),v=r(F[:,6]*3.6,0),e=r(F[:,10],2),bank=r(np.degrees(F[:,5]),0),
 marks=[r(m[[1,3]]) for m in T if m[0]==1],leap=[331.1,333.4],
 parts=[[0,"Morgennebel"],[18.6,"Hochtal"],[100,"Galerie"],[109.2,"Kehre 1"],[127.3,"Hangfahrt"],[190.6,"Galerie"],[199.7,"Kehre 2"],[217.9,"Hangfahrt"],[236,"Stille: Hochebene"],[249.6,"Kehre 3"],[267.7,"Abendgold"],[294.8,"Galerie"],[303.9,"Kehre 4"],[324.3,"Stille: Schneegrat"],[331.1,"Sprung"],[333.4,"Talfahrt"],[384.9,"Dämmerung"]]),open("d.json","w"))
open("page/daten.js","w").write("const D="+open("d.json").read()+";")
