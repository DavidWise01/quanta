import runpy,sys,json,hashlib
from pathlib import Path
anchor_path=Path(sys.argv[2])
pin=json.loads(anchor_path.read_bytes())
assert pin['sequence']==1082 and pin['authority']=='HOLD' and pin['independent_custody']=='UNVERIFIED'
assert pin['evidence_commit']=='93b16dc60f51de1f9eaf870e423f61264ca80ad7'
sys.argv=[sys.argv[0],sys.argv[1]]
# The original recovery script launches itself for process tests, so preserve its actual file path.
sys.argv[0]=str(Path(__file__).resolve().parents[1]/'alchemical-066'/'recovery.py')
r=runpy.run_path(sys.argv[0])
sha=r['sha']; recover=r['recover']; snapshots=r['snapshots']
assert len(snapshots)==8 and sha(r['raw'])==pin['history_sha256']
def gate(j,a):
 if recover(j,a)!='MATCH':return 'HOLD'
 if sha(j)!=pin['journal_sha256'] or sha(a)!=pin['anchor_sha256']:return 'HOLD'
 return 'MATCH'
assert gate(*snapshots[-1])=='MATCH'
for j,a in snapshots[:-1]:
 assert recover(j,a)=='MATCH'
 assert gate(j,a)=='HOLD'
# Challenge every bit of the terminal anchor digest field via actual anchor bytes.
j,a=snapshots[-1]
for i in range(len(a)):
 for bit in range(8):
  m=bytearray(a);m[i]^=1<<bit
  assert gate(j,bytes(m))=='HOLD'
print(json.dumps(dict(terminal_match=1,joint_rollback_rejections=7,anchor_bit_rejections=len(a)*8,total=8+len(a)*8,authority='HOLD',independent_custody='UNVERIFIED')))
