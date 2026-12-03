import hashlib,json,pathlib,sys
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
def h(b):return hashlib.sha256(b).hexdigest()
def j(x):return json.dumps(x,sort_keys=True,separators=(",",":"),ensure_ascii=False).encode()
def need(x,s):
    if not x:raise ValueError(s)
def fold(i,x,p):
    for s in p:
        x=hashlib.sha256(b"ALCHEMICAL-225R:node:v1\0"+(s+x if i&1 else x+s)).digest();i>>=1
    return x
def root(n,x):return h(b"ALCHEMICAL-225R:root:v1\0"+n.to_bytes(8,"big")+x)
def main():
    src,e=map(pathlib.Path,sys.argv[1:]);report=json.loads((e/"report228.json").read_bytes())
    key="f80cccdce4ae1c07ae208a2adf99a310ae4207e0306fa0236110b06827bbb8d0";pub=Ed25519PublicKey.from_public_bytes(bytes.fromhex(key))
    prior=head="bb93dcc25e7d7f6468e7c826f3fc84e2a0535bcc7330c280e3433e2ef80a073d"
    need(report["schema"]=="ALCHEMICAL-228R:v1" and report["authority"]=="HOLD" and report["fixture_public_key"]==key and report["interruption_cases"]==1540 and report["signature_controls"]==770 and len(report["rows"])==1540,"REPORT")
    paths={"report228.json"}
    stages=["CREATED","RECEIPT_SYNCED","DIRECTORY_SYNCED","ACK_SYNCED"]
    for i in range(3711,4096):
        b=(src/f"{i:04}.json").read_bytes();r=json.loads(b);u=i.to_bytes(8,"big")
        need(b==j(r)+b"\n" and r["ordinal"]==i and r["previous_root"]==prior and r["previous_receipt"]==head,"PREDECESSOR")
        rec={"schema":"ALCHEMICAL-226R:synthetic:v1","ordinal":i,"prior_root":prior,"authority":"HOLD","historical_observation":False}
        need(r["record"]==rec,"RECORD")
        p=[bytes.fromhex(x) for x in r["siblings"]];need(len(p)==12 and all(len(x)==32 for x in p),"PROOF")
        need(root(i,fold(i,hashlib.sha256(b"ALCHEMICAL-225R:empty:v1\0"+u).digest(),p))==prior,"EMPTY")
        nxt=root(i+1,fold(i,hashlib.sha256(b"ALCHEMICAL-225R:leaf:v1\0"+u+j(rec)).digest(),p));nh=h(b)
        need(r["successor_root"]==nxt,"SUCCESSOR")
        for k,stage in enumerate(stages):
            rel=f"interrupted228/{i:04}-{stage}";local=rel+"/local/receipt.json";prep=rel+"/prepared-ack.json";ack=rel+"/external/ack.json"
            paths.update([local,prep]);observed=(e/local).read_bytes();prepared=(e/prep).read_bytes();a=json.loads(prepared)
            need(prepared==j(a)+b"\n" and set(a)=={"count","root","head","signature","authority"} and a["count"]==i+1 and a["root"]==nxt and a["head"]==nh and a["authority"]=="HOLD","ACK")
            pub.verify(bytes.fromhex(a["signature"]),j(["ALCHEMICAL-228R:custody:v1",i+1,nxt,nh,"HOLD",False]))
            if not observed:
                need(not (e/ack).exists(),"PREMATURE_ACK");cls="EMPTY_QUARANTINE"
            else:
                need(observed==b,"RECEIPT")
                if (e/ack).exists():
                    paths.add(ack);need((e/ack).read_bytes()==prepared,"ACK_BYTES");cls="SIGNED_CUSTODY_HOLD"
                else:cls="RECEIPT_ONLY_HOLD"
            need(cls==["EMPTY_QUARANTINE","RECEIPT_ONLY_HOLD","RECEIPT_ONLY_HOLD","SIGNED_CUSTODY_HOLD"][k],"STAGE")
            need(report["rows"][4*(i-3711)+k]=={"ordinal":i,"stage":stage,"classification":cls,"signal":9,"receipt_sha256":h(observed),"expected_root":nxt,"expected_head":nh,"duplicate_denied":True,"authority":"HOLD"},"ROW")
            print(i,stage,cls)
        prior,head=nxt,nh
    need(prior==report["terminal_root"]=="ba0572ffaa75540d9c2146cd6c8be57c0e969e3e5d03377ee70ff92f564c6724" and head==report["terminal_head"]=="2c3317cb179c0efdef02771178a021dfc64509c649bd1471efcc7a0f3c70a773","TERMINAL")
    need(not any(p.is_symlink() for p in e.rglob("*")) and {p.relative_to(e).as_posix() for p in e.rglob("*") if p.is_file()}==paths and len(paths)==3466,"INVENTORY")
if __name__=="__main__":main()
