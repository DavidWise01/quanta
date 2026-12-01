# ALCHEMICAL-163R six-path observer interference qualification. .dlw
import subprocess,tempfile,pathlib,json,statistics,sys
baseline,observed=[str(pathlib.Path(x).resolve()) for x in sys.argv[1:3]]
paths=[("base-arena",baseline,"original-arena"),("base-stream",baseline,"original-stream"),("alloc-arena",observed,"original-arena"),("alloc-stream",observed,"original-stream"),("tracked-arena",observed,"arena"),("tracked-stream",observed,"stream")]
results=[]
with tempfile.TemporaryDirectory() as td:
    for index,n in enumerate((1,8,16,32,64,128,256,512)):
        root=str(pathlib.Path(td)/str(n))
        subprocess.run([baseline,"generate",root,str(n)],check=True)
        groups={p[0]:[] for p in paths}
        for repeat in range(6):
            shift=(index+repeat)%6
            order=paths[shift:]+paths[:shift]
            for label,binary,mode in order:
                timing=pathlib.Path(td)/"rss.txt"
                p=subprocess.run(["/usr/bin/time","-f","%M","-o",str(timing),binary,mode,root,str(n)],check=True,capture_output=True,text=True)
                r=json.loads(p.stdout)
                assert r["population"]==n and r["mode"]==mode and r["authority"]=="HOLD"
                if label.startswith("base-"): assert r["observer"]=="none" and "peak_requested_bytes" not in r
                if label.startswith("tracked-"): assert r["actual_loads"]==n and r["peak_resident_objects"]==(n if mode=="arena" else 1)
                if label.startswith("alloc-"): assert r["actual_loads"] is None
                r.update(peak_rss_kib=int(timing.read_text().strip()),repeat=repeat,order=[x[0] for x in order])
                groups[label].append(r)
        assert len({(r["inner"],r["outer"]) for g in groups.values() for r in g})==1
        med={k:statistics.median(int(r["elapsed_ns"]) for r in g) for k,g in groups.items()}
        deltas={s:{"allocator_ns":med["alloc-"+s]-med["base-"+s],"lifetime_ns":med["tracked-"+s]-med["alloc-"+s]} for s in ("arena","stream")}
        results.append({"population":n,"six_path_parity":True,"median_elapsed_ns":med,"median_differences":deltas,"samples":groups})
        print(json.dumps(results[-1]),flush=True)
pathlib.Path("benchmark-163r.json").write_text(json.dumps(results,indent=2)+"\n")
