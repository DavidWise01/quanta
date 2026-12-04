import json,hashlib,pathlib,sys
def need(x,s):
    if not x:raise ValueError(s)
def main():
    directory=pathlib.Path(sys.argv[1]);out=pathlib.Path(sys.argv[2]);rows=[];shards=[];seen=set()
    files=list(directory.rglob("shard-*.json"));need(len(files)==32,"SHARD_INVENTORY")
    for i in range(32):
        p=[x for x in files if x.name==f"shard-{i}.json"];need(len(p)==1,"SHARD_ID")
        b=p[0].read_bytes();v=json.loads(b)
        need(v["schema"]=="ALCHEMICAL-238R:v1" and v["authority"]=="HOLD" and v["shard"]==i and v["start"]==254*i and v["end"]==254*(i+1) and v["paired_mutations"]==1016 and v["rejections"]==2032 and v["controls"]==4 and len(v["rows"])==1016,"SHARD_SHAPE")
        for k,r in enumerate(v["rows"]):
            n=1016*i+k
            key=(6160+n//16,["CREATED","RECEIPT_SYNCED","DIRECTORY_SYNCED","ACK_SYNCED"][(n//4)%4],["receipt","signature","acknowledgment","classification"][n%4])
            need((r["ordinal"],r["stage"],r["mutation"])==key and key not in seen,"COVERAGE")
            need(all(r[w]["exit"]==1 and r[w]["diagnostic"] for w in ("rust","python")),"DECISION")
            need(r["original_sha256"]!=r["mutated_sha256"],"MUTATION")
            seen.add(key);rows.append(r)
        shards.append({"shard":i,"sha256":hashlib.sha256(b).hexdigest()})
    need(len(rows)==32512,"TOTAL")
    with out.open("x") as f:json.dump({"schema":"ALCHEMICAL-238R:merged:v1","authority":"HOLD","paired_mutations":32512,"rejections":65024,"controls":128,"shards":shards,"rows":rows},f,sort_keys=True,separators=(",",":"));f.write("\n")
    print("PASS: 32 shards; 32512 paired mutations; 65024 rejections; 128 controls; HOLD")
if __name__=="__main__":main()
