import importlib.util,json,sqlite3,tempfile
from pathlib import Path
spec=importlib.util.spec_from_file_location('h483',Path(__file__).with_name('rqt-975-verifier.py'))
p=importlib.util.module_from_spec(spec); spec.loader.exec_module(p); b=p.b

def step(l,a,root,row=None,probe=None):
    try:
        with b.db(a) as d:
            d.execute('PRAGMA busy_timeout=0'); d.execute('BEGIN IMMEDIATE')
            with b.db(l) as h:
                h.execute('PRAGMA busy_timeout=0'); h.execute('BEGIN IMMEDIATE')
                n,k,j,rows,intents,events=b.view(l,a)
                pairs=d.execute('SELECT c,j FROM enrollment ORDER BY c').fetchall()
                if b.h(['H481-root',pairs])!=root or not all(p.p.authorized(d,root,r) for r in intents): return 'HOLD'
                if probe: probe()
                if j==n==k and (j==0 or events[-1]==(j,'FINALIZE')):
                    if row is None: return 'FINALIZED'
                    if any(r[1]==row[1] for r in intents): return 'REPLAY'
                    if row[0]!=n+1 or row[2]!=(b.G if not n else rows[-1][3]) or not p.p.authorized(d,root,row): return 'HOLD'
                    d.execute('INSERT INTO intents VALUES (?,?,?,?,?)',row); d.execute('INSERT INTO events VALUES (?,?)',(j+1,'PREPARE')); return 'PREPARE'
                if row is not None: return 'HOLD'
                if k<j:
                    h.execute('INSERT INTO ledger VALUES (?,?,?,?,?)',intents[-1]); return 'COMMIT'
                if n<j:
                    d.execute('UPDATE anchor SET n=?,q=?',(j,intents[-1][3])); d.execute('INSERT INTO events VALUES (?,?)',(j,'ANCHOR')); return 'ANCHOR'
                d.execute('INSERT INTO events VALUES (?,?)',(j,'FINALIZE')); return 'FINALIZE'
    except (ValueError,sqlite3.Error,IndexError,TypeError): return 'HOLD'

def main():
    counts={}
    def ck(label,x):
        assert x,label; counts[label]=counts.get(label,0)+1
    for field in range(2):
        for i in range(19):
            with tempfile.TemporaryDirectory() as t:
                l,a=Path(t)/'h.db',Path(t)/'j.db'; row=b.signed(1,f'{field}-{i}',b.G,field); root=p.p.init(l,a,[row])
                for s,stage in enumerate(['PREPARE','COMMIT','ANCHOR','FINALIZE']):
                    req=row if s==0 else None; before=b.view(l,a)
                    for path in (a,l):
                        with sqlite3.connect(path,timeout=0) as lock:
                            lock.execute('BEGIN IMMEDIATE'); ck('contention_hold',step(l,a,root,req)=='HOLD')
                        ck('unchanged',b.view(l,a)==before)
                        with sqlite3.connect(a,timeout=0) as free: free.execute('BEGIN IMMEDIATE')
                        ck('jacobi_released',True)
                    def probe():
                        for path,sql in [(a,"UPDATE enrollment SET j='bad'"),(l,"DELETE FROM ledger")]:
                            try:
                                with sqlite3.connect(path,timeout=0) as d: d.execute(sql)
                            except sqlite3.OperationalError as ex: ck('writer_excluded','locked' in str(ex)); continue
                            raise AssertionError('write succeeded')
                    ck('advance',step(l,a,root,req,probe)==stage)
                ck('exact',b.view(l,a)[3]==[row]); ck('replay',step(l,a,root,row)=='REPLAY'); ck('idempotent',step(l,a,root)=='FINALIZED')
    print(json.dumps({'checks':sum(counts.values()),'counts':counts,'scenarios':38},sort_keys=True))
if __name__=='__main__': main()
