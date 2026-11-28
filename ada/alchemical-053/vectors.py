import itertools, pathlib, hashlib, json
P=pathlib.Path(__file__).parent
H=((1,1,-1,-1),(1,-1,1,-1),(1,-1,-1,1),(1,1,1,1))
def encode(v):
 s=[sum(a*h[j] for a,h in zip(v,H)) for j in range(4)]
 return s+[sum(x*(j+1)**k for j,x in enumerate(s)) for k in range(3)]
lines=[]
def emit(kind,*v): lines.append(' '.join(map(str,(kind,*v))))
for v in itertools.product((0,1,127,128,254,255),repeat=4):
 r,b,g,c=v; emit('A',*v,(r<<16)|(b<<8)|g,*encode(v))
for v in [(0,)*4,(255,)*4,(17,53,101,7),(100,)*4]:
 s=encode(v)
 for n in range(4):
  for lost in itertools.combinations(range(7),n):
   a=['_' if j in lost else x for j,x in enumerate(s)]; emit('R',*a,*v)
   if n<=1:
    for j in range(7):
     if j not in lost:
      for d in (-8,-1,1,8):
       b=a.copy(); b[j]+=d; emit('R',*b,*v)
 for i,j in itertools.combinations(range(7),2):
  a=s.copy();a[i]+=4;a[j]-=8;emit('H',*a)
for n in range(256): emit('G',n,int(1<=n<=9))
for mask in range(512):emit('B',mask,int(mask&60==0))
for t in list(range(720))+[2**64-1]:
 tick=t%360; phase=[(tick+i*4)%12 for i in range(3)];emit('T',t,t//360,tick,tick//12,*[(tick+i*120)%360 for i in range(3)],*phase,*[int('111110100000'[i]) for i in phase])
data=('\n'.join(lines)+'\n').encode();(P/'vectors.txt').write_bytes(data)
from collections import Counter
print(json.dumps({'counts':dict(Counter(x.split()[0] for x in lines)),'total':len(lines),'sha256':hashlib.sha256(data).hexdigest()},indent=2))
