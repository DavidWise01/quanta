import pathlib,sys,tempfile,os,subprocess,json
sys.path.insert(0,str(pathlib.Path(__file__).resolve().parents[1]/"alchemical-165r"))
from test_verify import fixture
from gate import qualify,canonical,sha
native=sys.argv[1]
with tempfile.TemporaryDirectory() as d:
    root=pathlib.Path(d)
    obj=fixture()
    obj["provenance"].update(baseline_sha256=sha(b"baseline"),observed_sha256=sha(b"observed"))
    def prepare():
        (root/"report.json").write_bytes(canonical(obj))
        (root/"context.json").write_bytes(canonical({"source":sha(canonical(obj["provenance"])),"workload":sha(canonical([r["workload_commitment"] for r in obj["results"]]))}))
        subprocess.run(["cargo","+1.85.1","test","--manifest-path","alchemical-167r/Cargo.toml","--test","fixture"],env={**os.environ,"NEON167_FIXTURE":d},check=True)
        return json.loads((root/"pins.json").read_bytes())
    (root/"baseline").write_bytes(b"baseline")
    (root/"observed").write_bytes(b"observed")
    pins=prepare()
    def check(p):
        return qualify(root/"report.json",root/"envelope.json",root/"baseline",root/"observed",p["anchor"],p["trust"],p["baseline"],p["observed"],native)
    r=check(pins)
    assert r["authority"]=="HOLD" and not r["mutation_authorized"] and r["samples"]==288
    def reject(p):
        try:check(p)
        except (ValueError,subprocess.CalledProcessError):return
        raise AssertionError("unexpected acceptance")
    (root/"baseline").write_bytes(b"tampered")
    reject(pins)
    (root/"baseline").write_bytes(b"baseline")
    obj["results"][0]["median_elapsed_ns"]["base-arena"]=999
    newpins=prepare()
    reject(pins)
    reject(newpins)
    print("four integration scenarios passed; synthetic evidence only")
