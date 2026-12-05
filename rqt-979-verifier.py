import importlib.util,json,sqlite3,tempfile,subprocess,sys,os,signal
from pathlib import Path
spec=importlib.util.spec_from_file_location('h486',Path(__file__).with_name('rqt-978-verifier.py'))
p=importlib.util.module_from_spec(spec); spec.loader.exec_module(p); b=p.b
STAGES=['PREPARE','COMMIT','ANCHOR','FINALIZE']
def kill(): os.kill(os.getpid(),signal.SIGKILL)
def main():
    counts={}
    def ck(label,v):
        assert v,label; counts[label]=counts.get(label,0)+1
    for field in range(2):
        for cut,stage in enumerate(STAGES):
            for pos in ('before','after'):
                with tempfile.TemporaryDirectory() as t:
                    l,a=Path(t)/'h.db',Path(t)/'j.db'; row=b.signed(1,f'{field}-{cut}-{pos}',b.G,field); root=p.p.p.p.init(l,a,[row])
                    for s in range(cut): ck('setup',p.step(l,a,root,row if s==0 else None)==STAGES[s])
                    before=b.view(l,a); req=row if cut==0 else None
                    proc=subprocess.run([sys.executable,__file__,'child',str(l),str(a),root,pos,stage],input=b.enc(req),capture_output=True,timeout=10)
                    ck('sigkill',proc.returncode==-signal.SIGKILL)
                    actual=b.view(l,a)
                    if pos=='before': ck('precommit_unchanged',actual==before)
                    else:
                        ck('postcommit_population',actual[:3]==[(0,0,1),(0,1,1),(1,1,1),(1,1,1)][cut])
                        ck('postcommit_event',actual[5][-1]==(1,['PREPARE','PREPARE','ANCHOR','FINALIZE'][cut]))
                        ck('postcommit_intent',actual[4]==[row])
                    start=cut+(pos=='after')
                    for s in range(start,4): ck('resume',p.step(l,a,root,row if s==0 else None)==STAGES[s])
                    ck('exact',b.view(l,a)[3]==[row]); ck('replay',p.step(l,a,root,row)=='REPLAY'); ck('idempotent',p.step(l,a,root)=='FINALIZED')
    print(json.dumps({'checks':sum(counts.values()),'counts':counts},sort_keys=True))
if __name__=='__main__':
    if len(sys.argv)>1:
        l,a,root,pos,stage=sys.argv[2:]; raw=json.load(sys.stdin); row=tuple(raw) if raw is not None else None
        result=p.step(Path(l),Path(a),root,row,kill if pos=='before' else None)
        if result==stage and pos=='after': kill()
        raise SystemExit(2)
    else: main()
