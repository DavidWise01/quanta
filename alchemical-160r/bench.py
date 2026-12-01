# ALCHEMICAL-160R — isolated Linux RSS benchmark
import subprocess, tempfile, pathlib, json, statistics, sys
binary = str(pathlib.Path(sys.argv[1]).resolve())
results = []
with tempfile.TemporaryDirectory() as td:
    for n in (1,8,16,32,64,128,256,512):
        root = str(pathlib.Path(td)/str(n))
        subprocess.run([binary,"generate",root,str(n)],check=True)
        pair = {}
        for mode in ("arena","stream"):
            samples = []
            for repeat in range(3):
                timing = pathlib.Path(td)/"rss.txt"
                p = subprocess.run(["/usr/bin/time","-f","%M","-o",str(timing),binary,mode,root,str(n)],check=True,capture_output=True,text=True)
                r = json.loads(p.stdout)
                r["peak_rss_kib"] = int(timing.read_text().strip())
                samples.append(r)
            assert len({(s["inner"],s["outer"]) for s in samples}) == 1
            pair[mode] = {"samples":samples,"median_rss_kib":statistics.median(s["peak_rss_kib"] for s in samples),"median_elapsed_ns":statistics.median(int(s["elapsed_ns"]) for s in samples)}
        assert (pair["arena"]["samples"][0]["inner"],pair["arena"]["samples"][0]["outer"]) == (pair["stream"]["samples"][0]["inner"],pair["stream"]["samples"][0]["outer"])
        results.append({"population":n,"dual_head_parity":True,**pair})
        print(json.dumps(results[-1]),flush=True)
pathlib.Path("benchmark-160r.json").write_text(json.dumps(results,indent=2)+"\n")
