"""H485: reproduce release-window counterexample and qualify a single attached transaction."""
import importlib.util,json,sqlite3,tempfile
from pathlib import Path
spec=importlib.util.spec_from_file_location('h484',Path(__file__).with_name('rqt-976-verifier.py'))
p=importlib.util.module_from_spec(spec); spec.loader.exec_module(p); b=p.b

def legacy_window(l,a):
    with b.db(a) as d:
        d.execute('BEGIN IMMEDIATE')
        with b.db(l) as h:
            h.execute('BEGIN IMMEDIATE')
            n,k,j,rows,intents,events=b.view(l,a)
            assert (n,k,j)==(0,1,1)
            d.execute('UPDATE anchor SET n=?,q=?',(j,intents[-1][3]))
            d.execute('INSERT INTO events VALUES (?,?)',(j,'ANCHOR'))
        with sqlite3.connect(l,timeout=0) as competitor:
            competitor.execute('DELETE FROM ledger')
    return 'ANCHOR'

def attached_anchor(l,a,root,probe):
    d=sqlite3.connect(a,timeout=0)
    try:
        d.execute('ATTACH DATABASE ? AS hilbert',(str(l),))
        for schema in ('main','hilbert'):
            if d.execute(f'PRAGMA {schema}.journal_mode').fetchone()[0]!='delete': return 'HOLD'
            d.execute(f'PRAGMA {schema}.synchronous=FULL')
        d.execute('BEGIN IMMEDIATE')
        n,k,j,rows,intents,events=b.view(l,a)
        pairs=d.execute('SELECT c,j FROM enrollment ORDER BY c').fetchall()
        if b.h(['H481-root',pairs])!=root or not all(p.p.p.authorized(d,root,r) for r in intents) or (n,k,j)!=(0,1,1): return 'HOLD'
        d.execute('UPDATE anchor SET n=?,q=?',(j,intents[-1][3]))
        d.execute('INSERT INTO events VALUES (?,?)',(j,'ANCHOR'))
        probe()
        d.commit(); return 'ANCHOR'
    except (sqlite3.Error,ValueError,IndexError,TypeError): return 'HOLD'
    finally: d.close()

def main():
    counts={}
    def ck(label,v):
        assert v,label; counts[label]=counts.get(label,0)+1
    for field in range(2):
        for i in range(19):
            for mode in ('legacy','attached'):
                with tempfile.TemporaryDirectory() as t:
                    l,a=Path(t)/'h.db',Path(t)/'j.db'; row=b.signed(1,f'{field}-{i}',b.G,field); root=p.p.p.init(l,a,[row])
                    ck('prepare',p.step(l,a,root,row)=='PREPARE'); ck('commit',p.step(l,a,root)=='COMMIT')
                    if mode=='legacy':
                        ck('legacy_false_success',legacy_window(l,a)=='ANCHOR')
                        ck('legacy_detected_on_next_step',p.step(l,a,root)=='HOLD')
                        with sqlite3.connect(a) as d: ck('legacy_anchor_advanced',d.execute('SELECT n FROM anchor').fetchone()[0]==1)
                        with sqlite3.connect(l) as d: ck('legacy_ledger_missing',d.execute('SELECT count(*) FROM ledger').fetchone()[0]==0)
                    else:
                        def probe():
                            for path,sql in [(l,'DELETE FROM ledger'),(a,"UPDATE enrollment SET j='bad'")]:
                                try:
                                    with sqlite3.connect(path,timeout=0) as other: other.execute(sql)
                                except sqlite3.OperationalError as ex: ck('attached_writer_blocked','locked' in str(ex)); continue
                                raise AssertionError('unexpected write')
                        ck('attached_anchor',attached_anchor(l,a,root,probe)=='ANCHOR')
                        ck('attached_consistent',b.view(l,a)[:3]==(1,1,1))
                        ck('finalize',p.step(l,a,root)=='FINALIZE'); ck('exact',b.view(l,a)[3]==[row]); ck('replay',p.step(l,a,root,row)=='REPLAY')
    print(json.dumps({'checks':sum(counts.values()),'counts':counts},sort_keys=True))
if __name__=='__main__': main()
