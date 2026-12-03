import hashlib,json,pathlib,sys
def h(b):return hashlib.sha256(b).digest()
def j(x):return json.dumps(x,sort_keys=True,separators=(",",":"),ensure_ascii=False).encode()
def u(i):return i.to_bytes(8,"big")
def fold(i,x,p):
    for s in p:
        x=h(b"ALCHEMICAL-233R:node:v1\0"+(s+x if i&1 else x+s));i>>=1
    return x
def root(n,x):return h(b"ALCHEMICAL-233R:root:v1\0"+bytes.fromhex("3ac61a55e345b0fb03c9d8cbaeb9c97f37520b5ad8855e80da467ed6117eeab8")+u(n)+x).hex()
def main():
    directory=pathlib.Path(sys.argv[1]);prior=head="4e6ad4483d109ce12aae5749fc979e40de195d8da2ac7f3579d0afa872467ca6"
    assert {p.name for p in directory.iterdir()}=={f"{i:04}.json" for i in range(6160,8192)}
    for i in range(6160,8192):
        b=(directory/f"{i:04}.json").read_bytes();r=json.loads(b)
        assert b==j(r)+b"\n" and r["ordinal"]==i and r["previous_receipt"]==head and r["previous_root"]==prior
        assert r["record"]=={"schema":"ALCHEMICAL-234R:synthetic:v1","ordinal":i,"prior_root":prior,"authority":"HOLD","historical_observation":False}
        p=[bytes.fromhex(s) for s in r["siblings"]];assert len(p)==13 and all(len(x)==32 for x in p)
        assert root(i,fold(i,h(b"ALCHEMICAL-233R:empty:v1\0"+u(i)),p))==prior
        prior=root(i+1,fold(i,h(b"ALCHEMICAL-233R:leaf:v1\0"+u(i)+j(r["record"])),p))
        assert prior==r["successor_root"];head=h(b).hex()
    print("PASS: 2032 persistent transitions",prior,head)
if __name__=="__main__":main()
