import importlib.util,json,copy,tempfile,sqlite3
from pathlib import Path
spec=importlib.util.spec_from_file_location('h490',Path(__file__).with_name('rqt-982-recheck.py'))
b=importlib.util.module_from_spec(spec); spec.loader.exec_module(b)
ZERO='0'*64

def verify(chain,paths,roots):
    if len(chain)!=len(roots): return False
    prev=ZERO
    for i,(m,s) in enumerate(chain):
        if m.get('prev')!=prev or not b.verify(m,s,roots[i],i+1,paths[i]): return False
        prev=b.sha(b.enc(m))
    return True

def main():
    counts={}
    def ck(k,v):
        assert v,k; counts[k]=counts.get(k,0)+1
    roots=json.loads(Path(__file__).with_name('rqt-982-results.json').read_text())['roots']
    chain=[]; paths=[]; prev=ZERO
    with tempfile.TemporaryDirectory() as t:
        for i,n in enumerate((19,38,76)):
            m=b.manifest(n,i+1,prev); prev=b.sha(b.enc(m)); ck('original_root',prev==roots[i]); chain.append((m,b.sign(m)))
            ps={d:Path(t)/f'{i}-{d}.db' for d in ('H','J')}; paths.append(ps)
            for d,p in ps.items():
                with sqlite3.connect(p) as db:
                    db.execute('CREATE TABLE pages(id INTEGER PRIMARY KEY,payload BLOB)'); db.executemany('INSERT INTO pages VALUES (?,?)',[(j,b.payload(d,j)) for j in range(n)])
        ck('full_chain',verify(chain,paths,roots))
        for i in range(3):
            ck('omitted_epoch',not verify(chain[:i]+chain[i+1:],paths,roots))
            for r in b.R:
                bad=copy.deepcopy(chain); del bad[i][1][r]; ck('missing_signature',not verify(bad,paths,roots))
            bad=copy.deepcopy(chain); bad[i][0]['prev']='f'*64; bad[i]=(bad[i][0],b.sign(bad[i][0])); ck('predecessor',not verify(bad,paths,roots))
            for d,p in paths[i].items():
                with sqlite3.connect(p) as db: db.execute('DELETE FROM pages WHERE id=0')
                ck('missing_row',not verify(chain,paths,roots))
                with sqlite3.connect(p) as db: db.execute('INSERT INTO pages VALUES (?,?)',(0,b.payload(d,0)))
                ck('restored',verify(chain,paths,roots))
        for i,j in [(0,1),(0,2),(1,2)]:
            bad=chain.copy(); bad[i],bad[j]=bad[j],bad[i]; ck('reorder',not verify(bad,paths,roots))
        # Re-signed branch retains identical data but changes predecessor of genesis.
        bad=[]; prev='f'*64
        for m,s in chain:
            m=copy.deepcopy(m); m['prev']=prev; prev=b.sha(b.enc(m)); bad.append((m,b.sign(m)))
        alt=[b.sha(b.enc(m)) for m,s in bad]
        for i,(m,s) in enumerate(bad): ck('branch_individual_valid',b.verify(m,s,alt[i],i+1,paths[i]))
        ck('branch_pinned_denied',not verify(bad,paths,roots)); ck('branch_genesis_denied',not verify(bad,paths,alt))
    print(json.dumps({'checks':sum(counts.values()),'counts':counts,'roots':roots},indent=2))
if __name__=='__main__': main()
