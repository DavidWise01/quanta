import importlib.util,json,sqlite3,tempfile
from pathlib import Path
spec=importlib.util.spec_from_file_location('h484',Path(__file__).with_name('rqt-976-verifier.py'))
p=importlib.util.module_from_spec(spec); spec.loader.exec_module(p); b=p.b

def step(l,a,root,row=None,probe=None):
    d=None
    try:
        d=sqlite3.connect(a,timeout=0)
        d.execute('ATTACH DATABASE ? AS hilbert',(str(l),))
        for schema in ('main','hilbert'):
            if d.execute(f'PRAGMA {schema}.journal_mode').fetchone()[0]!='delete': return 'HOLD'
            d.execute(f'PRAGMA {schema}.synchronous=FULL')
        d.execute('BEGIN IMMEDIATE')
        n,k,j,rows,intents,events=b.view(l,a)
        pairs=d.execute('SELECT c,j FROM enrollment ORDER BY c').fetchall()
        if b.h(['H481-root',pairs])!=root or not all(p.p.p.authorized(d,root,r) for r in intents): return 'HOLD'
        if j==n==k and (j==0 or events[-1]==(j,'FINALIZE')):
            if row is None: return 'FINALIZED'
            if any(r[1]==row[1] for r in intents): return 'REPLAY'
            if row[0]!=n+1 or row[2]!=(b.G if not n else rows[-1][3]) or not p.p.p.authorized(d,root,row): return 'HOLD'
            d.execute('INSERT INTO intents VALUES (?,?,?,?,?)',row); d.execute('INSERT INTO events VALUES (?,?)',(j+1,'PREPARE')); stage='PREPARE'
        elif row is not None: return 'HOLD'
        elif k<j:
            d.execute('INSERT INTO hilbert.ledger VALUES (?,?,?,?,?)',intents[-1]); stage='COMMIT'
        elif n<j:
            d.execute('UPDATE anchor SET n=?,q=?',(j,intents[-1][3])); d.execute('INSERT INTO events VALUES (?,?)',(j,'ANCHOR')); stage='ANCHOR'
        else:
            d.execute('INSERT INTO events VALUES (?,?)',(j,'FINALIZE')); stage='FINALIZE'
        if probe: probe()
        d.commit(); return stage
    except (ValueError,sqlite3.Error,IndexError,TypeError): return 'HOLD'
    finally:
        if d is not None: d.close()

def main():
    counts={}
    def ck(label,v):
        assert v,label; counts[label]=counts.get(label,0)+1
    for field in range(2):
        for i in range(19):
            with tempfile.TemporaryDirectory() as t:
                l,a=Path(t)/'h.db',Path(t)/'j.db'; row=b.signed(1,f'{field}-{i}',b.G,field); root=p.p.p.init(l,a,[row])
                for s,stage in enumerate(['PREPARE','COMMIT','ANCHOR','FINALIZE']):
                    req=row if s==0 else None; before=b.view(l,a)
                    def probe():
                        for path,sql in [(a,"UPDATE enrollment SET j='bad'"),(l,'DELETE FROM ledger')]:
                            try:
                                with sqlite3.connect(path,timeout=0) as d: d.execute(sql)
                            except sqlite3.OperationalError as ex: ck('writer_blocked','locked' in str(ex)); continue
                            raise AssertionError('write succeeded')
                    def abort(): raise ValueError('injected precommit abort')
                    ck('abort_hold',step(l,a,root,req,abort)=='HOLD'); ck('abort_unchanged',b.view(l,a)==before)
                    ck('advance',step(l,a,root,req,probe)==stage)
                    ck('population',b.view(l,a)[:3]==[(0,0,1),(0,1,1),(1,1,1),(1,1,1)][s])
                ck('exact',b.view(l,a)[3]==[row]); ck('replay',step(l,a,root,row)=='REPLAY'); ck('idempotent',step(l,a,root)=='FINALIZED')
                with sqlite3.connect(l) as d: d.execute('DELETE FROM ledger')
                ck('deletion_hold',step(l,a,root)=='HOLD')
    print(json.dumps({'checks':sum(counts.values()),'counts':counts},sort_keys=True))
if __name__=='__main__': main()
