import hashlib,json,os,tempfile,collections,subprocess,sys,signal
from pathlib import Path
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
sha=lambda x:hashlib.sha256(x).hexdigest()
canon=lambda x:json.dumps(x,sort_keys=True,separators=(',',':')).encode()
zero='0'*64
bounds=[1,12,120,360,720,1080,1082]
raw=Path(sys.argv[1]).read_bytes()
assert sha(raw)=='68a8c73faa08aaf505452e37dd3d60e01d94dd89d17dde016ed691a496a5b122'
rows=raw.splitlines(keepends=True)
assert len(rows)==1082
keys=[Ed25519PrivateKey.from_private_bytes(hashlib.sha256(f'057 TEST {i}'.encode()).digest()) for i in range(3)]
public=[k.public_key() for k in keys]
def body(n,prior):
 return dict(version=1,history=sha(raw),sequence=n,digest=sha(b''.join(rows[:n])),prior=prior)
def signed(n,prior):
 b=body(n,prior)
 return dict(body=b,signatures=[k.sign(b'ALC057\0'+canon(b)).hex() for k in keys])
def recover(journal,anchor):
 try:
  if journal and not journal.endswith(b'\n'):return 'HOLD'
  entries=[json.loads(x) for x in journal.splitlines()];a=json.loads(anchor)
  prior=zero;last=0;anchors=[dict(sequence=0,digest=zero)]
  for c in entries:
   b=c['body'];n=b['sequence']
   if type(n)!=int or not last<n<=len(rows) or b!=body(n,prior) or len(c['signatures'])!=3:return 'HOLD'
   for k,s in zip(public,c['signatures']):k.verify(bytes.fromhex(s),b'ALC057\0'+canon(b))
   prior=sha(canon(c));last=n;anchors.append(dict(sequence=n,digest=prior))
  if a not in anchors:return 'HOLD'
  return 'MATCH' if a['sequence']==last else 'PENDING'
 except Exception:return 'HOLD'
def store(path,data):
 fd,tmp=tempfile.mkstemp(dir=path.parent)
 with os.fdopen(fd,'wb') as f:f.write(data);f.flush();os.fsync(f.fileno())
 os.replace(tmp,path);fd=os.open(path.parent,os.O_DIRECTORY)
 try:os.fsync(fd)
 finally:os.close(fd)
if len(sys.argv)>2:
 p=Path(sys.argv[3])
 if sys.argv[2]=='read':
  print(recover((p/'journal').read_bytes(),(p/'anchor').read_bytes()));sys.exit(0)
 if sys.argv[2]=='crash':
  store(p/'journal',(p/'next-journal').read_bytes())
  os.kill(os.getpid(),signal.SIGKILL)
 raise ValueError('unknown mode')
counts=collections.Counter()
def trial(name,actual,expected):
 assert actual==expected,(name,actual,expected);counts[name]+=1
def child(mode,p):
 return subprocess.run([sys.executable,__file__,sys.argv[1],mode,str(p)],capture_output=True,text=True)
with tempfile.TemporaryDirectory() as d:
 p=Path(d);j=p/'journal';a=p/'anchor';journal=b'';anchor=canon(dict(sequence=0,digest=zero));store(j,journal);store(a,anchor);prior=zero;snapshots=[(journal,anchor)]
 for n in bounds:
  c=signed(n,prior);prior=sha(canon(c));journal+=canon(c)+b'\n';store(p/'next-journal',journal)
  r=child('crash',p);trial('actual_sigkill',r.returncode,-signal.SIGKILL)
  r=child('read',p);assert r.returncode==0;trial('journal_ahead_crash_window',r.stdout.strip(),'PENDING')
  anchor=canon(dict(sequence=n,digest=prior));store(a,anchor)
  r=child('read',p);assert r.returncode==0;trial('restart_reopen',r.stdout.strip(),'MATCH');snapshots.append((journal,anchor))
 for oldj,olda in snapshots[:-1]:
  trial('journal_rollback',recover(oldj,anchor),'HOLD')
  trial('anchor_rollback',recover(journal,olda),'PENDING')
  trial('joint_rollback_counterexample',recover(oldj,olda),'MATCH')
 entries=journal.splitlines(keepends=True)
 for i in range(len(entries)):
  trial('deleted_record',recover(b''.join(entries[:i]+entries[i+1:]),anchor),'HOLD')
  trial('duplicate_record',recover(b''.join(entries[:i]+[entries[i]]+entries[i:]),anchor),'HOLD')
  c=json.loads(entries[i]);c['body']['digest']='f'*64
  trial('altered_prefix',recover(b''.join(entries[:i]+[canon(c)+b'\n']+entries[i+1:]),anchor),'HOLD')
 for i in range(len(entries)-1):trial('reorder',recover(b''.join(entries[:i]+[entries[i+1],entries[i]]+entries[i+2:]),anchor),'HOLD')
 for i in range(1,65):trial('torn_tail',recover(journal[:-i-1],anchor),'HOLD')
result=dict(counts=dict(counts),total=sum(counts.values()),sequence=1082,history_sha256=sha(raw),journal_sha256=sha(journal),anchor_sha256=sha(anchor),authority='HOLD',independent_custody='UNVERIFIED')
assert result['total']==133
print(json.dumps(result,indent=2))
