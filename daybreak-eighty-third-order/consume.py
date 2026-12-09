import pathlib,subprocess,sys,hashlib,json,os,zipfile,fcntl,tempfile,shutil
H=lambda b:hashlib.sha256(b).hexdigest()
P="c1f306069e17957cea6b28ef6b56407da049c2fca9ee8ce2a37a05911cbd9090"
D="cdd7b4da1c96f0dfb5463724b43862e64d41ff15d979895d241e63ad5d1a7fe7"
PREV="3c8070010d37595a1926543132d96d70f8b7a8079f4aa571d43f9be13a66327c"
ORIGIN="0f9ff1b7f2b773e31bbca891e5984590d20878f3554f59c34a6c812ff5a59d32"
T=[6039834304,22412879104,22412879104,17139391104]
old={(t,s,e) for t,n in enumerate(T) for s,e in [(0,1000000),(1000000,11000000),(11000000,111000000),(111000000,211000000),(211000000,311000000),(n//2,n//2+1000000),(n-1000000,n)]}
new=[(t,311000000,411000000) for t in range(4)]
def require(v):
 if not v:raise ValueError("qualification rejected")
def name(r):return "-".join(map(str,r))+".txt"
def canonical(r):
 t,s,e=r;body=f"DB86-PARTITION|{D}|{t}|{s}|{e}|{e-s}|PASS"
 return (body+"|"+H(body.encode())+"\n").encode()
def encode(x):return (json.dumps(x,sort_keys=True,separators=(",",":"))+"\n").encode()
def checkpoint(inv,prior,parent):
 return encode({"domain":D,"parent_archive":parent,"prior":prior,"count":sum(e-s for t,s,e in inv),"ranges":[[t,s,e,H(canonical((t,s,e)))] for t,s,e in sorted(inv)]})
def anchor(path):
 require(H(path.read_bytes())==P)
 with zipfile.ZipFile(path) as z:
  names=z.namelist();require(len(names)==len(set(names)))
  report=json.loads(z.read("coverage.json"))
  require(report["schema"]=="DB90-coverage-v1" and report["archive"]==D and report["parent_archive"]==PREV and report["executed"]==1252000000 and report["new"]==400000000 and report["target"]==sum(T) and report["remaining"]==sum(T)-1252000000 and report["full_coverage"] is False)
  inv=old-{(t,s,e) for t in range(4) for s,e in [(111000000,211000000),(211000000,311000000)]}
  prev=ORIGIN;history=[]
  for k in range(9):
   raw=checkpoint(inv,prev,ORIGIN if k<5 else PREV);require(z.read(f"highwater/{k:02}.json")==raw);history.append(raw);prev=H(raw)
   if k<4:inv.add((k,111000000,211000000))
   elif k<8:inv.add((k-4,211000000,311000000))
  require(inv==old and report["highwater"]==prev)
  files={n.removeprefix("ledger/"):z.read(n) for n in names if n.startswith("ledger/") and n.endswith(".txt")}
  require(set(files)=={name(r) for r in old})
  seen=set()
  for row in report["ranges"]:
   r=tuple(row[k] for k in ("triad","start","end"))
   require(r in old and r not in seen and row["count"]==r[2]-r[1] and files[name(r)]==canonical(r) and row["receipt_sha256"]==H(files[name(r)]));seen.add(r)
  require(seen==old)
 return files,history
def syncdir(p):
 fd=os.open(p,os.O_RDONLY);os.fsync(fd);os.close(fd)
def publish(p,data):
 tmp=p.with_name(p.name+".pending")
 with tmp.open("xb") as f:f.write(data);f.flush();os.fsync(f.fileno())
 os.link(tmp,p);tmp.unlink();syncdir(p.parent)
def load(l,j,external):
 files,history=anchor(external)
 require(l.is_dir() and j.is_dir() and not l.is_symlink() and not j.is_symlink())
 entries=sorted(j.iterdir());require(9<=len(entries)<=13)
 inv=set(old);prev=H(history[-1])
 for i,f in enumerate(entries):
  require(f.name==f"{i:02}.json" and f.is_file() and not f.is_symlink())
  if i<9:raw=history[i]
  else:
   inv.add(new[i-9]);raw=checkpoint(inv,prev,P);prev=H(raw)
  require(f.read_bytes()==raw)
 require({f.name for f in l.iterdir()}=={name(r) for r in inv})
 for r in inv:
  f=l/name(r);require(f.is_file() and not f.is_symlink() and f.read_bytes()==canonical(r))
 return inv,len(entries)-9,prev
def setup(l,j,external):
 files,history=anchor(external);l.mkdir();j.mkdir()
 for r in sorted(old):publish(l/name(r),files[name(r)])
 for i,raw in enumerate(history):publish(j/f"{i:02}.json",raw)
 syncdir(l.parent);syncdir(j.parent)
def admit(l,j,external,r):
 inv,k,prev=load(l,j,external);require(k<4 and r==new[k])
 t,s,e=r;require(0<=s<e<=T[t] and e-s<=100000000 and not any(t==u and s<y and x<e for u,x,y in inv))
 return inv,k,prev
def deny(fn):
 try:fn()
 except (ValueError,FileNotFoundError,KeyError,zipfile.BadZipFile):return
 raise RuntimeError("invalid state accepted")
def verify_process(l,j,p,ok):
 proc=subprocess.run([sys.executable,__file__,"verify",str(l),str(j),str(p)],capture_output=True)
 require((proc.returncode==0)==ok)
def main():
 if sys.argv[1]=="verify":
  inv,k,prev=load(*map(pathlib.Path,sys.argv[2:5]));print(k,sum(e-s for t,s,e in inv),prev);return
 b=str(pathlib.Path(sys.argv[2]).resolve());p=pathlib.Path(sys.argv[3]).resolve();d=pathlib.Path(sys.argv[4]).resolve();root=pathlib.Path(sys.argv[5]).resolve()
 require(H(d.read_bytes())==D)
 prior=pathlib.Path(sys.argv[6]).resolve();require(H(prior.read_bytes())==PREV)
 files,history=anchor(p)
 with zipfile.ZipFile(prior) as z:
  for i in range(5):require(z.read(f"highwater/{i:02}.json")==history[i])
  for r in old-{(t,211000000,311000000) for t in range(4)}:require(z.read("ledger/"+name(r))==files[name(r)])
 with tempfile.TemporaryDirectory() as tmp:
  base=pathlib.Path(tmp);l=base/"ledger";j=base/"highwater";setup(l,j,p)
  verify_process(l,j,p,True)
  for k in range(4):
   for r in old:
    if r[1]==211000000 and r[0]>=k:(l/name(r)).unlink(missing_ok=True)
   for i in range(k+5,9):(j/f"{i:02}.json").unlink(missing_ok=True)
   verify_process(l,j,p,False)
   shutil.rmtree(l);shutil.rmtree(j);setup(l,j,p)
  for r in old:
   deny(lambda:admit(l,j,p,r))
  for r in old:
   f=l/name(r);raw=f.read_bytes()
   for bad in (None,raw[:-1],b"foreign"):
    if bad is None:f.unlink()
    else:f.write_bytes(bad)
    verify_process(l,j,p,False);f.write_bytes(raw)
  bad=base/"bad.zip";bad.write_bytes(p.read_bytes()+b"x");verify_process(l,j,bad,False)
  verify_process(l,j,base/"absent.zip",False)
  verify_process(l,j,p,True)
 root.mkdir();l=root/"ledger";j=root/"highwater";setup(l,j,p)
 with (root/"writer.lock").open("xb") as lock:
  fcntl.flock(lock,fcntl.LOCK_EX|fcntl.LOCK_NB)
  for r in new:
   inv,k,prev=admit(l,j,p,r);t,s,e=r
   proc=subprocess.run([b,"partition",str(t),str(s),str(e),str(d)],capture_output=True,check=True)
   require(proc.stdout==canonical(r));publish(l/name(r),proc.stdout)
   inv.add(r);publish(j/f"{k+9:02}.json",checkpoint(inv,prev,P))
   verify_process(l,j,p,True);deny(lambda:admit(l,j,p,r))
  inv,k,prev=load(l,j,p);require(k==4 and inv==old|set(new))
  count=sum(e-s for t,s,e in inv);require(count==1652000000)
  report={"schema":"DB91-coverage-v1","archive":D,"parent_archive":P,"target":sum(T),"executed":count,"new":400000000,"remaining":sum(T)-count,"full_coverage":False,"highwater":prev,"ranges":[{"triad":t,"start":s,"end":e,"count":e-s,"receipt_sha256":H((l/name((t,s,e))).read_bytes())} for t,s,e in sorted(inv)]}
  publish(root/"coverage.json",encode(report))
 print("PASS successor anchor, 28 original receipts, 9 historical checkpoints, 4 coordinated baseline rollback denials, 84 receipt denials, 28 historical replays denied, 2 anchor denials, 4 successor replays denied, 400000000 new assertions, 1652000000 cumulative")
if __name__=="__main__":main()
