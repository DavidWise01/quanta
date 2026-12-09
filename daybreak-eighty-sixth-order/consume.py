import pathlib,subprocess,sys,hashlib,json,os,zipfile,fcntl,tempfile,shutil
H=lambda b:hashlib.sha256(b).hexdigest()
P="80aa0a70092ffec836d0f0f488c60cdbbe3d28d7a099f8464702e38c9c948e96"
PRIOR="959a70cd538e482eaebd95c738c718a971b4448e104268eb91f60a2c1f456738"
LAST="6c879be5c5ab110f6ba496cbb494000b85d97d35e183f0b8a27a5c31da8a0cca"
D="cdd7b4da1c96f0dfb5463724b43862e64d41ff15d979895d241e63ad5d1a7fe7"
PREV="c1f306069e17957cea6b28ef6b56407da049c2fca9ee8ce2a37a05911cbd9090"
MID="3c8070010d37595a1926543132d96d70f8b7a8079f4aa571d43f9be13a66327c"
ORIGIN="0f9ff1b7f2b773e31bbca891e5984590d20878f3554f59c34a6c812ff5a59d32"
T=[6039834304,22412879104,22412879104,17139391104]
old={(t,s,e) for t,n in enumerate(T) for s,e in [(0,1000000),(1000000,11000000),(11000000,111000000),(111000000,211000000),(211000000,311000000),(311000000,411000000),(411000000,511000000),(511000000,611000000),(n//2,n//2+1000000),(n-1000000,n)]}
new=[(t,611000000,711000000) for t in range(4)]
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
  require(report["schema"]=="DB93-coverage-v1" and report["archive"]==D and report["parent_archive"]==PRIOR and report["executed"]==2452000000 and report["new"]==400000000 and report["target"]==sum(T) and report["remaining"]==sum(T)-2452000000 and report["full_coverage"] is False)
  inv=old-{(t,s,e) for t in range(4) for s,e in [(111000000,211000000),(211000000,311000000),(311000000,411000000),(411000000,511000000),(511000000,611000000)]}
  prev=ORIGIN;history=[]
  parents=[ORIGIN,MID,PREV,LAST,PRIOR]
  for k in range(21):
   raw=checkpoint(inv,prev,parents[max(0,(k-1)//4)]);require(z.read(f"highwater/{k:02}.json")==raw);history.append(raw);prev=H(raw)
   if k<20:inv.add((k%4,111000000+(k//4)*100000000,211000000+(k//4)*100000000))
  require(inv==old and report["highwater"]==prev)
  files={n.removeprefix("ledger/"):z.read(n) for n in names if n.startswith("ledger/") and n.endswith(".txt")}
  require(set(files)=={name(r) for r in old})
  seen=set()
  for row in report["ranges"]:
   r=tuple(row[k] for k in ("triad","start","end"))
   require(r in old and r not in seen and row["count"]==r[2]-r[1] and files[name(r)]==canonical(r) and row["receipt_sha256"]==H(files[name(r)]));seen.add(r)
  require(seen==old)
 return files,history
REGISTRY=[
 (88,16236707933,ORIGIN,452000000,20,0),
 (89,16243616285,MID,852000000,24,5),
 (90,16288290329,PREV,1252000000,28,9),
 (91,16299477819,LAST,1652000000,32,13),
 (92,16315993425,PRIOR,2052000000,36,17),
 (93,16330565230,P,2452000000,40,21)]
def registry():
 records=[];parent="464c83c7c620894a750458e43d7d157fea7caf3485b74069ab486fa83974cb81";prior=D
 for phase,artifact,digest,count,receipts,depth in REGISTRY:
  row={"phase":phase,"artifact":artifact,"digest":digest,"parent_archive":parent,"count":count,"receipts":receipts,"depth":depth,"prior_registry":prior}
  records.append(row);parent=digest;prior=H(encode(row))
 return records
def validate_registry(raw):
 require(raw==encode(registry()))
 return json.loads(raw)
def retained_registry(external):
 require(H(external.read_bytes())==P)
 with zipfile.ZipFile(external) as z:
  original=z.read("registry.json")
 require(original==encode(registry()[:-1]))
 return original
def registry_material(external):
 original=retained_registry(external)
 prefix=b"".join(encode(row) for row in json.loads(original))
 successor=prefix+encode(registry()[-1])
 require(successor==b"".join(encode(row) for row in registry()))
 return original,prefix,successor
def registry_readback(root,external):
 original,prefix,successor=registry_material(external)
 for name,expected in [("registry-original.json",original),("registry-prefix.jsonl",prefix),("registry.jsonl",successor),("registry.json",encode(registry()))]:
  f=root/name;require(f.is_file() and not f.is_symlink() and f.read_bytes()==expected)
 require((root/"registry.jsonl").read_bytes().startswith((root/"registry-prefix.jsonl").read_bytes()))
 require(not any(root.glob("registry*.pending")))
 return H(successor)
def registry_publish(root,external):
 original,prefix,successor=registry_material(external)
 publish(root/"registry-original.json",original)
 publish(root/"registry-prefix.jsonl",prefix)
 publish(root/"registry.jsonl",successor)
 publish(root/"registry.json",encode(registry()))
 return registry_readback(root,external)
def registry_process(root,external,ok):
 proc=subprocess.run([sys.executable,__file__,"verify-registry",str(root),str(external)],capture_output=True)
 require((proc.returncode==0)==ok)
def ancestry(paths,files,history,raw):
 rows=validate_registry(raw);require(len(paths)==len(rows))
 for path,row in zip(paths,rows):
  require(H(path.read_bytes())==row["digest"])
  with zipfile.ZipFile(path) as z:
   names=z.namelist();require(len(names)==len(set(names)))
   report=json.loads(z.read("coverage.json"))
   count=row["count"];depth=row["depth"]
   require(report["schema"]==f'DB{row["phase"]}-coverage-v1' and report["archive"]==D and report["parent_archive"]==row["parent_archive"] and report["executed"]==count and report["target"]==sum(T) and report["remaining"]==sum(T)-count and report["full_coverage"] is False)
   seen=set();prefix="ledger/" if depth else ""
   for item in report["ranges"]:
    r=tuple(item[k] for k in ("triad","start","end"))
    require(r in old and r not in seen and item["count"]==r[2]-r[1] and z.read(prefix+name(r))==files[name(r)] and item["receipt_sha256"]==H(files[name(r)]));seen.add(r)
   require(len(seen)==row["receipts"] and sum(e-s for t,s,e in seen)==count and set(n for n in names if n.endswith(".txt"))=={prefix+name(r) for r in seen})
   for i in range(depth):require(z.read(f"highwater/{i:02}.json")==history[i])
   if depth:require(report["highwater"]==H(history[depth-1]))
def syncdir(p):
 fd=os.open(p,os.O_RDONLY);os.fsync(fd);os.close(fd)
def publish(p,data):
 tmp=p.with_name(p.name+".pending")
 with tmp.open("xb") as f:f.write(data);f.flush();os.fsync(f.fileno())
 os.link(tmp,p);tmp.unlink();syncdir(p.parent)
def load(l,j,external):
 files,history=anchor(external)
 require(l.is_dir() and j.is_dir() and not l.is_symlink() and not j.is_symlink())
 entries=sorted(j.iterdir());require(21<=len(entries)<=25)
 inv=set(old);prev=H(history[-1])
 for i,f in enumerate(entries):
  require(f.name==f"{i:02}.json" and f.is_file() and not f.is_symlink())
  if i<21:raw=history[i]
  else:
   inv.add(new[i-21]);raw=checkpoint(inv,prev,P);prev=H(raw)
  require(f.read_bytes()==raw)
 require({f.name for f in l.iterdir()}=={name(r) for r in inv})
 for r in inv:
  f=l/name(r);require(f.is_file() and not f.is_symlink() and f.read_bytes()==canonical(r))
 return inv,len(entries)-21,prev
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
 if sys.argv[1]=="verify-registry":
  print(registry_readback(pathlib.Path(sys.argv[2]),pathlib.Path(sys.argv[3])));return
 if sys.argv[1]=="verify":
  inv,k,prev=load(*map(pathlib.Path,sys.argv[2:5]));print(k,sum(e-s for t,s,e in inv),prev);return
 b=str(pathlib.Path(sys.argv[2]).resolve());p=pathlib.Path(sys.argv[3]).resolve();d=pathlib.Path(sys.argv[4]).resolve();root=pathlib.Path(sys.argv[5]).resolve()
 require(H(d.read_bytes())==D)
 paths=list(map(pathlib.Path,sys.argv[6:]))+[p]
 files,history=anchor(p);registry_bytes=encode(registry());ancestry(paths,files,history,registry_bytes)
 retained_registry(p)
 for i in range(6):
  deny(lambda:ancestry(paths[:i]+paths[i+1:],files,history,registry_bytes))
  rows=registry();rows[i]["artifact"]+=1;deny(lambda:validate_registry(encode(rows)))
  rows=registry();rows[i]["digest"]=D;deny(lambda:validate_registry(encode(rows)))
  rows=registry();rows[i]["parent_archive"]=D;deny(lambda:validate_registry(encode(rows)))
 for i in range(5):
  bad=list(paths);bad[i],bad[i+1]=bad[i+1],bad[i];deny(lambda:ancestry(bad,files,history,registry_bytes))
  bad=list(paths);bad[i]=p;deny(lambda:ancestry(bad,files,history,registry_bytes))
 for bad in (registry_bytes[:-1],registry_bytes+b" ",encode(registry()[:-1]),encode(registry()+registry()[-1:])):
  deny(lambda:validate_registry(bad))
 with tempfile.TemporaryDirectory() as tmp:
  base=pathlib.Path(tmp);l=base/"ledger";j=base/"highwater";setup(l,j,p)
  reg=base/"registry";reg.mkdir();registry_publish(reg,p);registry_process(reg,p,True)
  original,prefix,successor=registry_material(p)
  for file in sorted(reg.iterdir()):
   authentic=file.read_bytes()
   for bad in (None,authentic[:-1],b"foreign"):
    if bad is None:file.unlink()
    else:file.write_bytes(bad)
    registry_process(reg,p,False);file.write_bytes(authentic)
  target=reg/"registry.jsonl";target.write_bytes(prefix);registry_process(reg,p,False);target.write_bytes(successor)
  pending=reg/"registry.jsonl.pending";pending.write_bytes(b"");registry_process(reg,p,False);pending.unlink()
  registry_process(reg,p,True)
  verify_process(l,j,p,True)
  for k in range(4):
   for r in old:
    if r[1]==511000000 and r[0]>=k:(l/name(r)).unlink(missing_ok=True)
   for i in range(k+17,21):(j/f"{i:02}.json").unlink(missing_ok=True)
   verify_process(l,j,p,False)
   shutil.rmtree(l);shutil.rmtree(j);setup(l,j,p)
  for r in old:
   deny(lambda:admit(l,j,p,r))
  for r in old:
   f=l/name(r);receipt_bytes=f.read_bytes()
   for bad in (None,receipt_bytes[:-1],b"foreign"):
    if bad is None:f.unlink()
    else:f.write_bytes(bad)
    verify_process(l,j,p,False);f.write_bytes(receipt_bytes)
  require(validate_registry(registry_bytes)==registry())
  deny(lambda:validate_registry(receipt_bytes))
  publish(base/"registry.json",registry_bytes)
  require((base/"registry.json").read_bytes()==registry_bytes)
  require(validate_registry((base/"registry.json").read_bytes())==registry())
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
   inv.add(r);publish(j/f"{k+21:02}.json",checkpoint(inv,prev,P))
   verify_process(l,j,p,True);deny(lambda:admit(l,j,p,r))
  inv,k,prev=load(l,j,p);require(k==4 and inv==old|set(new))
  count=sum(e-s for t,s,e in inv);require(count==2852000000)
  report={"schema":"DB94-coverage-v1","archive":D,"parent_archive":P,"target":sum(T),"executed":count,"new":400000000,"remaining":sum(T)-count,"full_coverage":False,"highwater":prev,"ranges":[{"triad":t,"start":s,"end":e,"count":e-s,"receipt_sha256":H((l/name((t,s,e))).read_bytes())} for t,s,e in sorted(inv)]}
  publish(root/"coverage.json",encode(report))
  require(validate_registry(registry_bytes)==registry())
  registry_publish(root,p)
  registry_process(root,p,True)
  require(validate_registry((root/"registry.json").read_bytes())==registry())
 print("PASS durable registry succession, 40 original receipts, 21 historical checkpoints, 38 registry sequence denials, 14 cross-process registry denials, 400000000 new assertions, 2852000000 cumulative")
if __name__=="__main__":main()
