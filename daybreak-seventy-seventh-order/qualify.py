import pathlib,subprocess,sys,tempfile,shutil
b=str(pathlib.Path(sys.argv[1]).resolve());archive=pathlib.Path(sys.argv[2]).resolve()
def run(cmd,d,j,c,*args,code=0):
 p=subprocess.run([b,cmd,str(d),str(j),str(c),str(archive),*args],capture_output=True,text=True)
 assert (p.returncode==code if code>=0 else p.returncode!=0),(cmd,p.returncode,p.stderr)
 return p.stdout
def snap(*dirs):
 return [(str(f),f.read_bytes()) for d in dirs if d.exists() for f in sorted(d.iterdir())]
with tempfile.TemporaryDirectory() as root:
 root=pathlib.Path(root)
 for name in ("consumed.txt","successor.txt","highwater.txt","complete.txt"):
  for stage in ("opened","written","synced","linked","unlinked","directory-synced"):
   base=root/(name+"-"+stage);base.mkdir();d=base/"r";j=base/"w";c=base/"c";c.mkdir()
   run("initialize",d,j,c,name+"-"+stage,code=91)
   if name=="consumed.txt" and stage in ("opened","written","synced"):
    run("reconcile",d,j,c,code=-1)
    assert not (c/"consumed.txt").exists() and not d.exists() and not j.exists()
    out=run("initialize",d,j,c)
   else:
    receipt=(c/"consumed.txt").read_bytes()
    out=run("reconcile",d,j,c)
    assert (c/"consumed.txt").read_bytes()==receipt
   before=snap(d,j,c)
   assert run("verify",d,j,c)==out and run("reconcile",d,j,c)==out
   run("initialize",d,j,c,code=-1);assert snap(d,j,c)==before
   shutil.rmtree(d);shutil.rmtree(j)
   before=snap(c);run("reconcile",d,j,c,code=-1);assert snap(c)==before and not d.exists() and not j.exists()
 print("PASS 24 internal interruptions: 3 unpublished consumption retries, 21 retained-consumption recoveries, 24 idempotent readbacks, 24 repeat enrollment denials, 24 completed-history deletion denials")
with tempfile.TemporaryDirectory() as root:
 root=pathlib.Path(root)
 for name,domain in (("consumed.txt","c"),("successor.txt","r"),("highwater.txt","w"),("complete.txt","c")):
  for stage in ("written","linked"):
   base=root/(name+"-"+stage);base.mkdir();d=base/"r";j=base/"w";c=base/"c";c.mkdir()
   run("initialize",d,j,c,name+"-"+stage,code=91)
   p=base/domain/(name+".pending");raw=p.read_bytes()
   # Detach hard-linked staging before corruption, preserving the published record.
   p.unlink();p.write_bytes(bytes([raw[0]^1])+raw[1:])
   before=snap(d,j,c);run("reconcile",d,j,c,code=-1);assert snap(d,j,c)==before
 print("PASS eight conflicting staging denials and eight unchanged inventories")

with tempfile.TemporaryDirectory() as root:
 root=pathlib.Path(root)
 for name,domain in (("consumed.txt","c"),("successor.txt","r"),("highwater.txt","w"),("complete.txt","c")):
  base=root/name;base.mkdir();d=base/"r";j=base/"w";c=base/"c";c.mkdir()
  run("initialize",d,j,c,name+"-linked",code=91)
  p=base/domain/(name+".pending");raw=p.read_bytes()
  p.unlink();p.write_bytes(raw[:-1])
  before=snap(d,j,c);run("reconcile",d,j,c,code=-1);assert snap(d,j,c)==before
  p.write_bytes(raw);run("reconcile",d,j,c)
 print("PASS four published proper-prefix denials, unchanged inventories and canonical recoveries")

with tempfile.TemporaryDirectory() as root:
 root=pathlib.Path(root)
 records=[("c","consumed.txt"),("r","successor.txt"),("w","highwater.txt"),("c","complete.txt")]
 for a in range(4):
  for k in range(a+1,4):
   base=root/f"{a}-{k}";base.mkdir();d=base/"r";j=base/"w";c=base/"c";c.mkdir()
   domain,name=records[k]
   run("initialize",d,j,c,name+"-written",code=91)
   pred_domain,pred_name=records[a]
   (base/pred_domain/pred_name).unlink()
   assert (base/domain/(name+".pending")).exists()
   before=snap(d,j,c)
   run("reconcile",d,j,c,code=-1);assert snap(d,j,c)==before
 print("PASS six missing ancestry denials and six unchanged inventories")

with tempfile.TemporaryDirectory() as root:
 root=pathlib.Path(root)
 records=[("c","consumed.txt"),("r","successor.txt"),("w","highwater.txt"),("c","complete.txt")]
 for a in range(4):
  for k in range(a+1,4):
   for side in (a,k):
    base=root/f"{a}-{k}-{side}";base.mkdir();d=base/"r";j=base/"w";c=base/"c";c.mkdir()
    domain,name=records[k]
    run("initialize",d,j,c,name+"-written",code=91)
    domain,name=records[side]
    p=base/domain/(name if side==a else name+".pending")
    raw=p.read_bytes();p.write_bytes(bytes([raw[0]^1])+raw[1:])
    before=snap(d,j,c);run("reconcile",d,j,c,code=-1);assert snap(d,j,c)==before
 print("PASS twelve paired bit corruption denials and unchanged inventories")

with tempfile.TemporaryDirectory() as root:
 root=pathlib.Path(root)
 records=[("c","consumed.txt"),("r","successor.txt"),("w","highwater.txt"),("c","complete.txt")]
 for a in range(4):
  for k in range(a+1,4):
   for z in range(k+1,4):
    base=root/f"{a}-{k}-{z}";base.mkdir();d=base/"r";j=base/"w";c=base/"c";c.mkdir()
    domain,name=records[z]
    run("initialize",d,j,c,name+"-written",code=91)
    for side in (a,k):
     domain,name=records[side]
     (base/domain/name).unlink()
    before=snap(d,j,c)
    run("reconcile",d,j,c,code=-1);assert snap(d,j,c)==before
 print("PASS four triadic double-ancestry deletion denials and unchanged inventories")
