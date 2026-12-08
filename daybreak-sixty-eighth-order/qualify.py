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

with tempfile.TemporaryDirectory() as root:
 for kind,basekind,name in [('prepare','w','prepare-3.txt'),('record','r','record-3.txt'),('pin','w','pin-3.txt')]:
  for published in (False,True):
   d=pathlib.Path(root)/f'{kind}-{published}-r';j=d.with_name(d.name+'-w')
   run('initialize',d,j)
   run('admit',d,j,kind+('-linked' if published else '-written'),code=91)
   base=d if basekind=='r' else j
   staged=base/(name+'.pending');raw=staged.read_bytes()
   bad=bytes([raw[0]^1])+raw[1:]
   if published:
    staged.unlink()
   staged.write_bytes(bad)
   before=[(str(x),x.read_bytes()) for z in (d,j) for x in sorted(z.iterdir())]
   run('reconcile',d,j,code=-1)
   assert before==[(str(x),x.read_bytes()) for z in (d,j) for x in sorted(z.iterdir())]
   staged.write_bytes(raw if published else raw[:len(raw)//2])
   out=run('reconcile',d,j)
   if kind=='prepare' and not published:
    assert out.startswith('2|')
    out=run('admit',d,j)
   assert out.startswith('3|')
 print('PASS six conflicting staging denials, six unchanged inventories, six canonical recoveries')

with tempfile.TemporaryDirectory() as root:
 for kind,name,basekind in [('registry','record-3.txt','r'),('highwater','pin-3.txt','w')]:
  d=pathlib.Path(root)/f'{kind}-r';j=d.with_name(d.name+'-w')
  run('initialize',d,j)
  base=d if basekind=='r' else j
  staged=base/(name+'.pending');staged.write_bytes(b'')
  before=[(str(x),x.read_bytes()) for z in (d,j) for x in sorted(z.iterdir())]
  run('reconcile',d,j,code=-1)
  assert before==[(str(x),x.read_bytes()) for z in (d,j) for x in sorted(z.iterdir())]
 print('PASS two out-of-order empty staging denials and unchanged inventories')

with tempfile.TemporaryDirectory() as root:
 # Pairwise temporal order: downstream staging without its predecessor is denied.
 for first,second in [('prepare','record'),('record','pin'),('prepare','pin')]:
  d=pathlib.Path(root)/f'{first}-{second}-r';j=d.with_name(d.name+'-w')
  run('initialize',d,j)
  if first=='prepare':
   run('admit',d,j,'prepare-linked',code=91)
  elif first=='record':
   run('admit',d,j,'prepare-directory-synced',code=91)
   run('reconcile',d,j)
   run('admit',d,j,'record-linked',code=91)
  else:
   run('admit',d,j,'prepare-directory-synced',code=91)
   run('reconcile',d,j)
   run('admit',d,j,'record-directory-synced',code=91)
  before=[(str(x),x.read_bytes()) for z in (d,j) for x in sorted(z.iterdir())]
  # Remove required predecessor to model an orphaned downstream fragment.
  if second=='record':
   (j/'prepare-3.txt').unlink()
  elif second=='pin':
   (d/'record-3.txt').unlink()
  run('reconcile',d,j,code=-1)
 print('PASS three ordered paired filesystem denial scenarios')
