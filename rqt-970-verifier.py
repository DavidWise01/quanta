import hashlib,json,sqlite3,tempfile
from pathlib import Path

def h(x): return hashlib.sha256(json.dumps(x,separators=(',',':')).encode()).hexdigest()
G=h(['H478-genesis'])
def connect(p):
    db=sqlite3.connect(p); db.execute('PRAGMA synchronous=FULL'); return db

def init(l,a):
    with connect(l) as d: d.execute('CREATE TABLE ledger (n INTEGER PRIMARY KEY, challenge TEXT UNIQUE, prev TEXT, head TEXT)')
    with connect(a) as d:
        d.execute('CREATE TABLE anchor (n INTEGER, head TEXT)'); d.execute('INSERT INTO anchor VALUES (?,?)',(0,G))
        d.execute('CREATE TABLE intents (n INTEGER PRIMARY KEY, challenge TEXT UNIQUE, prev TEXT, head TEXT)')
        d.execute('CREATE TABLE events (n INTEGER, stage TEXT, UNIQUE(n,stage))')

def view(l,a):
    with connect(l) as d: rows=d.execute('SELECT * FROM ledger ORDER BY n').fetchall()
    with connect(a) as d:
        anchor=d.execute('SELECT * FROM anchor').fetchall(); intents=d.execute('SELECT * FROM intents ORDER BY n').fetchall(); events=d.execute('SELECT * FROM events ORDER BY rowid').fetchall()
    prev=G
    for i,row in enumerate(intents,1):
        n,c,p,q=row
        if n!=i or p!=prev or q!=h(['H478',n,c,p]): raise ValueError('intent ancestry')
        prev=q
    if rows!=intents[:len(rows)] or len(anchor)!=1: raise ValueError('ledger mismatch')
    n,head=anchor[0]; k=len(rows); j=len(intents)
    if not (0<=n<=k<=j<=n+1) or head!=(G if n==0 else rows[n-1][3]): raise ValueError('anchor mismatch')
    expected=[]
    for i in range(1,j+1):
        expected.append((i,'PREPARE'))
        if i<=n: expected.append((i,'ANCHOR'))
        if i<j: expected.append((i,'FINALIZE'))
    if events!=expected and not (j==n and j>0 and events==expected+[(j,'FINALIZE')]): raise ValueError('event mismatch')
    return n,k,j,rows,intents,events

def advance(l,a,challenge=None,stop=None):
    try:
        n,k,j,rows,intents,events=view(l,a)
        if j==n==k and (j==0 or events[-1]==(j,'FINALIZE')):
            if challenge is None: return 'FINALIZED'
            if any(r[1]==challenge for r in intents): return 'REPLAY'
            row=(n+1,challenge,G if n==0 else rows[-1][3],None); row=(*row[:3],h(['H478',*row[:3]]))
            with connect(a) as d:
                d.execute('INSERT INTO intents VALUES (?,?,?,?)',row); d.execute('INSERT INTO events VALUES (?,?)',(n+1,'PREPARE'))
            if stop=='PREPARE': return 'INTERRUPTED'
            j+=1; intents.append(row)
        elif challenge is not None: return 'HOLD'
        if k<j:
            with connect(l) as d: d.execute('INSERT INTO ledger VALUES (?,?,?,?)',intents[-1])
            if stop=='COMMIT': return 'INTERRUPTED'
        if n<j:
            with connect(a) as d:
                d.execute('UPDATE anchor SET n=?,head=?',(j,intents[-1][3])); d.execute('INSERT INTO events VALUES (?,?)',(j,'ANCHOR'))
            if stop=='ANCHOR': return 'INTERRUPTED'
        with connect(a) as d: d.execute('INSERT INTO events VALUES (?,?)',(j,'FINALIZE'))
        return 'FINALIZED'
    except (ValueError,sqlite3.Error,IndexError): return 'HOLD'

def main():
    checks=0
    def ck(v):
        nonlocal checks
        assert v; checks+=1
    for i in range(19):
        for stage in ['PREPARE','COMMIT','ANCHOR',None]:
            with tempfile.TemporaryDirectory() as t:
                l,a=Path(t)/'hilbert.db',Path(t)/'jacobi.db'; init(l,a)
                ck(advance(l,a,'seed')=='FINALIZED')
                c=f'challenge-{i}'
                ck(advance(l,a,c,stage)==('INTERRUPTED' if stage else 'FINALIZED'))
                if stage: ck(advance(l,a,'other')=='HOLD')
                ck(advance(l,a)=='FINALIZED'); ck(advance(l,a)=='FINALIZED'); ck(advance(l,a,c)=='REPLAY')
                ck(view(l,a)[:3]==(2,2,2))
                with connect(l) as d: d.execute('DELETE FROM ledger WHERE n=2')
                ck(advance(l,a)=='HOLD')
    print(json.dumps({'checks':checks,'cases':76,'interrupted':57,'normal':19,'rollback_rejections':76}))
if __name__=='__main__': main()
