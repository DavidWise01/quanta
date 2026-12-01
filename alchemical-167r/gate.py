# ALCHEMICAL-167R unified admission, read-only. .dlw
import hashlib,json,pathlib,subprocess,sys
sys.path.insert(0,str(pathlib.Path(__file__).resolve().parents[1]/"alchemical-165r"))
from verify import verify,canonical
def sha(b):return hashlib.sha256(b).hexdigest()
def bounded(path,n):
    with open(path,"rb") as f:b=f.read(n+1)
    if len(b)>n:raise ValueError("LIMIT")
    return b
def require(ok,reason):
    if not ok:raise ValueError(reason)
def qualify(report,envelope,baseline,observed,anchor,trust,baseline_pin,observed_pin,native):
    raw=bounded(report,32*1024*1024)
    report_pin=sha(raw)
    # Native verification authenticates exactly the bytes passed to reconstruction.
    p=subprocess.run([str(pathlib.Path(native).resolve()),str(envelope),str(baseline),str(observed),anchor,trust],input=raw,capture_output=True,check=True,timeout=120)
    c=json.loads(p.stdout)
    require(c["status"]=="SIGNATURES_VERIFIED" and c["authority"]=="HOLD","CUSTODY_STATUS")
    require(c["report"]==report_pin and c["anchor"]==anchor and c["trust"]==trust,"CUSTODY_CONTEXT")
    require(c["baseline"]==baseline_pin and c["observed"]==observed_pin,"EXECUTABLE_CONTEXT")
    reconstructed=verify(raw,report_pin,baseline_pin,observed_pin)
    require(reconstructed["status"]=="RECONSTRUCTED" and reconstructed["authority"]=="HOLD","RECONSTRUCTION_STATUS")
    obj=json.loads(raw)
    # Domain-specific commitments bind declared source metadata and ordered workload manifests.
    source=sha(canonical(obj["provenance"]))
    workload=sha(canonical([x["workload_commitment"] for x in obj["results"]]))
    require(c["source"]==source and c["workload"]==workload,"MANIFEST_CONTEXT")
    receipt={"schema":"ALCHEMICAL-167R:v1","report":report_pin,"baseline":baseline_pin,"observed":observed_pin,"source":source,"workload":workload,"anchor":anchor,"trust":trust,"samples":reconstructed["samples"],"contrasts":reconstructed["contrasts"],"status":"RECONSTRUCTED_AND_SIGNATURES_VERIFIED","authority":"HOLD","mutation_authorized":False,"independent_custody":"NOT_ESTABLISHED"}
    return receipt
if __name__=="__main__":
    try:
        print(canonical(qualify(*sys.argv[1:])).decode(),end="")
    except (ValueError,KeyError,TypeError,OSError,subprocess.SubprocessError) as e:
        print("REJECT:",e,file=sys.stderr);sys.exit(1)
