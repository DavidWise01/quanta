# Cross-language parity against frozen 168R seal function.
import pathlib,sys,subprocess
sys.path.insert(0,str(pathlib.Path(__file__).resolve().parents[1]/"alchemical-168r"))
from gate168 import canonical,seal
binary=str(pathlib.Path(sys.argv[1]).resolve())
fields=("native_verifier","statistical_verifier","runtime_context","report","baseline","observed","source","workload","anchor","trust")
for i in range(64):
    r={k:f"{i*len(fields)+j:064x}" for j,k in enumerate(fields)}
    r.update(schema="ALCHEMICAL-168R:v1",samples=288,contrasts=48,status="RECONSTRUCTED_AND_SIGNATURES_VERIFIED",authority="HOLD",mutation_authorized=False,independent_custody="NOT_ESTABLISHED")
    native=subprocess.check_output([binary],input=canonical(r)).decode().strip()
    assert native==seal(r),(i,native,seal(r))
print("64 canonical receipt seal parity vectors passed")
