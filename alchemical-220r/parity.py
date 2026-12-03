import hashlib,json,pathlib,zipfile,sys,subprocess,tempfile,shutil
PIN="bbedb610bf0bb39ad8ddc20bc575d6f6ea1182f9589b2fb24b9f890476709078"
ZIP="ab6c40e2bb6697a2dc7abf3d59467d3b3913fba360dace3f2bd047d225ba1e9b"
def h(b):return hashlib.sha256(b).hexdigest()
def canonical(m):return json.dumps(m,sort_keys=True,separators=(",",":"),ensure_ascii=False).encode()
def verify_pair(root,pin,want,exe,python):
    results=[subprocess.run([exe,str(root),pin],capture_output=True),subprocess.run([sys.executable,python,str(root),pin],capture_output=True)]
    for r in results:
        if (r.returncode==0)!=want:
            raise RuntimeError(f"parity failure: {r.returncode} {r.stdout!r} {r.stderr!r}")
    print("PARITY",root.name,"ACCEPT" if want else "REJECT",flush=True)
def main():
    archive=pathlib.Path(sys.argv[1]);exe=str(pathlib.Path(sys.argv[2]).resolve());python=str(pathlib.Path(sys.argv[3]).resolve())
    assert h(archive.read_bytes())==ZIP
    with tempfile.TemporaryDirectory() as d:
        d=pathlib.Path(d)
        with zipfile.ZipFile(archive) as z:
            assert len(z.infolist())==1239 and sum(i.file_size for i in z.infolist())==3482600
            assert len(set(z.namelist()))==len(z.namelist())
            for i in z.infolist():
                assert not i.filename.startswith("/") and ".." not in i.filename.split("/") and not i.is_dir() and (i.external_attr>>16)&0o170000!=0o120000
            z.extractall(d)
        original=d/"frozen219";assert h((original/"manifest.json").read_bytes())==PIN
        assert (d/"219-manifest.sha256").read_text().strip()==PIN
        verify_pair(original,PIN,True,exe,python)
        for case in ["deletion","truncation","signature","reorder","stale","addition"]:
            root=d/case;shutil.copytree(original,root);p=root/"manifest.json";m=json.loads(p.read_bytes());f="finality/00000048.finality.json"
            if case=="deletion":(root/f).unlink()
            elif case=="truncation":(root/f).write_bytes((root/f).read_bytes()[:10])
            elif case=="signature":
                x=json.loads((root/f).read_bytes());x["signature"]="0"*128;b=canonical(x)+b"\n";(root/f).write_bytes(b);m["files"][f]=h(b)
            elif case=="reorder":m["ordered_seals"][0],m["ordered_seals"][1]=m["ordered_seals"][1],m["ordered_seals"][0]
            elif case=="stale":m["finality_head"]["count"]=48
            elif case=="addition":(root/"unauthorized.json").write_text("{}")
            if case in {"signature","reorder","stale"}:
                p.write_bytes(canonical(m));verify_pair(root,h(p.read_bytes()),False,exe,python)
            else:verify_pair(root,PIN,False,exe,python)
        assert h(archive.read_bytes())==ZIP
        print("7 paired decisions; 14 runtime invocations; original ZIP preserved; HOLD")
if __name__=="__main__":main()
