import hashlib,json,pathlib,sys
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
def h(b):return hashlib.sha256(b).hexdigest()
def j(x):return json.dumps(x,sort_keys=True,separators=(",",":"),ensure_ascii=False).encode()
def need(x,s):
    if not x:raise ValueError(s)
def fold(i,x,p):
    for s in p:
        x=hashlib.sha256(b"ALCHEMICAL-233R:node:v1\0"+(s+x if i&1 else x+s)).digest();i>>=1
    return x
def root(n,x):return h(b"ALCHEMICAL-233R:root:v1\0"+bytes.fromhex("3ac61a55e345b0fb03c9d8cbaeb9c97f37520b5ad8855e80da467ed6117eeab8")+n.to_bytes(8,"big")+x)
def main():
    src,e=map(pathlib.Path,sys.argv[1:]);report=json.loads((e/"report236.json").read_bytes())
    key="6b734a8eff246fe734b38d4046c148eee5f04fe87b3a0a423955a77956de066b";pub=Ed25519PublicKey.from_public_bytes(bytes.fromhex(key))
    prior=head="4e6ad4483d109ce12aae5749fc979e40de195d8da2ac7f3579d0afa872467ca6"
    need(report["schema"]=="ALCHEMICAL-236R:v1" and report["authority"]=="HOLD" and report["fixture_public_key"]==key and report["interruption_cases"]==8128 and report["signature_controls"]==4064 and len(report["rows"])==8128,"REPORT")
    paths={"report236.json"}
    stages=["CREATED","RECEIPT_SYNCED","DIRECTORY_SYNCED","ACK_SYNCED"]
    for i in range(6160,8192):
        b=(src/f"{i:04}.json").read_bytes();r=json.loads(b);u=i.to_bytes(8,"big")
        need(b==j(r)+b"\n" and r["ordinal"]==i and r["previous_root"]==prior and r["previous_receipt"]==head,"PREDECESSOR")
        rec={"schema":"ALCHEMICAL-234R:synthetic:v1","ordinal":i,"prior_root":prior,"authority":"HOLD","historical_observation":False}
        need(r["record"]==rec,"RECORD")
        p=[bytes.fromhex(x) for x in r["siblings"]];need(len(p)==13 and all(len(x)==32 for x in p),"PROOF")
        need(root(i,fold(i,hashlib.sha256(b"ALCHEMICAL-233R:empty:v1\0"+u).digest(),p))==prior,"EMPTY")
        nxt=root(i+1,fold(i,hashlib.sha256(b"ALCHEMICAL-233R:leaf:v1\0"+u+j(rec)).digest(),p));nh=h(b)
        need(r["successor_root"]==nxt,"SUCCESSOR")
        for k,stage in enumerate(stages):
            rel=f"interrupted236/{i:04}-{stage}";local=rel+"/local/receipt.json";prep=rel+"/prepared-ack.json";ack=rel+"/external/ack.json"
            paths.update([local,prep]);observed=(e/local).read_bytes();prepared=(e/prep).read_bytes();a=json.loads(prepared)
            need(prepared==j(a)+b"\n" and set(a)=={"count","root","head","signature","authority"} and a["count"]==i+1 and a["root"]==nxt and a["head"]==nh and a["authority"]=="HOLD","ACK")
            pub.verify(bytes.fromhex(a["signature"]),j(["ALCHEMICAL-236R:custody:v1",i+1,nxt,nh,"HOLD",False]))
            if not observed:
                need(not (e/ack).exists(),"PREMATURE_ACK");cls="EMPTY_QUARANTINE"
            else:
                need(observed==b,"RECEIPT")
                if (e/ack).exists():
                    paths.add(ack);need((e/ack).read_bytes()==prepared,"ACK_BYTES");cls="SIGNED_CUSTODY_HOLD"
                else:cls="RECEIPT_ONLY_HOLD"
            need(cls==["EMPTY_QUARANTINE","RECEIPT_ONLY_HOLD","RECEIPT_ONLY_HOLD","SIGNED_CUSTODY_HOLD"][k],"STAGE")
            need(report["rows"][4*(i-6160)+k]=={"ordinal":i,"stage":stage,"classification":cls,"signal":9,"receipt_sha256":h(observed),"expected_root":nxt,"expected_head":nh,"duplicate_denied":True,"authority":"HOLD"},"ROW")
            print(i,stage,cls)
        prior,head=nxt,nh
    need(prior==report["terminal_root"]=="c58a75c40da88c94afa3becd56541ef254f4b0ad6f6ac9c6a758840a5259204a" and head==report["terminal_head"]=="998c82bd680b2267ad860043a8c873bc4216e3c8b9bf05802773be0cacc7985d","TERMINAL")
    need(not any(p.is_symlink() for p in e.rglob("*")) and {p.relative_to(e).as_posix() for p in e.rglob("*") if p.is_file()}==paths and len(paths)==18289,"INVENTORY")
if __name__=="__main__":main()
