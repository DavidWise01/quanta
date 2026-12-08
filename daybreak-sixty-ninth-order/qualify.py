import pathlib,subprocess,sys,tempfile
b=str(pathlib.Path(sys.argv[1]).resolve())
def run(cmd,d,ok=True):
 p=subprocess.run([b,cmd,str(d)],capture_output=True,text=True)
 assert (p.returncode==0)==ok,(cmd,p.returncode,p.stderr)
 return p.stdout
with tempfile.TemporaryDirectory() as root:
 d=pathlib.Path(root)/"registry"
 assert "PASS" in run("retain",d)
 before={p.name:p.read_bytes() for p in d.iterdir() if p.is_file()}
 assert "PASS" in run("retain",d)
 assert before=={p.name:p.read_bytes() for p in d.iterdir() if p.is_file()}
 assert "PASS" in run("verify",d)
 (d/"witness.txt").write_text("substituted")
 run("verify",d,False)
 (d/"witness.txt").write_bytes(before["witness.txt"])
 (d/"predecessor.txt").write_text("stale")
 run("verify",d,False)
 assert (d/"successor.txt").read_bytes()==before["successor.txt"]
 print("PASS retained cross-pair readback, idempotent retry, witness substitution denial and stale ancestry denial")

with tempfile.TemporaryDirectory() as root:
 d=pathlib.Path(root)/"registry"
 run("retain",d)
 for name in ("predecessor.txt","witness.txt","successor.txt"):
  p=d/name;raw=p.read_bytes()
  for bad in (b"\xb7"+raw[1:],raw+b"\xff"):
   p.write_bytes(bad)
   before={x.name:x.read_bytes() for x in d.iterdir() if x.is_file()}
   run("verify",d,False)
   assert before=={x.name:x.read_bytes() for x in d.iterdir() if x.is_file()}
  p.write_bytes(raw)
 assert "PASS" in run("verify",d)
 print("PASS six malformed UTF-8 filesystem denials and unchanged inventories")
