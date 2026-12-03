"""231R frozen custody ledger: reconcile original observed report, never regenerate it."""
import hashlib,json,pathlib,sys,zipfile
def h(b):return hashlib.sha256(b).hexdigest()
def j(v):return json.dumps(v,sort_keys=True,separators=(",",":"),ensure_ascii=False).encode()+b"\n"
def need(x,s):
    if not x:raise ValueError(s)
def readzip(p,pin):
    b=p.read_bytes();need(h(b)==pin,"ZIP_PIN")
    with zipfile.ZipFile(p) as z:
        a=z.infolist();need(len(a)<=4096 and sum(x.file_size for x in a)<=64*1024*1024,"LIMIT")
        need(len(set(z.namelist()))==len(a),"DUPLICATE")
        return {x.filename:z.read(x) for x in a if not x.is_dir()}
def main():
    epath,rpath,pin,out=sys.argv[1:];epath=pathlib.Path(epath);rpath=pathlib.Path(rpath)
    e=readzip(epath,"7582314bdef1482613a2db5e4593366afd0abc393d780979e9bf2694b5ad9695")
    z=readzip(rpath,pin);need(set(z)=={"matrix230.json"},"REPORT_INVENTORY")
    raw=z["matrix230.json"];r=json.loads(raw);original=json.loads(e["report228.json"])
    need(r["schema"]=="ALCHEMICAL-230R:v1" and r["authority"]=="HOLD" and r["paired_mutations"]==6160 and r["rejections"]==12320 and r["controls"]==4 and len(r["rows"])==6160,"REPORT")
    need(len(original["rows"])==1540 and len(e)==3466,"ORIGINAL")
    rows=[];seen=set()
    for i,old in enumerate(original["rows"]):
        ordinal=old["ordinal"];stage=old["stage"];base=f"interrupted228/{ordinal:04}-{stage}"
        for k,(mutation,path) in enumerate([("receipt",base+"/local/receipt.json"),("signature",base+"/prepared-ack.json"),("acknowledgment",base+"/external/ack.json"),("classification","report228.json")]):
            x=r["rows"][4*i+k];key=(ordinal,stage,mutation)
            need(key not in seen and (x["ordinal"],x["stage"],x["mutation"])==key,"ROW_IDENTITY");seen.add(key)
            b=e.get(path);digest=h(b) if b is not None else None
            need(x["original_sha256"]==digest,"ORIGINAL_DIGEST")
            if mutation=="receipt":changed=h(b"invalid receipt")
            elif mutation=="signature":
                a=json.loads(b);a["signature"]="0"*128;changed=h(j(a))
            elif mutation=="acknowledgment":changed=None if b is not None else h(e[base+"/prepared-ack.json"])
            else:
                a=json.loads(e["report228.json"]);a["rows"][i]["classification"]="SUBSTITUTED";changed=h(j(a))
            need(x["mutated_sha256"]==changed and changed!=digest,"MUTATION_DIGEST")
            need(all(x[v]["exit"]==1 and isinstance(x[v]["diagnostic"],str) and x[v]["diagnostic"].strip() for v in ("rust","python")),"DECISIONS")
            rows.append({"original_case":old,"evidence_path":path,"observed_mutation":x})
    need(len(seen)==6160,"COVERAGE")
    result={"schema":"ALCHEMICAL-231R:v1","authority":"HOLD","original_evidence_zip_sha256":h(epath.read_bytes()),"mutation_report_zip_sha256":pin,"mutation_report_sha256":h(raw),"paired_mutations":6160,"observed_rejections":12320,"reported_controls":4,"rows":rows}
    b=j(result)
    with pathlib.Path(out).open("xb") as f:f.write(b)
    print("PASS: 6160 rows reconciled; 12320 historical rejection decisions retained; HOLD",h(b))
if __name__=="__main__":main()
