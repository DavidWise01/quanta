"""ALCHEMICAL-222R: exhaustive primary-record mutation, original 219R ZIP only."""
import hashlib, json, pathlib, zipfile, sys, subprocess, tempfile, shutil, os
PIN="bbedb610bf0bb39ad8ddc20bc575d6f6ea1182f9589b2fb24b9f890476709078"
ZIP="ab6c40e2bb6697a2dc7abf3d59467d3b3913fba360dace3f2bd047d225ba1e9b"
def h(b): return hashlib.sha256(b).hexdigest()
def canonical(m): return json.dumps(m,sort_keys=True,separators=(",",":"),ensure_ascii=False).encode()
def require(ok,label):
    if not ok: raise RuntimeError(label)
def pair(root,pin,want,exe,python):
    outcomes=[]
    for cmd in ([exe,str(root),pin],[sys.executable,python,str(root),pin]):
        r=subprocess.run(cmd,capture_output=True,text=True,timeout=30)
        require(r.returncode==(0 if want else 1),f"unexpected status {r.returncode}: {r.stderr}")
        require(("PASS:" in r.stdout) if want else ("HOLD:" in r.stderr),"missing verifier decision")
        outcomes.append({"decision":"ACCEPT" if want else "REJECT","diagnostic":r.stdout.strip() if want else r.stderr.strip()})
    return outcomes
def main():
    archive=pathlib.Path(sys.argv[1]);exe=str(pathlib.Path(sys.argv[2]).resolve());python=str(pathlib.Path(sys.argv[3]).resolve());report=pathlib.Path(sys.argv[4])
    require(h(archive.read_bytes())==ZIP,"ORIGINAL_ZIP")
    rows=[]
    with tempfile.TemporaryDirectory() as tmp:
        tmp=pathlib.Path(tmp)
        with zipfile.ZipFile(archive) as z:
            infos=z.infolist()
            require(len(infos)==1239 and sum(i.file_size for i in infos)==3482600,"ZIP_COUNTS")
            require(len(set(z.namelist()))==len(infos),"ZIP_DUPLICATE")
            for i in infos:
                require(not i.filename.startswith("/") and ".." not in i.filename.split("/") and not i.is_dir() and (i.external_attr>>16)&0o170000!=0o120000,"ZIP_PATH")
            z.extractall(tmp)
        root=tmp/"frozen219";mp=root/"manifest.json";original_manifest=mp.read_bytes()
        require(h(original_manifest)==PIN and (tmp/"219-manifest.sha256").read_text().strip()==PIN,"ORIGINAL_MANIFEST")
        m=json.loads(original_manifest)
        primary=sorted(p for p in m["files"] if p.startswith("cases/"))
        require(len(primary)==len(set(primary))==1140 and all(p in m["files"] for p in primary),"PRIMARY_COUNT")
        baseline=pair(root,PIN,True,exe,python)
        # Mutate a disposable extraction, never the original ZIP. Restore exact bytes between cases.
        for rel in primary:
            p=root/rel;original=p.read_bytes();require(h(original)==m["files"][rel],"ORIGINAL_RECORD")
            for mutation in ("deletion","truncation","substitution"):
                test_pin=PIN
                try:
                    if mutation=="deletion":p.unlink()
                    elif mutation=="truncation":p.write_bytes(original[:len(original)//2])
                    else:
                        if rel.endswith("reservation.lock"): altered=b"0"*64
                        else:
                            x=json.loads(original)
                            if rel.endswith("prepared.json"):x[0]["permit"]["challenge"]="0"*64
                            elif rel.endswith("baseline.json"):
                                k=next(iter(x));x[k][0]^=1
                            elif rel.endswith("receipt.json"):x["historical_snapshot"]="0"*64
                            elif rel.endswith(".reservation.json"):x["permit"]["challenge"]="0"*64
                            else:x["signature"]="0"*128
                            altered=canonical(x)+b"\n"
                        require(altered!=original,"NO_MUTATION")
                        p.write_bytes(altered)
                        changed=json.loads(original_manifest);changed["files"][rel]=h(altered)
                        raw=canonical(changed);mp.write_bytes(raw);test_pin=h(raw)
                    outcomes=pair(root,test_pin,False,exe,python)
                    rows.append({"record":rel,"mutation":mutation,"original_sha256":h(original),"test_manifest_sha256":test_pin,"rust":outcomes[0],"python":outcomes[1]})
                finally:
                    p.write_bytes(original);mp.write_bytes(original_manifest)
                require(h(p.read_bytes())==m["files"][rel] and h(mp.read_bytes())==PIN,"RESTORATION")
            print("QUALIFIED",rel,"3 paired rejections",flush=True)
        require(len(rows)==3420,"MATRIX_COUNT")
        terminal=pair(root,PIN,True,exe,python)
        require(h(archive.read_bytes())==ZIP,"ZIP_CHANGED")
    output={"schema":"ALCHEMICAL-222R:v1","original_zip_sha256":ZIP,"original_manifest_sha256":PIN,"supplemental_records":1140,"mutation_cases":len(rows),"rejection_decisions":2*len(rows),"control_acceptances":4,"baseline":baseline,"terminal":terminal,"rows":rows,"authority":"HOLD"}
    with report.open("x") as f:json.dump(output,f,sort_keys=True,separators=(",",":"));f.write("\n")
    print("PASS: 3420 paired rejections; 6840 rejection decisions; 4 control acceptances; 6844 runtime invocations; HOLD")
if __name__=="__main__":main()
