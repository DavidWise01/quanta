import pathlib,subprocess,sys,hashlib,json,os,zipfile,fcntl,tempfile,shutil
H=lambda b:hashlib.sha256(b).hexdigest()
P="0f9ff1b7f2b773e31bbca891e5984590d20878f3554f59c34a6c812ff5a59d32"
D="cdd7b4da1c96f0dfb5463724b43862e64d41ff15d979895d241e63ad5d1a7fe7"
T=[6039834304,22412879104,22412879104,17139391104]
old={(t,s,e) for t,n in enumerate(T) for s,e in [(0,1000000),(1000000,11000000),(11000000,111000000),(n//2,n//2+1000000),(n-1000000,n)]}
new=[(t,111000000,211000000) for t in range(4)]
def name(r):return "-".join(map(str,r))+".txt"
def canonical(r):
 t,s,e=r;body=f"DB86-PARTITION|{D}|{t}|{s}|{e}|{e-s}|PASS"
 return (body+"|"+H(body.encode())+"\n").encode()
def syncdir(p):
 fd=os.open(p,os.O_RDONLY);os.fsync(fd);os.close(fd)
def publish(p,data):
 tmp=p.with_name(p.name+".pending")
 with tmp.open("xb") as f:f.write(data);f.flush();os.fsync(f.fileno())
 os.link(tmp,p);tmp.unlink();syncdir(p.parent)
def commitment(inv,prior):
 body={"domain":D,"parent_archive":P,"prior":prior,"count":sum(e-s for t,s,e in inv),"ranges":[[t,s,e,H(canonical((t,s,e)))] for t,s,e in sorted(inv)]}
 return (json.dumps(body,sort_keys=True,separators=(",",":"))+"\n").encode()
def checkpoints():
 inv=set(old);prev=P;out=[]
 for i in range(5):
  raw=commitment(inv,prev);out.append(raw);prev=H(raw)
  if i<4:inv.add(new[i])
 return out
def load(ledger,pins):
 assert ledger.is_dir() and pins.is_dir()
 assert not ledger.is_symlink() and not pins.is_symlink()
 expected=checkpoints();entries=sorted(pins.iterdir())
 assert 1<=len(entries)<=5
 for i,f in enumerate(entries):
  assert f.name==f"{i:02}.json" and f.is_file() and not f.is_symlink() and f.read_bytes()==expected[i]
 inv=old|set(new[:len(entries)-1])
 assert {f.name for f in ledger.iterdir()}=={name(r) for r in inv}
 for r in inv:
  f=ledger/name(r);assert f.is_file() and not f.is_symlink() and f.read_bytes()==canonical(r)
 return inv,len(entries)-1
def admit(ledger,pins,r):
 inv,k=load(ledger,pins)
 assert k<4 and r==new[k]
 t,s,e=r
 assert 0<=s<e<=T[t] and e-s<=100000000
 assert not any(t==u and s<y and x<e for u,x,y in inv)
 return k
def deny(fn):
 try:fn()
 except (AssertionError,FileNotFoundError,FileExistsError):return
 raise AssertionError("invalid state accepted")
def read_parent(parent):
 assert H(parent.read_bytes())==P
 with zipfile.ZipFile(parent) as z:
  names=z.namelist();assert len(names)==len(set(names))
  report=json.loads(z.read("coverage.json"))
  files={n:z.read(n) for n in names if n.endswith(".txt")}
 assert report["schema"]=="DB88-coverage-v1" and report["archive"]==D
 assert report["parent_archive"]=="464c83c7c620894a750458e43d7d157fea7caf3485b74069ab486fa83974cb81"
 assert report["target"]==sum(T) and report["executed"]==452000000 and report["remaining"]==sum(T)-452000000 and report["new"]==400000000 and report["full_coverage"] is False
 seen=set()
 for x in report["ranges"]:
  r=tuple(x[k] for k in ("triad","start","end"))
  assert r in old and r not in seen and x["count"]==r[2]-r[1]
  assert files[name(r)]==canonical(r) and H(files[name(r)])==x["receipt_sha256"]
  seen.add(r)
 assert seen==old and set(files)=={name(r) for r in old}
 return files
def setup(ledger,pins,files):
 ledger.mkdir();pins.mkdir()
 for r in sorted(old):publish(ledger/name(r),files[name(r)])
 publish(pins/"00.json",checkpoints()[0]);syncdir(ledger.parent);syncdir(pins.parent)
def cli():
 mode=sys.argv[1]
 if mode=="verify":
  inv,k=load(pathlib.Path(sys.argv[2]),pathlib.Path(sys.argv[3]))
  print(k,sum(e-s for t,s,e in inv));return
 b=str(pathlib.Path(sys.argv[2]).resolve());parent=pathlib.Path(sys.argv[3]).resolve();domain=pathlib.Path(sys.argv[4]).resolve();root=pathlib.Path(sys.argv[5]).resolve()
 assert H(domain.read_bytes())==D
 files=read_parent(parent)
 def external(ledger,pins,ok):
  p=subprocess.run([sys.executable,__file__,"verify",str(ledger),str(pins)],capture_output=True)
  assert (p.returncode==0)==ok,p.stderr
 with tempfile.TemporaryDirectory() as d:
  base=pathlib.Path(d);l=base/"ledger";p=base/"pins";setup(l,p,files)
  external(l,p,True)
  for r in sorted(old):
   deny(lambda:admit(l,p,r))
   f=l/name(r);raw=f.read_bytes()
   for bad in (None,raw[:-1],b"foreign"):
    if bad is None:f.unlink()
    else:f.write_bytes(bad)
    external(l,p,False);f.write_bytes(raw)
  r=new[0];assert admit(l,p,r)==0
  publish(l/name(r),canonical(r));external(l,p,False)
  publish(p/"01.json",checkpoints()[1]);external(l,p,True)
  deny(lambda:admit(l,p,r))
  (l/name(r)).unlink();external(l,p,False)
  publish(l/name(r),canonical(r))
  (p/"01.json").unlink();external(l,p,False)
  publish(p/"01.json",checkpoints()[1])
  f=p/"01.json";raw=f.read_bytes()
  for bad in (raw[:-1],checkpoints()[0],b"foreign"):
   f.write_bytes(bad);external(l,p,False)
  f.write_bytes(raw)
  publish(p/"02.json.pending",b"");external(l,p,False);(p/"02.json.pending").unlink()
  external(l,p,True)
 root.mkdir();l=root/"ledger";p=root/"highwater";setup(l,p,files)
 with (root/"writer.lock").open("xb") as lock:
  fcntl.flock(lock,fcntl.LOCK_EX|fcntl.LOCK_NB)
  for r in new:
   k=admit(l,p,r);t,s,e=r
   proc=subprocess.run([b,"partition",str(t),str(s),str(e),str(domain)],capture_output=True,check=True)
   assert proc.stdout==canonical(r)
   publish(l/name(r),proc.stdout);publish(p/f"{k+1:02}.json",checkpoints()[k+1])
   external(l,p,True);deny(lambda:admit(l,p,r))
  inv,k=load(l,p);assert k==4 and inv==old|set(new)
  count=sum(e-s for t,s,e in inv);assert count==852000000
  result={"schema":"DB89-coverage-v1","archive":D,"parent_archive":P,"target":sum(T),"executed":count,"new":400000000,"remaining":sum(T)-count,"full_coverage":False,"highwater":H(checkpoints()[4]),"ranges":[{"triad":t,"start":s,"end":e,"count":e-s,"receipt_sha256":H((l/name((t,s,e))).read_bytes())} for t,s,e in sorted(inv)]}
  publish(root/"coverage.json",(json.dumps(result,sort_keys=True,indent=2)+"\n").encode())
 print("PASS 20 original receipts, 60 historical corruption/deletion denials, 20 replay denials, cross-session highwater tests, 400000000 new assertions, 852000000 cumulative")
if __name__=="__main__":cli()
