"""239R: reconcile original shard artifacts against original 236R evidence. .dlw"""
import hashlib,json,pathlib,sys,zipfile,stat
def h(b):return hashlib.sha256(b).hexdigest()
def j(v):return json.dumps(v,sort_keys=True,separators=(",",":"),ensure_ascii=False).encode()+b"\n"
def need(x,s):
    if not x:raise ValueError(s)
def readzip(p,pin,maxentries):
    need(p.stat().st_size<=64*1024*1024,"ZIP_SIZE")
    b=p.read_bytes();need(h(b)==pin,"ZIP_PIN")
    with zipfile.ZipFile(p) as z:
        a=z.infolist();need(len(a)<=maxentries and sum(x.file_size for x in a)<=64*1024*1024,"EXPANSION")
        need(len(set(z.namelist()))==len(a),"DUPLICATE")
        for x in a:
            q=pathlib.PurePosixPath(x.filename)
            need(not q.is_absolute() and ".." not in q.parts and not stat.S_ISLNK(x.external_attr>>16),"PATH")
        return {x.filename:z.read(x) for x in a if not x.is_dir()}
def main():
    root=pathlib.Path(sys.argv[1]);out=pathlib.Path(sys.argv[2])
    manifest=json.loads((root/"acquisition.json").read_bytes())
    need(manifest["run_id"]==47235990869 and manifest["head_sha"]=="7573a071e260b7a31a27c012376310b20df38389" and manifest["conclusion"]=="success","HOSTED_GATE")
    arts=manifest["artifacts"];need(set(arts)=={"alchemical-238r-adversarial-matrix",*(f"custody-shard-{i}" for i in range(32))},"ARTIFACT_INVENTORY")
    need(len({v["id"] for v in arts.values()})==33,"ARTIFACT_IDS")
    def acquire(name,member):
        pin=arts[name]["sha256"];z=readzip(root/(name+".zip"),pin,4);need(set(z)=={member},"MEMBER");return z[member]
    e=readzip(root/"236.zip","f6d000fb39595a7979872894a6c7655eaa7edc78b1fd3cecccfc46e45c0a528e",25000)
    need(len(e)==18289,"EVIDENCE_COUNT")
    raw=e["report236.json"];original=json.loads(raw);old=original["rows"];need(len(old)==8128 and original["authority"]=="HOLD","ORIGINAL_REPORT")
    merged_raw=acquire("alchemical-238r-adversarial-matrix","matrix238.json");merged=json.loads(merged_raw)
    need(merged["schema"]=="ALCHEMICAL-238R:merged:v1" and merged["authority"]=="HOLD" and merged["paired_mutations"]==32512 and merged["rejections"]==65024 and merged["controls"]==128 and len(merged["rows"])==32512 and len(merged["shards"])==32,"MERGED")
    rows=[];shards=[];seen=set()
    for shard in range(32):
        b=acquire(f"custody-shard-{shard}",f"shard-{shard}.json");v=json.loads(b)
        need(v["schema"]=="ALCHEMICAL-238R:v1" and v["authority"]=="HOLD" and v["shard"]==shard and v["start"]==254*shard and v["end"]==254*(shard+1) and v["paired_mutations"]==1016 and v["rejections"]==2032 and v["controls"]==4 and len(v["rows"])==1016,"SHARD")
        need(merged["shards"][shard]=={"shard":shard,"sha256":h(b)},"SHARD_DIGEST")
        shards.append({"shard":shard,"report_sha256":h(b),"artifact":arts[f"custody-shard-{shard}"]})
        for idx in range(254):
            i=254*shard+idx;c=old[i];ordinal=6160+i//4;stage=["CREATED","RECEIPT_SYNCED","DIRECTORY_SYNCED","ACK_SYNCED"][i%4]
            need(c["ordinal"]==ordinal and c["stage"]==stage and c["authority"]=="HOLD","CASE")
            base=f"interrupted236/{ordinal:04}-{stage}"
            for k,(mutation,path) in enumerate([("receipt",base+"/local/receipt.json"),("signature",base+"/prepared-ack.json"),("acknowledgment",base+"/external/ack.json"),("classification","report236.json")]):
                x=v["rows"][4*idx+k];key=(ordinal,stage,mutation)
                need(key not in seen and (x["ordinal"],x["stage"],x["mutation"])==key and x==merged["rows"][4*i+k],"COVERAGE");seen.add(key)
                original_bytes=e.get(path);digest=h(original_bytes) if original_bytes is not None else None
                need(x["original_sha256"]==digest,"ORIGINAL_DIGEST")
                if mutation=="receipt":changed=h(b"invalid receipt")
                elif mutation=="signature":
                    a=json.loads(original_bytes);a["signature"]="0"*128;changed=h(j(a))
                elif mutation=="acknowledgment":changed=None if original_bytes is not None else h(e[base+"/prepared-ack.json"])
                else:
                    prior=c["classification"]
                    try:c["classification"]="SUBSTITUTED";changed=h(j(original))
                    finally:c["classification"]=prior
                need(changed!=digest and x["mutated_sha256"]==changed,"MUTATION_DIGEST")
                need(all(x[w]["exit"]==1 and isinstance(x[w]["diagnostic"],str) and x[w]["diagnostic"].strip() for w in ("rust","python")),"DECISIONS")
                rows.append({"original_case":c.copy(),"evidence_path":path,"observed_mutation":x})
    need(len(rows)==len(seen)==32512,"TOTAL")
    result={"schema":"ALCHEMICAL-239R:v1","authority":"HOLD","original_evidence_zip_sha256":"f6d000fb39595a7979872894a6c7655eaa7edc78b1fd3cecccfc46e45c0a528e","merged_report_sha256":h(merged_raw),"acquisition":manifest,"shards":shards,"paired_mutations":32512,"observed_rejections":65024,"reported_controls":128,"rows":rows}
    b=j(result);need(len(b)<=64*1024*1024,"LEDGER_LIMIT")
    with out.open("xb") as f:f.write(b)
    print("PASS: 32 original shards; 32512 reconciled rows; 65024 historical rejection decisions retained; HOLD",h(b))
if __name__=="__main__":main()
