import ctypes,hashlib,json,statistics,sys,time,struct
from pathlib import Path
lib=ctypes.CDLL(sys.argv[1])
for name,n in [('alc_sample',3),('alc_chip',3)]:
 f=getattr(lib,name);f.argtypes=[ctypes.c_uint32]*n;f.restype=ctypes.c_int32
for name in ['alc_abi','alc_authority']:
 f=getattr(lib,name);f.argtypes=[];f.restype=ctypes.c_int32
assert lib.alc_abi()==1 and lib.alc_authority()==0
def run():
 out=[]
 for t in range(1080):
  for j in range(3):
   for f in range(5):out.append(lib.alc_sample(t,j,f))
  b=[(t*17+i*53)%256 for i in range(12)]
  for i in range(0,12,3):
   w=b[i]*65536+b[i+1]*256+b[i+2]
   for k in range(7):out.append(lib.alc_chip(w,t%256,k))
 return out
expected=run();times=[]
for _ in range(5):assert run()==expected
for _ in range(31):
 start=time.perf_counter_ns();out=run();times.append(time.perf_counter_ns()-start);assert out==expected
print(json.dumps(dict(substrate='native_ctypes',calls=len(expected),samples_ns=times,median_ns=statistics.median(times),digest=hashlib.sha256(struct.pack('<'+'i'*len(expected),*expected)).hexdigest(),binary_bytes=Path(sys.argv[1]).stat().st_size,authority='HOLD')))
