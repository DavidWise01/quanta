import hashlib,json,sqlite3,tempfile,subprocess,sys,os,signal
from pathlib import Path
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
from cryptography.hazmat.primitives.serialization import Encoding,PublicFormat

def enc(x): return json.dumps(x,sort_keys=True,separators=(',',':')).encode()
def h(x): return hashlib.sha256(enc(x)).hexdigest()
ROLES=('W1','W2','W3')
KEYS={r:Ed25519PrivateKey.from_private_bytes(hashlib.sha256(('PUBLIC TEST ONLY H476 '+r).encode()).digest()) for r in ROLES}
PUB={r:k.public_key() for r,k in KEYS.items()}
K=h(['H477-enrollment',{r:k.public_bytes(Encoding.Raw,PublicFormat.Raw).hex() for r,k in PUB.items()}])
G=h(['H480-genesis',K])
ANCHORS=[('be1b9084e1afd947074b99ae570596d679536dba0cb1360845bc29e668b35291','25a3235122c4b249dd1d6f50d8160f51ad08013c1a14cf71564bd2ff1191f5be',267951,267932,19),('bca1530d14c00d8d31fe59058dad3fb2172c26fbfe64b7e7adf8d1e2bdbfcd8b','5cf5e2d270baf9d8781229c10545a204942d3d2f72f725256220583032fc496f',413751,413732,19)]
def signed(n,c,prev,field=0):
    m=['H480',K,n,c,prev,*ANCHORS[field],'ADMIT']
    return pack(m)
def pack(m):
    s={r:KEYS[r].sign(enc([r,m])).hex() for r in ROLES}
    return (m[2],m[3],m[4],h([m,s]),enc([m,s]).decode())
def valid(row):
    try:
        n,c,p,q,raw=row; m,s=json.loads(raw)
        if len(m)!=11 or m[:5]!=['H480',K,n,c,p] or set(s)!=set(ROLES) or q!=h([m,s]): return False
        if tuple(m[5:10]) not in ANCHORS or m[10]!='ADMIT': return False
        if any(type(x) is not int or x<0 for x in m[7:10]) or m[7]!=m[8]+m[9]: return False
        for r in ROLES: PUB[r].verify(bytes.fromhex(s[r]),enc([r,m]))
        return True
    except Exception: return False

def db(p):
    d=sqlite3.connect(p); d.execute('PRAGMA synchronous=FULL'); return d
def init(l,a):
    for path,table in [(l,'ledger'),(a,'intents')]:
        with db(path) as d: d.execute(f'CREATE TABLE {table} (n INTEGER PRIMARY KEY,c TEXT UNIQUE,p TEXT,q TEXT,s TEXT)')
    with db(a) as d:
        d.execute('CREATE TABLE anchor (n INTEGER,q TEXT)'); d.execute('INSERT INTO anchor VALUES (0,?)',(G,)); d.execute('CREATE TABLE events (n INTEGER,stage TEXT,UNIQUE(n,stage))')
def view(l,a):
    with db(l) as d: rows=d.execute('SELECT * FROM ledger ORDER BY n').fetchall()
    with db(a) as d:
        anchors=d.execute('SELECT * FROM anchor').fetchall(); intents=d.execute('SELECT * FROM intents ORDER BY n').fetchall(); events=d.execute('SELECT * FROM events ORDER BY rowid').fetchall()
    prev=G
    for i,row in enumerate(intents,1):
        if row[0]!=i or row[2]!=prev or not valid(row): raise ValueError('intent')
        prev=row[3]
    if rows!=intents[:len(rows)] or len(anchors)!=1: raise ValueError('ledger')
    n,head=anchors[0]; k=len(rows); j=len(intents)
    if not 0<=n<=k<=j<=n+1 or head!=(G if n==0 else rows[n-1][3]): raise ValueError('anchor')
    expected=[]
    for i in range(1,j+1):
        expected.append((i,'PREPARE'))
        if i<=n: expected.append((i,'ANCHOR'))
        if i<j: expected.append((i,'FINALIZE'))
    if events!=expected and not (j==n and j>0 and events==expected+[(j,'FINALIZE')]): raise ValueError('events')
    return n,k,j,rows,intents,events

