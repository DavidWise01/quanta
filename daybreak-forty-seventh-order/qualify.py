import subprocess,tempfile,pathlib,sys,hashlib
binary=str(pathlib.Path(sys.argv[1]).resolve())
def run(*a,ok=True):
 r=subprocess.run([binary,*map(str,a)],capture_output=True,text=True)
 assert (r.returncode==0)==ok,(a,r.stderr)
 return r.stdout.strip()
def evidence(i):return hashlib.sha256(str(i).encode()).hexdigest()
def read(d):
 n,p=run('read',d).split('|');return int(n),p
def snap(d):return {x.name:x.read_bytes() for x in d.iterdir() if x.is_file()}
with tempfile.TemporaryDirectory() as root:
 d=pathlib.Path(root)/'registry';j=pathlib.Path(root)/'witness'
 n,p=read(d);run('enroll',d,j)
 pins={2:p}
 for i in range(3,1025):
  p=run('guarded',d,j,p,evidence(i),i-1,p)
  pins[i]=p
 assert read(d)==(1024,p)
 assert len(list(j.glob('pin-*.txt')))==1023
 before=(snap(d),snap(j))
 run('guarded',d,j,p,evidence(1025),1024,p,ok=False)
 assert before==(snap(d),snap(j))
 # Every lower caller anchor must be denied at the retained boundary.
 for i in range(2,1024):
  run('guarded',d,j,p,evidence(1025),i,pins[i],ok=False)
 assert before==(snap(d),snap(j))
 # Roll back the registry while leaving the separate journal intact.
 for i in range(1024,2,-1):
  (d/f'record-{i}.txt').unlink()
  run('guarded',d,j,pins[i-1],evidence(1025),i-1,pins[i-1],ok=False)
 assert snap(j)==before[1]
 print('PASS full capacity, 1022 lower anchors, 1022 registry rollbacks and overflow')
with tempfile.TemporaryDirectory() as root:
 d=pathlib.Path(root)/'registry';j=pathlib.Path(root)/'witness'
 n,p=read(d)
 run('guarded',d,j,p,evidence(3),2,p,ok=False)
 run('enroll',d,j)
 q=run('guarded',d,j,p,evidence(3),2,p)
 before=(snap(d),snap(j))
 run('guarded',d,j,q,evidence(4),2,p,ok=False)
 run('guarded',d,j,q,evidence(4),3,'f'*64,ok=False)
 run('guarded',d,j,q,evidence(3),3,q,ok=False)
 run('guarded',d,d,q,evidence(4),3,q,ok=False)
 run('enroll',d,j,ok=False)
 assert before==(snap(d),snap(j))
 (j/'pin-2.txt').write_text('corrupt')
 run('guarded',d,j,q,evidence(4),3,q,ok=False)
 assert snap(d)==before[0]
 print('PASS nonenrollment, lower anchor with spare capacity, substituted pin, duplicate, same-directory denial, reenrollment denial, corrupted journal')
