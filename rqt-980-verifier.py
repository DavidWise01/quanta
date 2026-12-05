import sqlite3, tempfile, subprocess, sys, os, signal, hashlib, json
from pathlib import Path

def digest(p): return hashlib.sha256(p.read_bytes()).hexdigest()
def child(a,l,mode):
    d=sqlite3.connect(a)
    d.execute('ATTACH DATABASE ? AS h',(str(l),))
    for s in ('main','h'):
        d.execute(f'PRAGMA {s}.synchronous=FULL')
        d.execute(f'PRAGMA {s}.cache_size=5')
    d.execute('BEGIN IMMEDIATE')
    for s in ('main','h'): d.execute(f'UPDATE {s}.pages SET payload=randomblob(3500)')
    evidence=[{'journal_bytes':Path(str(p)+'-journal').stat().st_size,'database_changed':digest(p)!=old} for p,old in zip((a,l),json.loads(sys.argv[5]))]
    if mode=='commit': d.commit()
    print(json.dumps(evidence),flush=True)
    os.kill(os.getpid(),signal.SIGKILL)
def main():
    counts={}; observations=[]
    def ck(k,v):
        assert v,k; counts[k]=counts.get(k,0)+1
    for size in (19,38,76):
        for mode in ('abort','commit'):
            with tempfile.TemporaryDirectory() as t:
                a,l=Path(t)/'j.db',Path(t)/'h.db'
                for p in (a,l):
                    with sqlite3.connect(p) as d:
                        d.execute('PRAGMA page_size=4096'); d.execute('PRAGMA journal_mode=DELETE'); d.execute('CREATE TABLE pages(id INTEGER PRIMARY KEY,payload BLOB)'); d.executemany('INSERT INTO pages VALUES (?,zeroblob(3500))',[(i,) for i in range(size)])
                old=[digest(p) for p in (a,l)]
                r=subprocess.run([sys.executable,__file__,'child',str(a),str(l),mode,json.dumps(old)],capture_output=True,timeout=10)
                ck('sigkill',r.returncode==-signal.SIGKILL)
                ev=json.loads(r.stdout); observations.append({'rows_per_db':size,'mode':mode,'observed':ev})
                for p,o,e in zip((a,l),old,ev):
                    ck('journal_observed',e['journal_bytes']>512); ck('spill_observed',e['database_changed'])
                    ck('journal_presence_after_kill',Path(str(p)+'-journal').exists()==(mode=='abort'))
                    with sqlite3.connect(p) as d:
                        ck('integrity',d.execute('PRAGMA integrity_check').fetchone()[0]=='ok')
                        ck('row_population',d.execute('SELECT count(*) FROM pages').fetchone()[0]==size)
                        ck('logical_recovery',d.execute('SELECT count(*) FROM pages WHERE payload=zeroblob(3500)').fetchone()[0]==(size if mode=='abort' else 0))
                    ck('journal_removed',not Path(str(p)+'-journal').exists())
                    ck('byte_recovery',(digest(p)==o)==(mode=='abort'))
    print(json.dumps({'checks':sum(counts.values()),'counts':counts,'observations':observations},indent=2))
if __name__=='__main__':
    if len(sys.argv)>1: child(Path(sys.argv[2]),Path(sys.argv[3]),sys.argv[4])
    else: main()