def cut(stage,stop):
    if stage==stop: os.kill(os.getpid(),signal.SIGKILL)
def advance(l,a,row=None,stop=None):
    try:
        n,k,j,rows,intents,events=view(l,a)
        if j==n==k and (j==0 or events[-1]==(j,'FINALIZE')):
            if row is None: return 'FINALIZED'
            if any(r[1]==row[1] for r in intents): return 'REPLAY'
            if row[0]!=n+1 or row[2]!=(G if n==0 else rows[-1][3]) or not valid(row): return 'HOLD'
            with db(a) as d:
                d.execute('INSERT INTO intents VALUES (?,?,?,?,?)',row); d.execute('INSERT INTO events VALUES (?,?)',(n+1,'PREPARE'))
            cut('PREPARE',stop); j+=1; intents.append(row)
        elif row is not None: return 'HOLD'
        if k<j:
            with db(l) as d: d.execute('INSERT INTO ledger VALUES (?,?,?,?,?)',intents[-1])
            cut('COMMIT',stop)
        if n<j:
            with db(a) as d:
                d.execute('UPDATE anchor SET n=?,q=?',(j,intents[-1][3])); d.execute('INSERT INTO events VALUES (?,?)',(j,'ANCHOR'))
            cut('ANCHOR',stop)
        with db(a) as d: d.execute('INSERT INTO events VALUES (?,?)',(j,'FINALIZE'))
        return 'FINALIZED'
    except (ValueError,sqlite3.Error,IndexError,TypeError): return 'HOLD'

def main():
    counts={}
    def ck(label,x):
        assert x,label; counts[label]=counts.get(label,0)+1
    for i in range(6):
        for stage in ['PREPARE','COMMIT','ANCHOR']:
            with tempfile.TemporaryDirectory() as t:
                l,a=Path(t)/'h.db',Path(t)/'j.db'; init(l,a)
                seed=signed(1,'seed',G); ck('seed',advance(l,a,seed)=='FINALIZED'); row=signed(2,str(i),seed[3],i%2)
                p=subprocess.run([sys.executable,__file__,'child',str(l),str(a),stage],input=enc(row),capture_output=True,timeout=8)
                ck('sigkill',p.returncode==-signal.SIGKILL)
                ck('boundary',view(l,a)[:3]=={'PREPARE':(1,1,2),'COMMIT':(1,2,2),'ANCHOR':(2,2,2)}[stage])
                ck('competing',advance(l,a,signed(2,'other',seed[3]))=='HOLD')
                ck('recover',advance(l,a)=='FINALIZED'); ck('idempotent',advance(l,a)=='FINALIZED'); ck('replay',advance(l,a,row)=='REPLAY')
                ck('exact_intent',view(l,a)[3][-1]==row)
                m,s=json.loads(row[4]); ck('resource_conservation',m[7]==m[8]+m[9]); ck('original_anchor',tuple(m[5:10])==ANCHORS[i%2])
                for pos in [5,6,7,8,9,10]:
                    bad=m.copy(); bad[pos]=bad[pos]+1 if type(bad[pos]) is int else bad[pos]+'x'
                    ck('resigned_resource_mutation',not valid(pack(bad)))
                with db(a) as d: d.execute("UPDATE intents SET s='{}' WHERE n=2")
                ck('signature_mutation',advance(l,a)=='HOLD')
    print(json.dumps({'checks':sum(counts.values()),'counts':counts,'enrollment':K,'genesis':G},indent=2))
if __name__=='__main__':
    if len(sys.argv)>1: print(advance(Path(sys.argv[2]),Path(sys.argv[3]),tuple(json.load(sys.stdin)),sys.argv[4]))
    else: main()
