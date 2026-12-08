import pathlib,subprocess,sys,tempfile,shutil
b=str(pathlib.Path(sys.argv[1]).resolve())
archive=pathlib.Path(sys.argv[2]).resolve()
def run(cmd,d,j,c,*args,code=0):
 p=subprocess.run([b,cmd,str(d),str(j),str(c),str(archive),*args],capture_output=True,text=True)
 assert (p.returncode==code if code>=0 else p.returncode!=0),(cmd,p.returncode,p.stderr)
 return p.stdout
def snap(*dirs):
 return [(str(f),f.read_bytes()) for d in dirs if d.exists() for f in sorted(d.iterdir())]
with tempfile.TemporaryDirectory() as root:
 root=pathlib.Path(root)
 for stop in ("consumed","registry-created","registry-published","witness-created","witness-published","completion-published"):
  base=root/stop;base.mkdir();d=base/"registry";j=base/"witness";c=base/"consumption";c.mkdir()
  run("initialize",d,j,c,stop,code=91)
  original=(c/"consumed.txt").read_bytes()
  before=snap(d,j,c)
  run("initialize",d,j,c,code=-1);assert snap(d,j,c)==before
  out=run("reconcile",d,j,c);assert "PASS" in out
  assert (c/"consumed.txt").read_bytes()==original
  before=snap(d,j,c)
  assert run("verify",d,j,c)==out and run("reconcile",d,j,c)==out
  assert snap(d,j,c)==before
  shutil.rmtree(d);shutil.rmtree(j)
  before=snap(c)
  run("reconcile",d,j,c,code=-1);run("initialize",d,j,c,code=-1)
  assert not d.exists() and not j.exists() and snap(c)==before
 print("PASS six interruption recoveries, six original receipt comparisons, six repeat enrollment denials, six idempotent reconciliations, twelve completed-history deletion denials")
with tempfile.TemporaryDirectory() as root:
 root=pathlib.Path(root);d=root/"r";j=root/"w";c=root/"c";c.mkdir()
 run("reconcile",d,j,c,code=-1)
 run("initialize",d,j,c,"witness-published",code=91)
 for base,name in [(c,"consumed.txt"),(d,"successor.txt"),(j,"highwater.txt")]:
  f=base/name;raw=f.read_bytes()
  f.write_bytes(raw+b"x");before=snap(d,j,c)
  run("reconcile",d,j,c,code=-1);assert snap(d,j,c)==before
  f.write_bytes(raw)
 (c/"complete.txt.pending").write_bytes(b"");before=snap(d,j,c)
 run("reconcile",d,j,c,code=-1);assert snap(d,j,c)==before
 print("PASS missing original, three conflicting records and interrupted completion staging denied")
