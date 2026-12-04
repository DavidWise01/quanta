import hashlib, json, sqlite3, tempfile, shutil
from pathlib import Path
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey, Ed25519PublicKey
from cryptography.hazmat.primitives.serialization import Encoding, PublicFormat

def enc(x): return json.dumps(x,sort_keys=True,separators=(',',':'),ensure_ascii=True).encode()
def h(x): return hashlib.sha256(enc(x)).hexdigest()
roles=('W1','W2','W3')
keys={r:Ed25519PrivateKey.from_private_bytes(hashlib.sha256(('PUBLIC TEST ONLY H476 '+r).encode()).digest()) for r in roles}
pubs={r:k.public_key().public_bytes(Encoding.Raw,PublicFormat.Raw).hex() for r,k in keys.items()}
K=h(['H477-enrollment',pubs]); genesis=h(['H477-genesis',K])
def sign(m): return {r:keys[r].sign(enc(['H477',r,m])).hex() for r in roles}
def init(path):
    with sqlite3.connect(path) as db:
        db.execute('CREATE TABLE enrollment (body TEXT NOT NULL)')
        db.execute('INSERT INTO enrollment VALUES (?)',(enc(pubs).decode(),))
        db.execute('CREATE TABLE ledger (seq INTEGER PRIMARY KEY, challenge TEXT UNIQUE NOT NULL, body TEXT NOT NULL, sigs TEXT NOT NULL, prev TEXT NOT NULL, head TEXT NOT NULL)')
def check_db(db, anchor):
    enrolled=db.execute('SELECT body FROM enrollment').fetchall()
    if len(enrolled)!=1: raise ValueError('enrollment')
    p=json.loads(enrolled[0][0])
    if set(p)!=set(roles) or len(set(p.values()))!=3 or h(['H477-enrollment',p])!=K: raise ValueError('enrollment')
    prev=genesis; n=0; seen=set()
    for seq,ch,body,sigs,old,head in db.execute('SELECT * FROM ledger ORDER BY seq'):
        m=json.loads(body); s=json.loads(sigs); n+=1
        if seq!=n or old!=prev or ch in seen or ch!=m[7] or not valid(m,s,p): raise ValueError('history')
        if head!=h(['H477-entry',K,seq,prev,ch,m,s]): raise ValueError('digest')
        seen.add(ch); prev=head
    if (n,prev)!=anchor: raise ValueError('highwater')
    return p,n,prev

def valid(m,s,p):
    try:
        if len(m)!=8 or m[6]!='H477' or m[5] not in ('ADMIT','HOLD') or set(s)!=set(roles): return False
        if any(type(x)!=int or x<0 for x in m[2:5]) or m[2]!=m[3]+m[4]: return False
        for r in roles: Ed25519PublicKey.from_public_bytes(bytes.fromhex(p[r])).verify(bytes.fromhex(s[r]),enc(['H477',r,m]))
        return True
    except Exception: return False

def inspect(path,anchor):
    try:
        with sqlite3.connect('file:'+str(path)+'?mode=ro',uri=True) as db: check_db(db,anchor)
        return True
    except Exception: return False

def consume(path,anchor,m,s,expected):
    try:
        with sqlite3.connect('file:'+str(path)+'?mode=rw',uri=True) as db:
            db.execute('PRAGMA synchronous=FULL'); db.execute('BEGIN IMMEDIATE')
            p,n,prev=check_db(db,anchor)
            if m!=expected or not valid(m,s,p): return None
            head=h(['H477-entry',K,n+1,prev,m[7],m,s])
            db.execute('INSERT INTO ledger VALUES (?,?,?,?,?,?)',(n+1,m[7],enc(m).decode(),enc(s).decode(),prev,head))
        return n+1,head
    except Exception: return None

def main():
    counts={}
    def ck(label,ok):
        assert ok,label
        counts[label]=counts.get(label,0)+1
    anchors=[('be1b9084e1afd947074b99ae570596d679536dba0cb1360845bc29e668b35291','25a3235122c4b249dd1d6f50d8160f51ad08013c1a14cf71564bd2ff1191f5be',267951,267932,19),('bca1530d14c00d8d31fe59058dad3fb2172c26fbfe64b7e7adf8d1e2bdbfcd8b','5cf5e2d270baf9d8781229c10545a204942d3d2f72f725256220583032fc496f',413751,413732,19)]
    with tempfile.TemporaryDirectory() as tmp:
        path=Path(tmp)/'live.db'; init(path); anchor=(0,genesis); snapshots=[]
        for i in range(38):
            snap=Path(tmp)/f'snapshot{i}.db'; shutil.copyfile(path,snap); snapshots.append((snap,anchor))
            m=[*anchors[i//19],'ADMIT','H477',h(['challenge',i])]; s=sign(m)
            ck('current_history',inspect(path,anchor)); ck('missing_witness',consume(path,anchor,m,{r:s[r] for r in roles[:2]},m) is None)
            alt=m.copy(); alt[7]=h(['substitute',i]); ck('expected_statement',consume(path,anchor,alt,sign(alt),m) is None)
            old=anchor; anchor=consume(path,anchor,m,s,m); ck('admission',anchor is not None and anchor[0]==i+1)
            ck('replay',consume(path,anchor,m,s,m) is None); ck('stale_anchor',not inspect(path,old)); ck('postcommit',inspect(path,anchor))
        for snap,old in snapshots:
            ck('historical_snapshot_valid',inspect(snap,old)); ck('rollback_rejected',not inspect(snap,anchor))
        for label,sql in [('enrollment_substitution',"UPDATE enrollment SET body='{}'"),('ledger_deletion','DELETE FROM ledger WHERE seq=19'),('digest_mutation',"UPDATE ledger SET head='bad' WHERE seq=19"),('signature_mutation',"UPDATE ledger SET sigs='{}' WHERE seq=19"),('challenge_mutation',"UPDATE ledger SET challenge='bad' WHERE seq=19")]:
            bad=Path(tmp)/'bad.db'; shutil.copyfile(path,bad)
            with sqlite3.connect(bad) as db: db.execute(sql)
            ck(label,not inspect(bad,anchor))
        ck('missing_database',not inspect(Path(tmp)/'missing.db',anchor))
        print(json.dumps({'checks':sum(counts.values()),'counts':counts,'enrollment':K,'genesis':genesis,'final':anchor,'public_keys':pubs},indent=2))
if __name__=='__main__': main()
