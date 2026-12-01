# ALCHEMICAL-161R — counterbalanced instrumented replay.
import subprocess, tempfile, pathlib, json, statistics, sys
binary = str(pathlib.Path(sys.argv[1]).resolve())
results=[]
with tempfile.TemporaryDirectory() as td:
    for index,n in enumerate((1,8,16,32,64,128,256,512)):
        root=str(pathlib.Path(td)/str(n))
        subprocess.run([binary,"generate",root,str(n)],check=True)
        pair={"arena":[],"stream":[]}
        for repeat in range(4):
            order=("arena","stream") if (index+repeat)%2==0 else ("stream","arena")
            for mode in order:
                timing=pathlib.Path(td)/"rss.txt"
                p=subprocess.run(["/usr/bin/time","-f","%M","-o",str(timing),binary,mode,root,str(n)],check=True,capture_output=True,text=True)
                r=json.loads(p.stdout)
                r["peak_rss_kib"]=int(timing.read_text().strip())
                r["repeat"]=repeat
                r["order"]=list(order)
                assert r["actual_loads"]==n
                assert r["peak_resident_objects"]==(n if mode=="arena" else 1)
                pair[mode].append(r)
        all_samples=pair["arena"]+pair["stream"]
        assert len({(s["inner"],s["outer"]) for s in all_samples})==1
        result={"population":n,"dual_head_parity":True}
        for mode,samples in pair.items():
            result[mode]={"samples":samples,**{"median_"+key:statistics.median(int(s[key]) for s in samples) for key in ("peak_rss_kib","elapsed_ns","peak_requested_bytes","peak_above_baseline_bytes","actual_loads","peak_resident_objects")}}
        results.append(result)
        print(json.dumps(result),flush=True)
pathlib.Path("benchmark-161r.json").write_text(json.dumps(results,indent=2)+"\n")
