# ALCHEMICAL-168R pinned admission, read-only. .dlw
import hashlib,json,pathlib,subprocess,sys,os,fcntl,re
def canonical(o):return (json.dumps(o,sort_keys=True,separators=(",",":"),allow_nan=False)+"\n").encode()
def snapshot(data):
    fd=os.memfd_create("neon168-native",os.MFD_CLOEXEC|os.MFD_ALLOW_SEALING)
    try:
        with os.fdopen(os.dup(fd),"wb") as f:f.write(data)
        os.fchmod(fd,0o500)
        fcntl.fcntl(fd,fcntl.F_ADD_SEALS,fcntl.F_SEAL_WRITE|fcntl.F_SEAL_GROW|fcntl.F_SEAL_SHRINK|fcntl.F_SEAL_SEAL)
        os.lseek(fd,0,os.SEEK_SET)
        return fd
    except BaseException:
        os.close(fd);raise
def runtime():
    return {"python":sys.version,"interpreter_sha256":sha(bounded(sys.executable,128*1024*1024)),"platform":sys.platform,"machine":os.uname().machine}
def seal(r):return sha(canonical(["ALCHEMICAL-168R:receipt:v1",r]))
def verify_seal(wrapper,pin):
    require(set(wrapper)=={"receipt","seal"},"SEAL_FORMAT")
    r=wrapper["receipt"]
    require(r["schema"]=="ALCHEMICAL-168R:v1" and r["authority"]=="HOLD" and r["mutation_authorized"] is False,"RECEIPT_SCOPE")
    require(wrapper["seal"]==pin==seal(r),"SEAL_MISMATCH")
    return r
def sha(b):return hashlib.sha256(b).hexdigest()
def bounded(path,n):
    with open(path,"rb") as f:b=f.read(n+1)
    if len(b)>n:raise ValueError("LIMIT")
    return b
def require(ok,reason):
    if not ok:raise ValueError(reason)
def qualify(report,envelope,baseline,observed,anchor,trust,baseline_pin,observed_pin,native,native_pin,stats,stats_pin,context_pin):
    require(all(re.fullmatch('[0-9a-f]{64}',x) for x in (anchor,trust,baseline_pin,observed_pin,native_pin,stats_pin,context_pin)),"PIN_FORMAT")
    exe=bounded(native,128*1024*1024);source_bytes=bounded(stats,1024*1024)
    require(sha(exe)==native_pin and sha(source_bytes)==stats_pin,"VERIFIER_PIN")
    require(sha(canonical(runtime()))==context_pin,"CONTEXT_PIN")
    raw=bounded(report,32*1024*1024)
    report_pin=sha(raw)
    # Native verification authenticates exactly the bytes passed to reconstruction.
    fd=snapshot(exe)
    try:
        p=subprocess.run([f"/proc/self/fd/{fd}",str(envelope),str(baseline),str(observed),anchor,trust],input=raw,capture_output=True,check=True,timeout=120,pass_fds=(fd,),env={"PATH":"/usr/bin:/bin","LANG":"C"})
    finally:os.close(fd)
    c=json.loads(p.stdout)
    require(c["status"]=="SIGNATURES_VERIFIED" and c["authority"]=="HOLD","CUSTODY_STATUS")
    require(c["report"]==report_pin and c["anchor"]==anchor and c["trust"]==trust,"CUSTODY_CONTEXT")
    require(c["baseline"]==baseline_pin and c["observed"]==observed_pin,"EXECUTABLE_CONTEXT")
    ns={"__name__":"pinned_statistics"}
    exec(compile(source_bytes,"<pinned-statistics>","exec"),ns)
    reconstructed=ns["verify"](raw,report_pin,baseline_pin,observed_pin)
    require(reconstructed["status"]=="RECONSTRUCTED" and reconstructed["authority"]=="HOLD","RECONSTRUCTION_STATUS")
    obj=json.loads(raw)
    # Domain-specific commitments bind declared source metadata and ordered workload manifests.
    source=sha(canonical(obj["provenance"]))
    workload=sha(canonical([x["workload_commitment"] for x in obj["results"]]))
    require(c["source"]==source and c["workload"]==workload,"MANIFEST_CONTEXT")
    receipt={"schema":"ALCHEMICAL-168R:v1","native_verifier":native_pin,"statistical_verifier":stats_pin,"runtime_context":context_pin,"report":report_pin,"baseline":baseline_pin,"observed":observed_pin,"source":source,"workload":workload,"anchor":anchor,"trust":trust,"samples":reconstructed["samples"],"contrasts":reconstructed["contrasts"],"status":"RECONSTRUCTED_AND_SIGNATURES_VERIFIED","authority":"HOLD","mutation_authorized":False,"independent_custody":"NOT_ESTABLISHED"}
    return {"receipt":receipt,"seal":seal(receipt)}
if __name__=="__main__":
    try:
        print(canonical(qualify(*sys.argv[1:])).decode(),end="")
    except (ValueError,KeyError,TypeError,OSError,subprocess.SubprocessError) as e:
        print("REJECT:",e,file=sys.stderr);sys.exit(1)
