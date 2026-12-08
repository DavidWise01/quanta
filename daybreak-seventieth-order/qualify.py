import pathlib,subprocess,sys,tempfile,shutil
b=str(pathlib.Path(sys.argv[1]).resolve())
external=pathlib.Path(sys.argv[2]).resolve()
def run(cmd,d,j,p=external,ok=True):
 r=subprocess.run([b,cmd,str(d),str(j),str(p)],capture_output=True,text=True)
 assert (r.returncode==0)==ok,(cmd,r.returncode,r.stderr)
 return r.stdout
def snapshot(d,j):
 return [(str(x),x.read_bytes()) for z in (d,j) for x in sorted(z.iterdir())]
with tempfile.TemporaryDirectory() as root:
 root=pathlib.Path(root);d=root/"registry";j=root/"witness"
 run("initialize",d,j);out=run("verify",d,j)
 before=snapshot(d,j)
 assert run("verify",d,j)==out
 run("initialize",d,j,ok=False);assert snapshot(d,j)==before
 for base,name in [(d,"successor.txt"),(j,"parent.txt"),(j,"highwater.txt")]:
  f=base/name;raw=f.read_bytes()
  for bad in (None,b"stale",raw[:-1]):
   if bad is None:f.unlink()
   else:f.write_bytes(bad)
   corrupt=snapshot(d,j)
   run("verify",d,j,ok=False);assert snapshot(d,j)==corrupt
   f.write_bytes(raw)
 bad=root/"foreign.txt";bad.write_bytes(external.read_bytes().replace(b"success",b"failure"))
 run("verify",d,j,bad,False)
 run("verify",d,j,root/"absent.txt",False)
 # Coordinated truncation of all retained evidence with the external source preserved.
 for f in (d/"successor.txt",j/"parent.txt",j/"highwater.txt"):f.unlink()
 corrupt=snapshot(d,j)
 run("verify",d,j,ok=False);assert snapshot(d,j)==corrupt
 run("initialize",d,j,ok=False)
 assert snapshot(d,j)==corrupt
 print("PASS nine missing/substituted/truncated record denials; two external-source denials; coordinated truncation and repeat initialization denied")
