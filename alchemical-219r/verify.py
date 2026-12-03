"""Independent archive-level verifier; never invokes Rust. .dlw"""
import hashlib, json, pathlib, sys, re
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
def h(b): return hashlib.sha256(b).hexdigest()
def j(x): return json.dumps(x, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode()
def need(x, label):
    if not x: raise ValueError(label)
def read(p, limit):
    need(p.is_file() and not p.is_symlink(), "FILE_IDENTITY")
    with p.open("rb") as f: b=f.read(limit+1)
    need(len(b)<=limit, "FILE_LIMIT")
    return b
def verify(root, pin):
    raw=read(root/"manifest.json", 2**20)
    need(h(raw)==pin,"MANIFEST_PIN")
    m=json.loads(raw); need(m["schema"]=="ALCHEMICAL-219R:v1" and m["authority"]=="HOLD","MANIFEST_SCHEMA")
    files=m["files"]; need(len(files)<=4096,"FILE_COUNT")
    actual=set()
    for p in root.rglob("*"):
        need(not p.is_symlink(),"SYMLINK")
        if p.is_file(): actual.add(p.relative_to(root).as_posix())
    need(actual==set(files)|{"manifest.json"},"FILE_SET")
    for rel,d in files.items():
        need(not rel.startswith("/") and all(x not in ("",".","..") for x in rel.split("/")),"PATH")
        need(h(read(root/rel,2**20))==d,"FILE_DIGEST")
    key=bytes.fromhex(m["custodian_key"]); pub=Ed25519PublicKey.from_public_bytes(key)
    trust=h(j(["ALCHEMICAL-218R:trust:v1",key.hex()]))
    prev=h(j(["ALCHEMICAL-218R:genesis:v1",trust]))
    ordered=m["ordered_seals"]; anchors=m["anchors"]
    need(len(ordered)==48 and len(set(ordered))==48 and len(anchors)==49,"COUNTS")
    entries={}
    for n in range(49):
        if n:
            seal=ordered[n-1]; need(re.fullmatch("[0-9a-f]{64}",seal),"SEAL")
            b=read(root/"receipts"/(seal+".evidence.json"),8192); e=json.loads(b)
            need(e["seal"]==seal and e["schema"]=="ALCHEMICAL-216R:v1","RECEIPT")
            need(h(j(["ALCHEMICAL-216R:evidence:v1",e["schema"],e["reservation"],e["historical_snapshot"],e["checkpoint"],e["lock"],e["observation"]]))==seal,"RECEIPT_SEAL")
            o=e["observation"]; need(o["authority"]=="HOLD" and o["retry_authorized"] is False and o["mutation_authorized"] is False and o["pin"]==e["reservation"],"AUTHORITY")
            pos=(n-1)//4+1; stage=["RESERVATION_SYNCED","CONSUMPTION_SYNCED","CHECKPOINT_SYNCED","CUSTODY_VERIFIED"][(n-1)%4]
            need(e["checkpoint"]==stage and o["class"]==["Reserved","ConsumedOnly","Complete","Complete"][(n-1)%4],"CLASS")
            case=root/"cases"/f"{pos}-{stage}"
            need(read(case/"receipt.json",8192)==b,"CASE_RECEIPT")
            baseline=json.loads(read(case/"baseline.json",2**20))
            need(len(baseline)==3*(pos-1)+1,"BASELINE_COUNT")
            digests={}
            for rel,v in baseline.items():
                need(rel in {p[len(f"cases/{pos}-{stage}/"):] for p in files if p.startswith(f"cases/{pos}-{stage}/")},"BASELINE_PATH")
                original=bytes(v);need(read(case/rel,16384)==original,"ANCESTRY")
                digests[rel]=h(original)
            need(h(j(["ALCHEMICAL-216R:snapshot:v1",digests]))==e["historical_snapshot"],"SNAPSHOT")
            lock=read(case/"reservations/reservation.lock",64)
            need(lock==e["reservation"].encode() and h(lock)==e["lock"],"LOCK")
            r=json.loads(read(case/"reservations"/f"{pos:08}.reservation.json",16384))
            need(h(j(["ALCHEMICAL-214R:reservation:v1",r]))==e["reservation"],"RESERVATION")
            entries[seal]=h(b)
        a={"count":n,"head":h(j(["ALCHEMICAL-217R:inventory:v1",entries]))}
        need(a==anchors[n],"PREFIX")
        b=read(root/"finality"/f"{n:08}.finality.json",4096); f=json.loads(b)
        need(f["sequence"]==n and f["previous"]==prev and f["inventory"]==a and f["custodian"]==trust,"FINALITY_LINK")
        pub.verify(bytes.fromhex(f["signature"]),j(["ALCHEMICAL-218R:finality:v1",n,prev,a,trust,"HOLD",False]))
        prev=h(b)
    need(m["finality_head"]=={"count":49,"head":prev,"trust":trust},"FINALITY_HEAD")
    print("PASS: 48 receipts, 49 signed checkpoints, 48 baseline reconstructions; authority HOLD")
if __name__=="__main__":
    try: verify(pathlib.Path(sys.argv[1]),sys.argv[2])
    except Exception as e:
        print("HOLD:",type(e).__name__,str(e),file=sys.stderr);sys.exit(1)
