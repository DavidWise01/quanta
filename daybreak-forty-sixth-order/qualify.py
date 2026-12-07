import subprocess,tempfile,pathlib,sys,hashlib
bin=str(pathlib.Path(sys.argv[1]).resolve())
def raw(*a,ok=True):
 r=subprocess.run([bin,*map(str,a)],capture_output=True,text=True)
 assert (r.returncode==0)==ok,(a,r.returncode,r.stderr)
 return r
def run(*a,ok=True):
 if a[0]=='admit':
  n,p=read(a[1])
  return raw(*a[:4],n,p,*a[4:],ok=ok)
 return raw(*a,ok=ok)
def read(d):
 n,p=run('read',d).stdout.strip().split('|')
 return int(n),p
def evidence(i):return hashlib.sha256(str(i).encode()).hexdigest()
with tempfile.TemporaryDirectory() as root:
 for stage in ['opened','written','synced','linked','unlinked','directory-synced']:
  d=pathlib.Path(root)/stage
  n,p=read(d)
  assert n==2
  before=[(d/f'record-{i}.txt').read_bytes() for i in [1,2]]
  r=run('admit',d,p,evidence(1),stage,ok=False)
  assert r.returncode==91
  n,q=read(d)
  assert n==(3 if stage in ['linked','unlinked','directory-synced'] else 2)
  if n==2:run('admit',d,q,evidence(1))
  n,q=read(d);assert n==3
  run('admit',d,q,evidence(1),ok=False)
  run('admit',d,p,evidence(2),ok=False)
  assert before==[(d/f'record-{i}.txt').read_bytes() for i in [1,2]]
 d=pathlib.Path(root)/'race'
 n,p=read(d)
 a=subprocess.Popen([bin,'admit',str(d),p,evidence(1),str(n),p],stdout=subprocess.PIPE,stderr=subprocess.PIPE)
 b=subprocess.Popen([bin,'admit',str(d),p,evidence(2),str(n),p],stdout=subprocess.PIPE,stderr=subprocess.PIPE)
 a.communicate();b.communicate()
 assert sorted([a.returncode==0,b.returncode==0])==[False,True]
 assert read(d)[0]==3
 d=pathlib.Path(root)/'gap';n,p=read(d)
 (d/'record-4.txt').write_text('foreign')
 run('read',d,ok=False)
 d=pathlib.Path(root)/'conflict';n,p=read(d)
 (d/'record-2.tmp').write_text('foreign')
 run('read',d,ok=False)
 print('PASS six interruption stages, six duplicates, six stale predecessors, concurrent writers, gap and staging conflict')

with tempfile.TemporaryDirectory() as root:
 d=pathlib.Path(root)/'capacity'
 n,p=read(d)
 assert n==2
 pins={2:p}
 for i in range(3,1025):
  p=run('admit',d,p,evidence(i)).stdout.strip()
  pins[i]=p
 assert read(d)==(1024,p)
 before=[(d/f'record-{i}.txt').read_bytes() for i in range(1,1025)]
 run('admit',d,p,evidence(1025),ok=False)
 assert before==[(d/f'record-{i}.txt').read_bytes() for i in range(1,1025)]
 for i in range(2,1025):run('verify',d,i,pins[i])
 run('verify',d,1024,'f'*64,ok=False)
 run('verify',d,1025,p,ok=False)
 # Remove one suffix record at a time in this disposable test fixture.
 for i in range(1024,2,-1):
  (d/f'record-{i}.txt').unlink()
  run('verify',d,1024,p,ok=False)
 assert read(d)==(2,pins[2])
 print('PASS 1022 admissions, 1023 historical pins, 1022 rollback states, overflow and two invalid pins')

with tempfile.TemporaryDirectory() as root:
 d=pathlib.Path(root)/'atomic'
 n,p=read(d)
 q=raw('admit',d,p,evidence(1),n,p).stdout.strip()
 assert read(d)==(3,q)
 before={x.name:x.read_bytes() for x in d.iterdir() if x.is_file()}
 raw('admit',d,q,evidence(2),3,'f'*64,ok=False)
 raw('admit',d,q,evidence(2),4,q,ok=False)
 raw('admit',d,q,evidence(2),1,p,ok=False)
 assert before=={x.name:x.read_bytes() for x in d.iterdir() if x.is_file()}
 (d/'record-3.txt').unlink()
 before={x.name:x.read_bytes() for x in d.iterdir() if x.is_file()}
 raw('admit',d,p,evidence(2),3,q,ok=False)
 assert before=={x.name:x.read_bytes() for x in d.iterdir() if x.is_file()}
 assert read(d)==(2,p)
 print('PASS atomic highwater admission, three invalid anchors, rollback write denial and unchanged registry')
