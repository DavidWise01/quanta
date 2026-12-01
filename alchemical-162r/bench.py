# ALCHEMICAL-162R — balanced four-path parity matrix. .dlw
import subprocess,tempfile,pathlib,json,statistics,sys
binary=str(pathlib.Path(sys.argv[1]).resolve())
modes=["original-arena","arena","original-stream","stream"]
results=[]
with tempfile.TemporaryDirectory() as td:
    for index,n in enumerate((1,8,16,32,64,128,256,512)):
        root=str(pathlib.Path(td)/str(n))
        subprocess.run([binary,"generate",root,str(n)],check=True)
        groups={m:[] for m in modes}
        for repeat in range(4):
            shift=(index+repeat)%4
            order=modes[shift:]+modes[:shift]
            for mode in order:
                timing=pathlib.Path(td)/"rss.txt"
                p=subprocess.run(["/usr/bin/time","-f","%M","-o",str(timing),binary,mode,root,str(n)],check=True,capture_output=True,text=True)
                r=json.loads(p.stdout)
                r["peak_rss_kib"]=int(timing.read_text().strip())
                r["repeat"]=repeat
                r["order"]=order
                assert r["population"]==n and r["mode"]==mode and r["authority"]=="HOLD"
                if mode in ("arena","stream"):
                    assert r["actual_loads"]==n
                    assert r["peak_resident_objects"]==(n if mode=="arena" else 1)
                else:
                    assert r["actual_loads"] is None and r["peak_resident_objects"] is None
                groups[mode].append(r)
        samples=[s for group in groups.values() for s in group]
        assert len({(s["inner"],s["outer"]) for s in samples})==1
        result={"population":n,"four_path_parity":True}
        for mode,group in groups.items():
            result[mode]={"samples":group,**{"median_"+key:statistics.median(int(s[key]) for s in group) for key in ("peak_rss_kib","elapsed_ns","peak_requested_bytes","peak_above_baseline_bytes")}}
        results.append(result)
        print(json.dumps(result),flush=True)
pathlib.Path("benchmark-162r.json").write_text(json.dumps(results,indent=2)+"\n")
