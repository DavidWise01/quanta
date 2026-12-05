"""H483: per-boundary enrollment validation under Jacobi write exclusion."""
import importlib.util, json, sqlite3, tempfile
from pathlib import Path
spec=importlib.util.spec_from_file_location('h482',Path(__file__).with_name('rqt-974-verifier.py'))
p=importlib.util.module_from_spec(spec); spec.loader.exec_module(p); b=p.b

def step(l,a,root,row=None,probe=None):
    try:
        with b.db(a) as d:
            d.execute('BEGIN IMMEDIATE')
            n,k,j,rows,intents,events=b.view(l,a)
            pairs=d.execute('SELECT c,j FROM enrollment ORDER BY c').fetchall()
            if b.h(['H481-root',pairs])!=root or not all(p.authorized(d,root,r) for r in intents): return 'HOLD'
            if j==n==k and (j==0 or events[-1]==(j,'FINALIZE')):
                if row is None: return 'FINALIZED'
                if any(r[1]==row[1] for r in intents): return 'REPLAY'
                if row[0]!=n+1 or row[2]!=(b.G if not n else rows[-1][3]) or not p.authorized(d,root,row): return 'HOLD'
                if probe: probe('PREPARE')
                d.execute('INSERT INTO intents VALUES (?,?,?,?,?)',row); d.execute('INSERT INTO events VALUES (?,?)',(j+1,'PREPARE')); return 'PREPARE'
            if row is not None: return 'HOLD'
            if k<j:
                if probe: probe('COMMIT')
                with b.db(l) as ledger: ledger.execute('INSERT INTO ledger VALUES (?,?,?,?,?)',intents[-1])
                return 'COMMIT'
            if n<j:
                if probe: probe('ANCHOR')
                d.execute('UPDATE anchor SET n=?,q=?',(j,intents[-1][3])); d.execute('INSERT INTO events VALUES (?,?)',(j,'ANCHOR')); return 'ANCHOR'
            if probe: probe('FINALIZE')
            d.execute('INSERT INTO events VALUES (?,?)',(j,'FINALIZE')); return 'FINALIZE'
    except (ValueError,sqlite3.Error,IndexError,TypeError): return 'HOLD'

def main():
    counts={}
    def ck(label,v):
        assert v,label; counts[label]=counts.get(label,0)+1
    stages=['PREPARE','COMMIT','ANCHOR','FINALIZE']
    for field in range(2):
        for i in range(19):
            for cut in range(4):
                with tempfile.TemporaryDirectory() as t:
                    l,a=Path(t)/'h.db',Path(t)/'j.db'; row=b.signed(1,f'{field}-{i}',b.G,field); root=p.init(l,a,[row])
                    def probe(stage):
                        try:
                            with sqlite3.connect(a,timeout=0) as d: d.execute("UPDATE enrollment SET j='bad'")
                        except sqlite3.OperationalError as ex: ck('lock_exclusion','locked' in str(ex)); return
                        raise AssertionError('write succeeded')
                    for s in range(cut): ck('advance',step(l,a,root,row if s==0 else None,probe)==stages[s])
                    before=b.view(l,a)
                    with b.db(a) as d: d.execute("UPDATE enrollment SET j='bad'")
                    ck('mutation_hold',step(l,a,root,row if cut==0 else None)=='HOLD')
                    ck('history_unchanged',b.view(l,a)==before)
                    ck('repeat_hold',step(l,a,root,row if cut==0 else None)=='HOLD')
                    ck('repeat_unchanged',b.view(l,a)==before)
    for field in range(2):
        for i in range(19):
            with tempfile.TemporaryDirectory() as t:
                l,a=Path(t)/'h.db',Path(t)/'j.db'; row=b.signed(1,f'normal-{field}-{i}',b.G,field); root=p.init(l,a,[row])
                for s,stage in enumerate(stages): ck('normal_advance',step(l,a,root,row if s==0 else None)==stage)
                ck('exact',b.view(l,a)[3]==[row]); ck('replay',step(l,a,root,row)=='REPLAY'); ck('idempotent',step(l,a,root)=='FINALIZED')
    print(json.dumps({'checks':sum(counts.values()),'counts':counts,'mutation_scenarios':152,'normal_scenarios':38},sort_keys=True))
if __name__=='__main__': main()
