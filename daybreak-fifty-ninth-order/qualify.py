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
def receipt67(i,prev,identity=2**256,phase=0):
 digits=[];k=identity
 for _ in range(59):k,q=divmod(k,27);digits.append(q)
 assert k==0
 digits.reverse()
 state=(phase+sum(q%3+q//3%3+q//9 for q in digits))%3
 payload=f'DB67-RECEIPT|{i}|{identity}|{identity:0128x}|{phase}|{bytes(digits).hex()}|{state}|{prev}'
 return (payload+'|'+hashlib.sha256(payload.encode()).hexdigest()).encode()

def fullread(d,j):
 n,p=run('reconcile',d,j).split('|');return int(n),p
with tempfile.TemporaryDirectory() as root:
 for stage in ['receipt-retained','prepared','opened','written','synced','linked','unlinked','directory-synced','registry-published','journal-published']:
  d=pathlib.Path(root)/stage/'registry';j=d.parent/'witness'
  n,p=read(d);run('enroll',d,j)
  f=d.parent/'input.txt';raw=receipt67(3,p);f.write_bytes(raw)
  run('consume',d,j,f,stage,ok=False)
  n,q=fullread(d,j)
  if n==2:q=run('consume',d,j,f)
  assert fullread(d,j)==(3,q)
  assert (j/'receipt-3.txt').read_bytes()==raw
  before=(snap(d),snap(j))
  run('consume',d,j,f,ok=False)
  assert before==(snap(d),snap(j))
 print('PASS ten receipt restart cases and replay denials')
with tempfile.TemporaryDirectory() as root:
 for attack in ['missing','substituted','rehash','orphan','foreign','bypass']:
  d=pathlib.Path(root)/attack/'registry';j=d.parent/'witness'
  n,p=read(d);run('enroll',d,j)
  f=d.parent/'input.txt';f.write_bytes(receipt67(3,p))
  if attack=='orphan':
   run('consume',d,j,f,'prepared',ok=False)
   (j/'receipt-3.txt').unlink()
  else:
   q=run('consume',d,j,f)
   if attack=='missing':(j/'receipt-3.txt').unlink()
   if attack=='substituted':(j/'receipt-3.txt').write_bytes(b'bad')
   if attack=='rehash':(j/'receipt-3.txt').write_bytes(receipt67(3,p,identity=42))
   if attack=='foreign':(j/'receipt-9.txt').write_bytes(receipt67(4,q))
  before=(snap(d),snap(j))
  if attack=='bypass':
   run('guarded',d,j,q,evidence(4),3,q,ok=False)
   run('read',d,ok=False)
   run('verify',d,3,q,ok=False)
   assert fullread(d,j)==(3,q)
  else:run('reconcile',d,j,ok=False)
  assert before==(snap(d),snap(j))
 print('PASS six mandatory receipt attack families')

with tempfile.TemporaryDirectory() as root:
 for stage in ['opened','written','synced','linked','unlinked','directory-synced']:
  d=pathlib.Path(root)/stage/'registry';j=d.parent/'witness'
  n,p=read(d);run('enroll',d,j)
  f=d.parent/'input.txt';raw=receipt67(3,p);f.write_bytes(raw)
  run('consume',d,j,f,'receipt-'+stage,ok=False)
  assert fullread(d,j)==(2,p)
  q=run('consume',d,j,f)
  assert fullread(d,j)==(3,q)
  assert (j/'receipt-3.txt').read_bytes()==raw
  assert not list(j.glob('*.pending'))
 print('PASS six internal receipt publication interruption cases')
with tempfile.TemporaryDirectory() as root:
 d=pathlib.Path(root)/'registry';j=d.parent/'witness'
 n,p=read(d);run('enroll',d,j)
 f=d.parent/'input.txt'
 for i in range(3,1025):
  raw=receipt67(i,p,identity=i)
  f.write_bytes(raw)
  p=run('consume',d,j,f)
  assert (j/f'receipt-{i}.txt').read_bytes()==raw
 assert fullread(d,j)==(1024,p)
 counts=[len(list(d.glob('record-*.txt'))),len(list(j.glob('pin-*.txt'))),len(list(j.glob('prepare-*.txt'))),len(list(j.glob('receipt-*.txt')))]
 assert counts==[1024,1023,1022,1022]
 before=(snap(d),snap(j))
 f.write_bytes(receipt67(1025,p,identity=1025))
 run('consume',d,j,f,ok=False)
 assert before==(snap(d),snap(j))
 print('PASS 1022 canonical admissions, 1022 exact receipt readbacks, 4091 retained positions and overflow denial')
 # All mutations are confined to this disposable qualification fixture.
 for i in range(3,1025):
  target=j/f'receipt-{i}.txt'
  original=target.read_bytes()
  prev=original.decode().split('|')[7]
  for attack in ['missing','canonical-substitution']:
   if attack=='missing':target.unlink()
   else:target.write_bytes(receipt67(i,prev,identity=i+10000))
   run('reconcile',d,j,ok=False)
   target.write_bytes(original)
  assert target.read_bytes()==original
 assert fullread(d,j)==(1024,p)
 assert before==(snap(d),snap(j))
 for i in range(1024,2,-1):
  (d/f'record-{i}.txt').unlink()
  run('reconcile',d,j,ok=False)
 assert snap(j)==before[1]
 print('PASS 1022 missing receipts, 1022 canonical substitutions, 1022 registry rollback states and unchanged retained journal')

