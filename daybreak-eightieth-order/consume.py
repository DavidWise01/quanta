import pathlib,subprocess,sys,hashlib,json,os,zipfile,fcntl,tempfile,shutil
H=lambda b:hashlib.sha256(b).hexdigest()
b=str(pathlib.Path(sys.argv[1]).resolve())
parent=pathlib.Path(sys.argv[2]).resolve();domain=pathlib.Path(sys.argv[3]).resolve();root=pathlib.Path(sys.argv[4]).resolve()
P="464c83c7c620894a750458e43d7d157fea7caf3485b74069ab486fa83974cb81"
D="cdd7b4da1c96f0dfb5463724b43862e64d41ff15d979895d241e63ad5d1a7fe7"
T=[6039834304,22412879104,22412879104,17139391104]
assert H(parent.read_bytes())==P and H(domain.read_bytes())==D
old={(t,s,e) for t,n in enumerate(T) for s,e in [(0,1000000),(1000000,11000000),(n//2,n//2+1000000),(n-1000000,n)]}
new={(t,11000000,111000000) for t in range(4)}
def name(r):return "-".join(map(str,r))+".txt"
def canonical(r):
 t,s,e=r;body=f"DB86-PARTITION|{D}|{t}|{s}|{e}|{e-s}|PASS"
 return (body+"|"+H(body.encode())+"\n").encode()
def validate(report,files):
 assert report["schema"]=="DB87-coverage-v1" and report["archive"]==D
 assert report["parent_archive"]=="ae14e935ac1305336ba8f0528b32582c610f7f143efb308058ee541e4f38fe6e"
 assert report["target"]==sum(T) and report["executed"]==52000000 and report["remaining"]==sum(T)-52000000 and report["new"]==40000000 and report["full_coverage"] is False
 seen=set()
 for x in report["ranges"]:
  r=tuple(x[k] for k in ("triad","start","end"))
  assert r in old and r not in seen and x["count"]==r[2]-r[1]
  assert files[name(r)]==canonical(r) and H(files[name(r)])==x["receipt_sha256"]
  seen.add(r)
 assert seen==old and set(files)=={name(r) for r in old}
with zipfile.ZipFile(parent) as z:
 names=z.namelist();assert len(names)==len(set(names))
 report=json.loads(z.read("coverage.json"))
 files={n:z.read(n) for n in names if n.endswith(".txt")}
 validate(report,files)
def deny(f):
 try:f()
 except (AssertionError,KeyError,FileExistsError):return
 raise AssertionError("invalid state accepted")
for k in files:
 for v in (None,files[k][:-1],b"foreign"):
  x=dict(files)
  if v is None:del x[k]
  else:x[k]=v
  deny(lambda:validate(report,x))
def admit(r,inventory):
 t,s,e=r
 assert 0<=t<4 and 0<=s<e<=T[t] and e-s<=100000000
 assert not any(t==u and s<y and x<e for u,x,y in inventory)
for r in old:deny(lambda:admit(r,old))
def syncdir(p):
 fd=os.open(p,os.O_RDONLY);os.fsync(fd);os.close(fd)
def publish(p,data):
 tmp=p.with_name(p.name+".pending")
 with tmp.open("xb") as f:f.write(data);f.flush();os.fsync(f.fileno())
 os.link(tmp,p);tmp.unlink();syncdir(p.parent)
def load(p):
 assert p.is_dir()
 seen=set()
 for f in p.iterdir():
  if f.name=="writer.lock":continue
  assert f.is_file() and not f.is_symlink() and f.name.endswith(".txt")
  r=tuple(map(int,f.stem.split("-")))
  assert r in old|new and f.read_bytes()==canonical(r)
  seen.add(r)
 assert old<=seen
 return seen
def gate(p,r):
 inventory=load(p);admit(r,inventory)
def setup(p):
 p.mkdir();publish(p/"writer.lock",b"")
 for r in sorted(old):publish(p/name(r),files[name(r)])
 syncdir(p.parent)
with tempfile.TemporaryDirectory() as d:
 p=pathlib.Path(d)/"ledger";setup(p);r=min(new)
 for bad in (b"",canonical(r)[:20],canonical(r)):
  f=p/(name(r)+".pending");publish(f,bad);deny(lambda:gate(p,r));assert f.read_bytes()==bad;f.unlink()
 f=p/name(min(old));raw=f.read_bytes();f.unlink();deny(lambda:gate(p,r));publish(f,raw)
 publish(p/name(r),canonical(r));deny(lambda:gate(p,r))
 assert load(p)==old|{r}
 print("PASS 3 interrupted staging denials, missing retained receipt denial, completed successor replay denial")
setup(root)
with (root/"writer.lock").open("rb") as lock:
 fcntl.flock(lock,fcntl.LOCK_EX|fcntl.LOCK_NB)
 for r in sorted(new):
  gate(root,r);t,s,e=r
  proc=subprocess.run([b,"partition",str(t),str(s),str(e),str(domain)],capture_output=True,check=True)
  assert proc.stdout==canonical(r)
  publish(root/name(r),proc.stdout)
  assert r in load(root)
  deny(lambda:gate(root,r))
 inventory=load(root);assert inventory==old|new
 count=sum(e-s for t,s,e in inventory);assert count==452000000
 result={"schema":"DB88-coverage-v1","archive":D,"parent_archive":P,"target":sum(T),"executed":count,"new":400000000,"remaining":sum(T)-count,"full_coverage":False,"ranges":[{"triad":t,"start":s,"end":e,"count":e-s,"receipt_sha256":H((root/name((t,s,e))).read_bytes())} for t,s,e in sorted(inventory)]}
 publish(root/"coverage.json",(json.dumps(result,sort_keys=True,indent=2)+"\n").encode())
 print("PASS 16 historical receipts, 48 receipt denials, 16 historical replay denials, 4 successor replays denied, 400000000 new assertions, 452000000 cumulative")
