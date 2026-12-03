"""Independent Merkle index verification. .dlw"""
import hashlib,json,sys,pathlib
def h(b):return hashlib.sha256(b).digest()
def j(v):return json.dumps(v,sort_keys=True,separators=(",",":"),ensure_ascii=False).encode()
def u(i):return i.to_bytes(8,"big")
def main():
    raw=pathlib.Path(sys.argv[1]).read_bytes()
    assert h(raw).hex()=="3ac61a55e345b0fb03c9d8cbaeb9c97f37520b5ad8855e80da467ed6117eeab8"
    rows=json.loads(raw)["rows"];ix=json.loads(pathlib.Path(sys.argv[2]).read_bytes())
    assert len(rows)==len(ix["proofs"])==6160 and ix["depth"]==13 and ix["authority"]=="HOLD"
    leaves=[h(b"ALCHEMICAL-233R:leaf:v1\0"+u(i)+j(r)) for i,r in enumerate(rows)]
    leaves.extend(h(b"ALCHEMICAL-233R:empty:v1\0"+u(i)) for i in range(6160,8192))
    levels=[leaves]
    while len(levels[-1])>1:
        a=levels[-1];levels.append([h(b"ALCHEMICAL-233R:node:v1\0"+a[i]+a[i+1]) for i in range(0,len(a),2)])
    root=h(b"ALCHEMICAL-233R:root:v1\0"+h(raw)+u(6160)+levels[-1][0]).hex()
    assert root==ix["root"]
    for i,p in enumerate(ix["proofs"]):
        assert p["ordinal"]==i and p["leaf"]==leaves[i].hex()
        assert p["siblings"]==[levels[k][(i>>k)^1].hex() for k in range(13)]
    print("PASS: Python root and 6160 exact proof paths",root)
if __name__=="__main__":main()
