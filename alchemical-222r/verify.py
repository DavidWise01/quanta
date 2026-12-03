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

            prepared=json.loads(read(case/"prepared.json",2**20))
            need(isinstance(prepared,list) and len(prepared)==5 and prepared[0]==r,"PREPARATION_RESERVATION")
            _,ps,aa,wk,ck=prepared;wk=bytes(wk);ck=bytes(ck)
            need(len(ps)==pos-1 and len(aa)==pos and aa[-1]==r["before"],"PREPARATION_HISTORY")
            need(len({wk,ck,key})==3,"KEY_SEPARATION")
            wt=h(j(["ALCHEMICAL-209R:witness:v1",wk.hex()]));ct=h(j(["ALCHEMICAL-213R:trust:v1",ck.hex()]))
            need(r["before"]["trust"]==wt and r["checkpoint_before"]["custodian"]==ct,"PREPARATION_KEYS")
            slot=h(j(["ALCHEMICAL-210R:consumption:v1",wt,r["permit"]["challenge"]]))
            marker=f"consumed/{slot}.consumed.json";cp_path=f"checkpoints/{pos:08}.checkpoint.json"
            paths=set(baseline)|{"prepared.json","baseline.json","receipt.json","reservations/reservation.lock",f"reservations/{pos:08}.reservation.json"}
            if stage!="RESERVATION_SYNCED":
                paths.add(marker);need(json.loads(read(case/marker,4096))==r["permit"],"CURRENT_PERMIT")
            if stage in ("CHECKPOINT_SYNCED","CUSTODY_VERIFIED"):
                paths.add(cp_path);need(json.loads(read(case/cp_path,4096))==r["checkpoint"],"CURRENT_CHECKPOINT")
            prefix=f"cases/{pos}-{stage}/"
            need(paths=={p[len(prefix):] for p in files if p.startswith(prefix)},"CASE_PATH_SET")
            historic={};previous=h(j(["ALCHEMICAL-213R:genesis:v1",wt,ct]));cp=Ed25519PublicKey.from_public_bytes(ck)
            for i in range(pos):
                if i:
                    p=ps[i-1];s=h(j(["ALCHEMICAL-210R:consumption:v1",wt,p["challenge"]]))
                    b0=read(case/"consumed"/(s+".consumed.json"),4096)
                    need(json.loads(b0)==p,"PREPARATION_PERMIT");historic[s]=h(b0)
                a0={"trust":wt,"count":i,"head":h(j(["ALCHEMICAL-211R:inventory:v1",wt,historic]))}
                need(a0==aa[i],"PREPARATION_ANCHOR")
                b0=read(case/"checkpoints"/f"{i:08}.checkpoint.json",4096);c=json.loads(b0)
                need(c["sequence"]==i and c["previous"]==previous and c["inventory"]==a0 and c["custodian"]==ct,"HISTORICAL_CHECKPOINT")
                cp.verify(bytes.fromhex(c["signature"]),j(["ALCHEMICAL-213R:checkpoint:v1",i,previous,a0,ct,"HOLD",False]))
                previous=h(b0)
            need(r["checkpoint_before"]["head"]==previous and r["checkpoint_before"]["count"]==pos and r["checkpoint_before"]["witness"]==wt,"PREPARATION_HEAD")
            if stage!="RESERVATION_SYNCED":
                historic[slot]=h(read(case/marker,4096))
                need(r["checkpoint"]["inventory"]=={"trust":wt,"count":pos,"head":h(j(["ALCHEMICAL-211R:inventory:v1",wt,historic]))},"CURRENT_INVENTORY")
            if stage in ("CHECKPOINT_SYNCED","CUSTODY_VERIFIED"):
                b0=read(case/cp_path,4096);c=json.loads(b0)
                need(c["previous"]==previous and c["sequence"]==pos and c["custodian"]==ct,"CURRENT_LINK")
                cp.verify(bytes.fromhex(c["signature"]),j(["ALCHEMICAL-213R:checkpoint:v1",pos,previous,c["inventory"],ct,"HOLD",False]))
                need(b0==json.dumps({"sequence":c["sequence"],"previous":c["previous"],"inventory":{k:c["inventory"][k] for k in ("trust","count","head")},"custodian":c["custodian"],"signature":c["signature"]},separators=(",",":"),ensure_ascii=False).encode()+b"\n","CURRENT_CHECKPOINT_WIRE")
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
