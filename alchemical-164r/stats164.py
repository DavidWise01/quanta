# ALCHEMICAL-164R paired statistics and content commitments. .dlw
import hashlib,json,statistics,math,pathlib,random
def canonical(obj):
    return (json.dumps(obj,sort_keys=True,separators=(",",":"),allow_nan=False)+"\n").encode()
def sha(path):
    h=hashlib.sha256()
    with open(path,"rb") as f:
        for chunk in iter(lambda:f.read(1048576),b""): h.update(chunk)
    return h.hexdigest()
def manifest(root):
    root=pathlib.Path(root)
    return [{"path":p.relative_to(root).as_posix(),"bytes":p.stat().st_size,"sha256":sha(p)} for p in sorted(root.rglob("*")) if p.is_file()]
def commitment(obj):
    return hashlib.sha256(canonical(obj)).hexdigest()
def summarize(values,seed=164):
    if len(values)!=6 or any(type(v) is not int for v in values):
        raise ValueError("six integer paired observations required")
    med=statistics.median(values)
    rng=random.Random(seed)
    boot=sorted(statistics.median(rng.choices(values,k=len(values))) for _ in range(10000))
    return {"values":values,"median":med,"mad":statistics.median(abs(x-med) for x in values),"bootstrap_percentile_95":[boot[249],boot[9749]],"bootstrap_draws":10000,"seed":seed,"interval_scope":"exploratory; assumes exchangeable paired differences"}
def paired(groups):
    out={}
    for engine in ("arena","stream"):
        for contrast,left,right in (("allocator","alloc-","base-"),("lifetime","tracked-","alloc-"),("total","tracked-","base-")):
            a={r["repeat"]:r for r in groups[left+engine]}
            b={r["repeat"]:r for r in groups[right+engine]}
            if len(groups[left+engine])!=6 or len(groups[right+engine])!=6 or set(a)!=set(range(6)) or set(b)!=set(a): raise ValueError("invalid pairing")
            out[engine+"_"+contrast]=summarize([int(a[i]["elapsed_ns"])-int(b[i]["elapsed_ns"]) for i in range(6)])
    return out
