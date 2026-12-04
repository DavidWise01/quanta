"""238R: mutation of disposable evidence only, using unchanged 237R verifiers."""
import hashlib,json,pathlib,sys,subprocess,tempfile,shutil
def h(b):return hashlib.sha256(b).hexdigest()
def j(v):return json.dumps(v,sort_keys=True,separators=(",",":"),ensure_ascii=False).encode()+b"\n"
def need(v,s):
    if not v:raise RuntimeError(s)
def snapshot(p):return {x.relative_to(p).as_posix():h(x.read_bytes()) for x in p.rglob("*") if x.is_file()}
def main():
    src,e,exe,verifier,out=map(pathlib.Path,sys.argv[1:6])
    shard=int(sys.argv[6]);need(0<=shard<32,"SHARD")
    start=254*shard;end=start+254
    exe=exe.resolve();verifier=verifier.resolve()
    before=snapshot(e);source=snapshot(src);rows=[]
    with tempfile.TemporaryDirectory() as d:
        root=pathlib.Path(d)/"fixture";shutil.copytree(e,root)
        report=root/"report236.json";raw=report.read_bytes();r=json.loads(raw)
        def pair(accept):
            results=[]
            for cmd in ([str(exe),str(src),str(root)],[sys.executable,str(verifier),str(src),str(root)]):
                p=subprocess.run(cmd,capture_output=True,timeout=60)
                need(p.returncode==(0 if accept else 1),"UNEXPECTED_EXIT")
                if accept:need(h(p.stdout)=="21855fb4466fd033dec2ecd4a077649e3e8a0eb2068af1733ea1c711705d8d86","CONTROL_PARITY")
                else:need(bool(p.stderr),"MISSING_DIAGNOSTIC")
                results.append({"exit":p.returncode,"diagnostic":p.stderr.decode(errors="replace").strip().splitlines()[-1] if p.stderr else "ACCEPT"})
            return results
        pair(True)
        for index in range(start,end):
            row=r["rows"][index]
            i=row["ordinal"];stage=row["stage"];case=root/f"interrupted236/{i:04}-{stage}"
            local=case/"local/receipt.json";prep=case/"prepared-ack.json";ack=case/"external/ack.json"
            for mutation,p in [("receipt",local),("signature",prep),("acknowledgment",ack),("classification",report)]:
                original=p.read_bytes() if p.exists() else None
                try:
                    if mutation=="receipt":p.write_bytes(b"invalid receipt")
                    elif mutation=="signature":
                        v=json.loads(original);v["signature"]="0"*128;p.write_bytes(j(v))
                    elif mutation=="acknowledgment":
                        if original is not None:p.unlink()
                        else:p.parent.mkdir(exist_ok=True);p.write_bytes(prep.read_bytes())
                    else:
                        v=json.loads(raw);v["rows"][index]["classification"]="SUBSTITUTED";p.write_bytes(j(v))
                    changed=h(p.read_bytes()) if p.exists() else None
                    outcomes=pair(False)
                    rows.append({"ordinal":i,"stage":stage,"mutation":mutation,"original_sha256":h(original) if original is not None else None,"mutated_sha256":changed,"rust":outcomes[0],"python":outcomes[1]})
                finally:
                    if original is None:p.unlink(missing_ok=True)
                    else:p.write_bytes(original)
            if index%40==0:print("qualified",index+1,flush=True)
        pair(True);need(snapshot(root)==before,"RESTORATION")
    need(snapshot(e)==before and snapshot(src)==source and len(rows)==1016,"CONSERVATION")
    with out.open("xb") as f:f.write(j({"schema":"ALCHEMICAL-238R:v1","authority":"HOLD","shard":shard,"start":start,"end":end,"paired_mutations":1016,"rejections":2032,"controls":4,"rows":rows}))
    print("PASS: 1016 paired mutations; 2032 rejections; 4 controls; HOLD")
if __name__=="__main__":main()
