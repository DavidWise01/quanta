import pathlib,subprocess,sys,tempfile,shutil,fcntl
b=str(pathlib.Path(sys.argv[1]).resolve())
archive=pathlib.Path(sys.argv[2]).resolve()
def run(cmd,d,j,c,a=archive,ok=True):
 p=subprocess.run([b,cmd,str(d),str(j),str(c),str(a)],capture_output=True,text=True)
 assert (p.returncode==0)==ok,(cmd,p.returncode,p.stderr)
 return p.stdout
def snap(*dirs):
 return [(str(f),f.read_bytes()) for d in dirs if d.exists() for f in sorted(d.iterdir())]
with tempfile.TemporaryDirectory() as root:
 root=pathlib.Path(root);d=root/"registry";j=root/"witness";c=root/"consumption";c.mkdir()
 bad=root/"bad.zip";bad.write_bytes(archive.read_bytes()+b"x")
 run("initialize",d,j,c,bad,False)
 assert not d.exists() and not j.exists() and not list(c.iterdir())
 out=run("initialize",d,j,c)
 assert run("verify",d,j,c)==out
 before=snap(d,j,c)
 run("initialize",d,j,c,ok=False);assert snap(d,j,c)==before
 with open(c/"writer.lock","rb+") as f:
  fcntl.flock(f,fcntl.LOCK_EX|fcntl.LOCK_NB)
  run("verify",d,j,c,ok=False)
 assert snap(d,j,c)==before
 for base,name in [(d,"successor.txt"),(j,"highwater.txt"),(c,"consumed.txt")]:
  f=base/name;raw=f.read_bytes()
  for altered in (None,raw[:-1],b"foreign"):
   if altered is None:f.unlink()
   else:f.write_bytes(altered)
   corrupt=snap(d,j,c);run("verify",d,j,c,ok=False);assert snap(d,j,c)==corrupt
   f.write_bytes(raw)
 shutil.rmtree(d);shutil.rmtree(j)
 retained=snap(c)
 run("verify",d,j,c,ok=False)
 run("initialize",d,j,c,ok=False)
 assert not d.exists() and not j.exists() and snap(c)==retained
 print("PASS archive substitution, repeated enrollment, contention, nine retained-record denials, coordinated deletion and replay denial")
with tempfile.TemporaryDirectory() as root:
 root=pathlib.Path(root);d=root/"registry";j=root/"witness";c=root/"consumption";c.mkdir()
 (c/"consumed.txt.pending").write_bytes(b"")
 run("initialize",d,j,c,ok=False)
 assert not d.exists() and not j.exists()
 print("PASS interrupted consumption fails closed")
