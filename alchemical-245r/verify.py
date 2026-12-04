import hashlib,json,pathlib,sys
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey,Ed25519PrivateKey
def h(b):return hashlib.sha256(b).hexdigest()
def j(x):return json.dumps(x,sort_keys=True,separators=(",",":"),ensure_ascii=False).encode()
def need(x,s):
    if not x:raise ValueError(s)
def fold(i,x,p):
    for s in p:
        x=hashlib.sha256(b"ALCHEMICAL-241R:node:v1\0"+(s+x if i&1 else x+s)).digest();i>>=1
    return x
def root(n,x):return h(b"ALCHEMICAL-241R:root:v1\0"+bytes.fromhex("9bb4c52636ec28be9e5d7fbd56d0bb7506ff9a4c28356f5f0bdd37d9674c8ff1")+n.to_bytes(8,"big")+x)
def main():
    src,e=map(pathlib.Path,sys.argv[1:]);report=json.loads((e/"report244.json").read_bytes())
    pub=Ed25519PrivateKey.from_private_bytes(bytes([99])*32).public_key();key=pub.public_bytes_raw().hex()
    prior=head="f8523046de0f7e4f7250b07ffe83a7f637188e3754efcc2844e5abacdab3efe0"
    need(report["schema"]=="ALCHEMICAL-244R:v1" and report["authority"]=="HOLD" and report["fixture_public_key"]==key and report["interruption_cases"]==1024 and report["signature_controls"]==512 and len(report["rows"])==1024,"REPORT")
    paths={"report244.json"}
    stages=["CREATED","RECEIPT_SYNCED","DIRECTORY_SYNCED","ACK_SYNCED"]
    for i in range(32512,32768):
        b=(src/f"{i:04}.json").read_bytes();r=json.loads(b);u=i.to_bytes(8,"big")
        need(b==j(r)+b"\n" and r["ordinal"]==i and r["previous_root"]==prior and r["previous_receipt"]==head,"PREDECESSOR")
        rec={"schema":"ALCHEMICAL-242R:synthetic:v1","ordinal":i,"prior_root":prior,"authority":"HOLD","historical_observation":False}
        need(r["record"]==rec,"RECORD")
        p=[bytes.fromhex(x) for x in r["siblings"]];need(len(p)==15 and all(len(x)==32 for x in p),"PROOF")
        need(root(i,fold(i,hashlib.sha256(b"ALCHEMICAL-241R:empty:v1\0"+u).digest(),p))==prior,"EMPTY")
        nxt=root(i+1,fold(i,hashlib.sha256(b"ALCHEMICAL-241R:leaf:v1\0"+u+j(rec)).digest(),p));nh=h(b)
        need(r["successor_root"]==nxt,"SUCCESSOR")
        for k,stage in enumerate(stages):
            rel=f"interrupted244/{i:04}-{stage}";local=rel+"/local/receipt.json";prep=rel+"/prepared-ack.json";ack=rel+"/external/ack.json"
            paths.update([local,prep]);observed=(e/local).read_bytes();prepared=(e/prep).read_bytes();a=json.loads(prepared)
            need(prepared==j(a)+b"\n" and set(a)=={"count","root","head","signature","authority"} and a["count"]==i+1 and a["root"]==nxt and a["head"]==nh and a["authority"]=="HOLD","ACK")
            pub.verify(bytes.fromhex(a["signature"]),j(["ALCHEMICAL-244R:custody:v1",i+1,nxt,nh,"HOLD",False]))
            if not observed:
                need(not (e/ack).exists(),"PREMATURE_ACK");cls="EMPTY_QUARANTINE"
            else:
                need(observed==b,"RECEIPT")
                if (e/ack).exists():
                    paths.add(ack);need((e/ack).read_bytes()==prepared,"ACK_BYTES");cls="SIGNED_CUSTODY_HOLD"
                else:cls="RECEIPT_ONLY_HOLD"
            need(cls==["EMPTY_QUARANTINE","RECEIPT_ONLY_HOLD","RECEIPT_ONLY_HOLD","SIGNED_CUSTODY_HOLD"][k],"STAGE")
            need(report["rows"][4*(i-32512)+k]=={"ordinal":i,"stage":stage,"classification":cls,"signal":9,"receipt_sha256":h(observed),"expected_root":nxt,"expected_head":nh,"duplicate_denied":True,"authority":"HOLD"},"ROW")
            print(i,stage,cls)
        prior,head=nxt,nh
    need(prior==report["terminal_root"]=="4aef94a888032d21eb04660dede280379f17d6c1e1aef9305ebc34da00824940" and head==report["terminal_head"]=="a9f67b088d12f7eb452ad9d5d501d587bbbb58aa928dec4499f8ec92c88d3369","TERMINAL")
    need(not any(p.is_symlink() for p in e.rglob("*")) and {p.relative_to(e).as_posix() for p in e.rglob("*") if p.is_file()}==paths and len(paths)==2305,"INVENTORY")
if __name__=="__main__":main()
