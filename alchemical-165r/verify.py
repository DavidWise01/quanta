# ALCHEMICAL-165R independent reconstruction; no producer imports. .dlw
import hashlib,json,random,re,sys,pathlib
POP=(1,8,16,32,64,128,256,512)
PATHS=("base-arena","base-stream","alloc-arena","alloc-stream","tracked-arena","tracked-stream")
def require(ok,reason):
    if not ok: raise ValueError(reason)
def canonical(x): return (json.dumps(x,sort_keys=True,separators=(",",":"),allow_nan=False)+"\n").encode()
def digest(b): return hashlib.sha256(b).hexdigest()
def hex64(s): return isinstance(s,str) and re.fullmatch("[0-9a-f]{64}",s) is not None
def median(xs):
    s=sorted(xs); n=len(s)
    return s[n//2] if n%2 else (s[n//2-1]+s[n//2])/2
def summarize(v):
    m=median(v); rng=random.Random(164)
    boot=sorted(median([v[int(rng.random()*6)] for _ in range(6)]) for _ in range(10000))
    return {"values":v,"median":m,"mad":median([abs(x-m) for x in v]),"bootstrap_percentile_95":[boot[249],boot[9749]],"bootstrap_draws":10000,"seed":164,"interval_scope":"exploratory; assumes exchangeable paired differences"}
def unique(pairs):
    d={}
    for k,v in pairs:
        require(k not in d,"DUPLICATE_JSON_KEY");d[k]=v
    return d
def verify(raw,report_pin,baseline_pin,observed_pin):
    require(len(raw)<=32*1024*1024,"REPORT_LIMIT")
    require(all(hex64(x) for x in (report_pin,baseline_pin,observed_pin)),"PIN_FORMAT")
    require(digest(raw)==report_pin,"REPORT_PIN")
    obj=json.loads(raw,object_pairs_hook=unique)
    require(canonical(obj)==raw,"NONCANONICAL")
    require(set(obj)=={"schema","provenance","results"} and obj["schema"]=="ALCHEMICAL-164R:v1","SCHEMA")
    p=obj["provenance"]
    require(p["baseline_sha256"]==baseline_pin and p["observed_sha256"]==observed_pin,"EXECUTABLE_PIN")
    require(p["authority"]=="HOLD" and p["profile"]=="release" and hex64(p["cargo_lock_sha256"]),"PROVENANCE")
    require([x["population"] for x in obj["results"]]==list(POP),"POPULATION")
    for idx,x in enumerate(obj["results"]):
        n=x["population"];g=x["samples"]
        require(set(g)==set(PATHS),"PATH_SET")
        heads=set(); vals={}
        for label in PATHS:
            rows=g[label]; require(len(rows)==6,"SAMPLE_COUNT")
            require([r["repeat"] for r in rows]==list(range(6)),"REPETITION")
            vals[label]=[]
            for i,r in enumerate(rows):
                shift=(idx+i)%6; order=list(PATHS[shift:]+PATHS[:shift])
                mode=label.split("-",1)[1]
                if not label.startswith("tracked-"): mode="original-"+mode
                require(r["population"]==n and r["mode"]==mode and r["authority"]=="HOLD" and r["order"]==order,"SAMPLE_CONTEXT")
                require(hex64(r["inner"]) and hex64(r["outer"]),"HEAD_FORMAT")
                heads.add((r["inner"],r["outer"]))
                require(isinstance(r["elapsed_ns"],str) and re.fullmatch("0|[1-9][0-9]{0,19}",r["elapsed_ns"]) is not None,"TIME_FORMAT")
                require(type(r["peak_rss_kib"]) is int and r["peak_rss_kib"]>=0,"RSS")
                if label.startswith("base-"):
                    require(r["observer"]=="none" and "peak_requested_bytes" not in r,"BASELINE_SCOPE")
                else:
                    require(all(type(r[k]) is int and r[k]>=0 for k in ("allocation_baseline_bytes","peak_requested_bytes","peak_above_baseline_bytes")),"ALLOCATION")
                    require(r["peak_requested_bytes"]>=r["allocation_baseline_bytes"] and r["peak_above_baseline_bytes"]==r["peak_requested_bytes"]-r["allocation_baseline_bytes"],"ALLOCATION_HIGHWATER")
                    require((r["actual_loads"]==n and r["peak_resident_objects"]==(n if mode=="arena" else 1)) if label.startswith("tracked-") else (r["actual_loads"] is None and r["peak_resident_objects"] is None),"LIFETIME")
                vals[label].append(int(r["elapsed_ns"]))
        require(len(heads)==1 and x["six_path_parity"] is True,"HEAD_DIVERGENCE")
        med={k:median(v) for k,v in vals.items()}
        require(x["median_elapsed_ns"]==med,"MEDIAN")
        delta={s:{"allocator_ns":med["alloc-"+s]-med["base-"+s],"lifetime_ns":med["tracked-"+s]-med["alloc-"+s]} for s in ("arena","stream")}
        require(x["median_differences"]==delta,"MEDIAN_DELTA")
        pairs={}
        for s in ("arena","stream"):
            for name,a,b in (("allocator","alloc-","base-"),("lifetime","tracked-","alloc-"),("total","tracked-","base-")):
                pairs[s+"_"+name]=summarize([i-j for i,j in zip(vals[a+s],vals[b+s])])
        require(x["paired_statistics"]==pairs,"PAIRED_STATISTICS")
        w=x["workload_manifest"]; names=[r["path"] for r in w]
        require(len(w)==n+2 and len(set(names))==len(names) and names==sorted(names) and {"anchor","registry.jsonl"}.issubset(names),"WORKLOAD_SHAPE")
        require(all(set(r)=={"path","bytes","sha256"} and type(r["bytes"]) is int and r["bytes"]>=0 and hex64(r["sha256"]) and (r["path"] in ("anchor","registry.jsonl") or re.fullmatch("[0-9a-f]{64}\\.json",r["path"])) for r in w),"WORKLOAD_FIELDS")
        require(digest(canonical(w))==x["workload_commitment"],"WORKLOAD_PIN")
    return {"status":"RECONSTRUCTED","populations":8,"samples":288,"contrasts":48,"authority":"HOLD","external_custody":"NOT_ESTABLISHED"}
if __name__=="__main__":
    try:
        path=pathlib.Path(sys.argv[1])
        with path.open("rb") as f: raw=f.read(32*1024*1024+1)
        print(json.dumps(verify(raw,*sys.argv[2:5]),sort_keys=True))
    except (ValueError,KeyError,TypeError,IndexError,OSError,OverflowError) as e:
        print("REJECT:",e,file=sys.stderr);sys.exit(1)
