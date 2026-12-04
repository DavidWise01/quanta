"""Independent Merkle index verification. .dlw"""
import hashlib,json,sys,pathlib
def h(b):return hashlib.sha256(b).digest()
def j(v):return json.dumps(v,sort_keys=True,separators=(",",":"),ensure_ascii=False).encode()
def u(i):return i.to_bytes(8,"big")
def main():
    raw=pathlib.Path(sys.argv[1]).read_bytes()
    assert len(raw)<=64*1024*1024 and h(raw).hex()==sys.argv[3]
    rows=json.loads(raw)["rows"];ix=json.loads(pathlib.Path(sys.argv[2]).read_bytes())
    assert len(rows)==len(ix["proofs"])==32512 and ix["depth"]==15 and ix["authority"]=="HOLD"
    leaves=[h(b"ALCHEMICAL-241R:leaf:v1\0"+u(i)+j(r)) for i,r in enumerate(rows)]
    leaves.extend(h(b"ALCHEMICAL-241R:empty:v1\0"+u(i)) for i in range(32512,32768))
    levels=[leaves]
    while len(levels[-1])>1:
        a=levels[-1];levels.append([h(b"ALCHEMICAL-241R:node:v1\0"+a[i]+a[i+1]) for i in range(0,len(a),2)])
    root=h(b"ALCHEMICAL-241R:root:v1\0"+h(raw)+u(32512)+levels[-1][0]).hex()
    assert root==ix["root"] and ix["ledger_sha256"]==sys.argv[3] and ix["schema"]=="ALCHEMICAL-241R:v1" and ix["leaf_capacity"]==32768 and ix["valid_proofs"]==32512 and ix["mutation_rejections"]==97536 and ix["boundary_rejections"]==3
    for i,p in enumerate(ix["proofs"]):
        assert p["ordinal"]==i and p["leaf"]==leaves[i].hex()
        assert p["siblings"]==[levels[k][(i>>k)^1].hex() for k in range(15)]
    print("PASS: Python root and 32512 exact proof paths",root)
if __name__=="__main__":main()
