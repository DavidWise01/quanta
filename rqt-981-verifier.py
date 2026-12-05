import sqlite3, tempfile, subprocess, sys, os, signal, hashlib, json
from pathlib import Path

def payload(domain,i):
    return hashlib.shake_256(f'H489:{domain}:{i}'.encode()).digest(3500)
def digest(rows):
    h=hashlib.sha256()
    for i,p in rows: h.update(i.to_bytes(8,'big')); h.update(len(p).to_bytes(4,'big')); h.update(p)
    return h.hexdigest()
def read(p):
    with sqlite3.connect(p) as d: return d.execute('SELECT id,payload FROM pages ORDER BY id').fetchall()
def child(a,l,size,mode):
    d=sqlite3.connect(a); d.execute('ATTACH DATABASE ? AS h',(str(l),))
    for s in ('main','h'):
        d.execute(f'PRAGMA {s}.synchronous=FULL'); d.execute(f'PRAGMA {s}.cache_size=5')
    d.execute('BEGIN IMMEDIATE')
    for s,domain in [('main','J'),('h','H')]:
        d.executemany(f'UPDATE {s}.pages SET payload=? WHERE id=?',[(payload(domain,i),i) for i in range(size)])
    print(json.dumps([Path(str(p)+'-journal').stat().st_size for p in (a,l)]),flush=True)
    if mode=='commit': d.commit()
    os.kill(os.getpid(),signal.SIGKILL)
def main():
    counts={}; observations=[]
    def ck(k,v):
        assert v,k; counts[k]=counts.get(k,0)+1
    for size in (19,38,76):
        for mode in ('abort','commit'):
            with tempfile.TemporaryDirectory() as t:
                a,l=Path(t)/'j.db',Path(t)/'h.db'
                expected={domain:[(i,payload(domain,i)) for i in range(size)] for domain in ('J','H')}
                initial=[(i,bytes(3500)) for i in range(size)]
                for p in (a,l):
                    with sqlite3.connect(p) as d:
                        d.execute('PRAGMA page_size=4096'); d.execute('PRAGMA journal_mode=DELETE'); d.execute('CREATE TABLE pages(id INTEGER PRIMARY KEY,payload BLOB)'); d.executemany('INSERT INTO pages VALUES (?,?)',initial)
                old=[hashlib.sha256(p.read_bytes()).hexdigest() for p in (a,l)]
                r=subprocess.run([sys.executable,__file__,'child',str(a),str(l),str(size),mode],capture_output=True,timeout=10)
                ck('sigkill',r.returncode==-signal.SIGKILL)
                journals=json.loads(r.stdout); obs={'size':size,'mode':mode,'journals':journals,'expected':{},'recovered':{}}
                for p,domain,o,j in zip((a,l),('J','H'),old,journals):
                    target=initial if mode=='abort' else expected[domain]
                    ck('journal_observed',j>512)
                    ck('journal_presence',Path(str(p)+'-journal').exists()==(mode=='abort'))
                    actual=read(p)
                    ck('population',len(actual)==size)
                    for x,y in zip(actual,target): ck('exact_row',x==y)
                    ck('digest',digest(actual)==digest(target))
                    ck('file_fingerprint',(hashlib.sha256(p.read_bytes()).hexdigest()==o)==(mode=='abort'))
                    ck('journal_removed',not Path(str(p)+'-journal').exists())
                    with sqlite3.connect(p) as d: ck('integrity',d.execute('PRAGMA integrity_check').fetchone()[0]=='ok')
                    obs['expected'][domain]=digest(target); obs['recovered'][domain]=digest(actual)
                    if mode=='commit':
                        with sqlite3.connect(p) as d: d.execute('UPDATE pages SET payload=? WHERE id=0',(expected['H' if domain=='J' else 'J'][0][1],))
                        ck('substitution_denied',digest(read(p))!=digest(target))
                        with sqlite3.connect(p) as d: ck('substitution_structurally_valid',d.execute('PRAGMA integrity_check').fetchone()[0]=='ok')
                observations.append(obs)
    print(json.dumps({'checks':sum(counts.values()),'counts':counts,'observations':observations},indent=2))
if __name__=='__main__':
    if len(sys.argv)>1: child(Path(sys.argv[2]),Path(sys.argv[3]),int(sys.argv[4]),sys.argv[5])
    else: main()
