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

with tempfile.TemporaryDirectory() as root:
 for stage in ['prepared','opened','written','synced','linked','unlinked','directory-synced','registry-published','journal-published']:
  d=pathlib.Path(root)/stage/'registry';j=d.parent/'witness'
  n,p=read(d);run('enroll',d,j)
  before=snap(d)
  run('guarded',d,j,p,evidence(3),2,p,stage,ok=False)
  n,q=map(str,run('reconcile',d,j).split('|'))
  assert n=='3'
  assert read(d)==(3,q)
  assert (j/'prepare-3.txt').read_bytes()==(d/'record-3.txt').read_bytes()
  assert (j/'pin-3.txt').exists()
  assert all((d/k).read_bytes()==v for k,v in before.items())
  frozen=(snap(d),snap(j))
  assert run('reconcile',d,j)==f'3|{q}'
  assert frozen==(snap(d),snap(j))
  run('guarded',d,j,q,evidence(3),3,q,ok=False)
  assert frozen==(snap(d),snap(j))
 print('PASS nine interrupted successor boundaries and idempotent recovery')
with tempfile.TemporaryDirectory() as root:
 d=pathlib.Path(root)/'registry';j=pathlib.Path(root)/'witness'
 n,p=read(d);run('enroll',d,j)
 run('guarded',d,j,p,evidence(3),2,p,'prepared',ok=False)
 (j/'prepare-3.txt').write_text('corrupt')
 before=(snap(d),snap(j))
 run('reconcile',d,j,ok=False)
 assert before==(snap(d),snap(j))
 print('PASS conflicting preparation denied without record mutation')

with tempfile.TemporaryDirectory() as root:
 for kind in ['prepare','pin']:
  for stage in ['opened','written','synced','linked','unlinked','directory-synced']:
   d=pathlib.Path(root)/(kind+'-'+stage)/'registry';j=d.parent/'witness'
   n,p=read(d);run('enroll',d,j)
   before=snap(d)
   run('guarded',d,j,p,evidence(3),2,p,kind+'-'+stage,ok=False)
   n,q=run('reconcile',d,j).split('|')
   if kind=='prepare' and stage in ['opened','written','synced']:
    assert n=='2';q=run('guarded',d,j,q,evidence(3),2,q)
   else:assert n=='3'
   assert read(d)==(3,q)
   assert (j/'prepare-3.txt').read_bytes()==(d/'record-3.txt').read_bytes()
   assert (j/'pin-3.txt').exists()
   assert not list(j.glob('*.tmp'))
   assert all((d/k).read_bytes()==v for k,v in before.items())
   frozen=(snap(d),snap(j))
   assert run('reconcile',d,j)==f'3|{q}'
   assert frozen==(snap(d),snap(j))
 print('PASS twelve internal preparation and pin interruption stages')
with tempfile.TemporaryDirectory() as root:
 for kind in ['prepare','pin']:
  d=pathlib.Path(root)/kind/'registry';j=d.parent/'witness'
  n,p=read(d);run('enroll',d,j)
  run('guarded',d,j,p,evidence(3),2,p,kind+'-written',ok=False)
  (j/f'{kind}-3.tmp').write_text('conflicting bytes')
  before=(snap(d),snap(j))
  run('reconcile',d,j,ok=False)
  assert before==(snap(d),snap(j))
 print('PASS two conflicting journal staging rejections')

with tempfile.TemporaryDirectory() as root:
 for kind in ['record','pin']:
  d=pathlib.Path(root)/kind/'registry';j=d.parent/'witness'
  n,p=read(d);run('enroll',d,j)
  run('guarded',d,j,p,evidence(3),2,p,'written' if kind=='record' else 'pin-written',ok=False)
  staged=(d if kind=='record' else j)/f'{kind}-3.tmp'
  original=staged.read_bytes()
  mutated=bytes([original[0]^1])+original[1:]
  staged.write_bytes(mutated)
  before=(snap(d),snap(j))
  run('reconcile',d,j,ok=False)
  assert before==(snap(d),snap(j))
  staged.write_bytes(original[:len(original)//2])
  n,q=run('reconcile',d,j).split('|')
  assert n=='3' and read(d)==(3,q)
 print('PASS registry and pin conflicting staging rejection and proper prefix recovery')

with tempfile.TemporaryDirectory() as root:
 for kind in ['record','pin']:
  d=pathlib.Path(root)/kind/'registry';j=d.parent/'witness'
  n,p=read(d);run('enroll',d,j)
  run('guarded',d,j,p,evidence(3),2,p,'written' if kind=='record' else 'pin-written',ok=False)
  staged=(d if kind=='record' else j)/f'{kind}-3.tmp'
  canonical=staged.read_bytes()
  prepared=(j/'prepare-3.txt').read_bytes()
  assert prepared
  staged.write_bytes(bytes([canonical[0]^1])+canonical[1:])
  before=(snap(d),snap(j))
  run('reconcile',d,j,ok=False)
  assert before==(snap(d),snap(j))
  staged.write_bytes(canonical[:len(canonical)//2])
  n,q=run('reconcile',d,j).split('|')
  assert n=='3' and read(d)==(3,q)
 print('PASS retained preparation paired with registry and highwater staging')

def receipt64(i,prev,identity=2**256,phase=0):
 digits=[];k=identity
 for _ in range(56):k,q=divmod(k,27);digits.append(q)
 assert k==0
 digits.reverse()
 state=(phase+sum(q%3+q//3%3+q//9 for q in digits))%3
 payload=f'DB64-RECEIPT|{i}|{identity}|{identity:0128x}|{phase}|{bytes(digits).hex()}|{state}|{prev}'
 return (payload+'|'+hashlib.sha256(payload.encode()).hexdigest()).encode()
with tempfile.TemporaryDirectory() as root:
 for stage in ['receipt-retained','prepared','opened','written','synced','linked','unlinked','directory-synced','registry-published','journal-published']:
  d=pathlib.Path(root)/stage/'registry';j=d.parent/'witness'
  n,p=read(d);run('enroll',d,j)
  f=d.parent/'input.txt';raw=receipt64(3,p);f.write_bytes(raw)
  run('consume',d,j,f,stage,ok=False)
  n,q=run('reconcile',d,j).split('|')
  if n=='2':q=run('consume',d,j,f)
  assert read(d)==(3,q)
  assert (j/'receipt-3.txt').read_bytes()==raw
  assert (d/'record-3.txt').read_text().split('|')[3]==hashlib.sha256(raw).hexdigest()
  before=(snap(d),snap(j))
  run('consume',d,j,f,ok=False)
  assert before==(snap(d),snap(j))
  f.write_bytes(receipt64(4,p))
  run('consume',d,j,f,ok=False)
  assert before==(snap(d),snap(j))
 print('PASS ten receipt interruption stages, ten exact readbacks, ten replay denials and ten stale predecessor denials')
