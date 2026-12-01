import unittest,copy
from verify import verify,canonical,digest,POP,PATHS,summarize
P="a"*64;Q="b"*64;Z="c"*64
def fixture():
    results=[]
    for idx,n in enumerate(POP):
        g={}
        for k,label in enumerate(PATHS):
            g[label]=[]
            for i in range(6):
                shift=(idx+i)%6
                mode=label.split("-",1)[1]
                if not label.startswith("tracked-"): mode="original-"+mode
                r=dict(population=n,mode=mode,authority="HOLD",repeat=i,order=list(PATHS[shift:]+PATHS[:shift]),inner=Z,outer=Z,elapsed_ns=str(100+k+i),peak_rss_kib=100)
                if label.startswith("base-"):r["observer"]="none"
                else:r.update(allocation_baseline_bytes=10,peak_requested_bytes=20,peak_above_baseline_bytes=10,actual_loads=n if label.startswith("tracked-") else None,peak_resident_objects=(n if mode=="arena" else 1) if label.startswith("tracked-") else None)
                g[label].append(r)
        med={k:102.5+i for i,k in enumerate(PATHS)}
        delta={s:{"allocator_ns":2,"lifetime_ns":2} for s in ("arena","stream")}
        pairs={s+"_"+k:summarize([v]*6) for s in ("arena","stream") for k,v in (("allocator",2),("lifetime",2),("total",4))}
        w=[dict(path=k,bytes=1,sha256=Z) for k in sorted(["anchor","registry.jsonl"]+[f"{j:064x}.json" for j in range(n)])]
        results.append(dict(population=n,six_path_parity=True,median_elapsed_ns=med,median_differences=delta,paired_statistics=pairs,workload_manifest=w,workload_commitment=digest(canonical(w)),samples=g))
    return dict(schema="ALCHEMICAL-164R:v1",provenance=dict(baseline_sha256=P,observed_sha256=Q,authority="HOLD",profile="release",cargo_lock_sha256=Z),results=results)
class Adversarial(unittest.TestCase):
    @classmethod
    def setUpClass(cls):cls.base=fixture()
    def check(self,x):
        raw=canonical(x);return verify(raw,digest(raw),P,Q)
    def test_valid(self):self.assertEqual(self.check(self.base)["status"],"RECONSTRUCTED")
    def test_mutations(self):
        mutations=[
          (lambda x:x["results"][0]["samples"]["base-arena"].pop(),"SAMPLE_COUNT"),
          (lambda x:x["results"][0]["samples"]["base-arena"][1].update(repeat=0),"REPETITION"),
          (lambda x:x["results"][0]["median_elapsed_ns"].update({"base-arena":999}),"MEDIAN"),
          (lambda x:x["results"][0]["paired_statistics"]["arena_total"].update(bootstrap_percentile_95=[0,0]),"PAIRED_STATISTICS"),
          (lambda x:x["results"][0]["samples"]["base-arena"][0].update(inner=P),"HEAD_DIVERGENCE"),
          (lambda x:x["provenance"].update(baseline_sha256=Z),"EXECUTABLE_PIN"),
          (lambda x:x["results"][0].update(workload_commitment=P),"WORKLOAD_PIN"),
          (lambda x:x["results"][0]["samples"]["tracked-stream"][0].update(actual_loads=0),"LIFETIME")]
        for change,reason in mutations:
            with self.subTest(reason=reason):
                x=copy.deepcopy(self.base);change(x)
                with self.assertRaisesRegex(ValueError,reason):self.check(x)
    def test_pin(self):
        with self.assertRaisesRegex(ValueError,"REPORT_PIN"):verify(canonical(self.base),Z,P,Q)
    def test_duplicate(self):
        raw=b'{"a":1,"a":2}\n'
        with self.assertRaisesRegex(ValueError,"DUPLICATE_JSON_KEY"):verify(raw,digest(raw),P,Q)
if __name__=="__main__":unittest.main()
