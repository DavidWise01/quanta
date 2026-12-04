import importlib.util, json, sqlite3, tempfile, subprocess, sys, signal
from pathlib import Path
spec=importlib.util.spec_from_file_location('h481',Path(__file__).with_name('rqt-973-extension.py'))
e=importlib.util.module_from_spec(spec); spec.loader.exec_module(e); b=e.b

def init(l,a,rows):
    b.init(l,a); return e.enroll(a,rows)

def authorized(d,root,row):
    pairs=d.execute('SELECT c,j FROM enrollment ORDER BY c').fetchall()
    return b.valid(row) and b.h(['H481-root',pairs])==root and dict(pairs).get(row[1])==e.commitment(row)

def advance(l,a,root,row=None,stop=None,hook=None):
    # Single cooperating writer across storage domains. Each stage rechecks enrollment.
    try:
        with b.db(a) as d:
            d.execute('BEGIN IMMEDIATE')
            n,k,j,rows,intents,events=b.view(l,a)
            pairs=d.execute('SELECT c,j FROM enrollment ORDER BY c').fetchall()
            if b.h(['H481-root',pairs])!=root or not all(authorized(d,root,r) for r in intents): return 'HOLD'
            if j==n==k and (j==0 or events[-1]==(j,'FINALIZE')):
                if row is None: return 'FINALIZED'
                if any(r[1]==row[1] for r in intents): return 'REPLAY'
                if row[0]!=n+1 or row[2]!=(b.G if n==0 else rows[-1][3]) or not authorized(d,root,row): return 'HOLD'
                if hook: hook()
                b.cut('AUTHORIZE',stop)
                d.execute('INSERT INTO intents VALUES (?,?,?,?,?)',row)
                d.execute('INSERT INTO events VALUES (?,?)',(n+1,'PREPARE'))
            elif row is not None: return 'HOLD'
        b.cut('PREPARE',stop)
        # Existing H480 recovery performs the remaining persistent transitions.
        return b.advance(l,a,None,stop)
    except (ValueError,sqlite3.Error,IndexError,TypeError): return 'HOLD'

def main():
    counts={}
    def ck(label,x):
        assert x,label; counts[label]=counts.get(label,0)+1
    for field in range(2):
        for stage in ['AUTHORIZE','PREPARE','COMMIT','ANCHOR']:
            with tempfile.TemporaryDirectory() as t:
                l,a=Path(t)/'h.db',Path(t)/'j.db'; row=b.signed(1,'original',b.G,field); root=init(l,a,[row]); alt=b.signed(1,'original',b.G,1-field)
                ck('alternative_valid',b.valid(alt)); ck('alternative_denied',advance(l,a,root,alt)=='HOLD')
                def hook():
                    with sqlite3.connect(a,timeout=0) as other:
                        try: other.execute("UPDATE enrollment SET j='bad'")
                        except sqlite3.OperationalError as ex: ck('competing_write_blocked','locked' in str(ex)); return
                        raise AssertionError('competing write succeeded')
                # Probe write lock without leaving a prepared transaction.
                with b.db(a) as d:
                    d.execute('BEGIN IMMEDIATE'); ck('authorized_inside_lock',authorized(d,root,row)); hook()
                p=subprocess.run([sys.executable,__file__,'child',str(l),str(a),root,stage],input=b.enc(row),capture_output=True,timeout=8)
                ck('sigkill',p.returncode==-signal.SIGKILL)
                ck('boundary',b.view(l,a)[:3]=={'AUTHORIZE':(0,0,0),'PREPARE':(0,0,1),'COMMIT':(0,1,1),'ANCHOR':(1,1,1)}[stage])
                if stage=='AUTHORIZE': ck('retry',advance(l,a,root,row)=='FINALIZED')
                else: ck('recover',advance(l,a,root)=='FINALIZED')
                ck('exact',b.view(l,a)[3]==[row]); ck('replay',advance(l,a,root,row)=='REPLAY')
                with b.db(a) as d: d.execute("UPDATE enrollment SET j='bad'")
                ck('changed_enrollment',advance(l,a,root)=='HOLD')
    for field in range(2):
        with tempfile.TemporaryDirectory() as t:
            l,a=Path(t)/'h.db',Path(t)/'j.db'; row=b.signed(1,'original',b.G,field); root=init(l,a,[row]); alt=b.signed(1,'original',b.G,1-field)
            with b.db(a) as d:
                d.execute('INSERT INTO intents VALUES (?,?,?,?,?)',alt); d.execute("INSERT INTO events VALUES (1,'PREPARE')")
            ck('unsigned_authority_not_inherited',advance(l,a,root)=='HOLD'); ck('no_ledger_write',b.view(l,a)[1]==0)
    print(json.dumps({'checks':sum(counts.values()),'counts':counts},indent=2))
if __name__=='__main__':
    if len(sys.argv)>1: print(advance(Path(sys.argv[2]),Path(sys.argv[3]),sys.argv[4],tuple(json.load(sys.stdin)),sys.argv[5]))
    else: main()
