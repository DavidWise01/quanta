import pathlib,tempfile,subprocess,sys,fcntl
b=str(pathlib.Path(sys.argv[1]).resolve())
def run(cmd,d,j,*args,code=0):
 p=subprocess.run([b,cmd,str(d),str(j),*args],capture_output=True,text=True)
 assert (p.returncode==code if code>=0 else p.returncode!=0),(cmd,p.returncode,p.stderr)
 return p.stdout.strip()
def snap(d,j):
 return [(str(x.relative_to(base)),x.read_bytes()) for base in (d,j) for x in sorted(base.glob("*.txt"))]
with tempfile.TemporaryDirectory() as root:
 for kind in ("prepare","record","pin"):
  for stage in ("opened","written","synced","linked","unlinked","directory-synced"):
   d=pathlib.Path(root)/f"{kind}-{stage}-r";j=d.with_name(d.name+"-w")
   run("initialize",d,j)
   run("admit",d,j,f"{kind}-{stage}",code=91)
   out=run("reconcile",d,j)
   if kind=="prepare" and stage in ("opened","written","synced"):
    assert out.startswith("2|")
    out=run("admit",d,j)
   assert out.startswith("3|")
   before=snap(d,j)
   assert run("reconcile",d,j)==out
   run("admit",d,j,code=-1)
   assert snap(d,j)==before
 print("PASS 18 interruption boundaries and 18 duplicate denials")
with tempfile.TemporaryDirectory() as root:
 d=pathlib.Path(root)/"r";j=pathlib.Path(root)/"w"
 run("initialize",d,j)
 for base in (d,j):
  with open(base/"writer.lock","rb+") as f:
   fcntl.flock(f,fcntl.LOCK_EX|fcntl.LOCK_NB)
   run("admit",d,j,code=-1)
 assert run("verify",d,j).startswith("2|")
 run("admit",d,j)
 (d/"record-3.txt").unlink()
 run("reconcile",d,j,code=-1)
 assert not (d/"record-3.txt").exists()
 print("PASS two lock denials and rollback denial")
