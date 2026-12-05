import hashlib,json,sqlite3,tempfile,copy
from pathlib import Path
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

def enc(x): return json.dumps(x,sort_keys=True,separators=(',',':')).encode()
def sha(x): return hashlib.sha256(x).hexdigest()
roles=('W1','W2','W3')
keys={r:Ed25519PrivateKey.from_private_bytes(hashlib.sha256(('PUBLIC TEST ONLY H476 '+r).encode()).digest()) for r in roles}
pubs={r:k.public_key() for r,k in keys.items()}
def payload(d,i): return hashlib.shake_256(f'H489:{d}:{i}'.encode()).digest(3500)
def manifest(epoch,n):
    return {'version':'H490','epoch':epoch,'domains':{d:[[i,3500,sha(payload(d,i))] for i in range(n)] for d in ('H','J')}}
def seal(m): return {'body':m,'sigs':{r:keys[r].sign(enc(['H490',r,m])).hex() for r in roles}}
def verify(path,expected,epoch,dbs):
    try:
        bundle=json.loads(path.read_bytes()); m=bundle['body']; s=bundle['sigs']
        if set(s)!=set(roles) or m['version']!='H490' or m['epoch']!=epoch or sha(enc(m))!=expected or set(m['domains'])!={'H','J'}: return False
        for r in roles: pubs[r].verify(bytes.fromhex(s[r]),enc(['H490',r,m]))
        for d in ('H','J'):
            rows=m['domains'][d]
            if not rows or [r[0] for r in rows]!=list(range(len(rows))): return False
            with sqlite3.connect(dbs[d].resolve().as_uri()+'?mode=ro',uri=True) as db:
                actual=[[i,len(p),sha(p)] for i,p in db.execute('SELECT id,payload FROM pages ORDER BY id')]
            if actual!=rows: return False
        return True
    except Exception: return False

def main():
    counts={}; roots={}
    def ck(k,v):
        assert v,k; counts[k]=counts.get(k,0)+1
    for epoch,n in enumerate((19,38,76),1):
        with tempfile.TemporaryDirectory() as t:
            p=Path(t)/'manifest.json'; dbs={d:Path(t)/(d+'.db') for d in ('H','J')}; m=manifest(epoch,n); root=sha(enc(m)); roots[str(n)]=root
            for d,db in dbs.items():
                with sqlite3.connect(db) as c:
                    c.execute('CREATE TABLE pages(id INTEGER PRIMARY KEY,payload BLOB)'); c.executemany('INSERT INTO pages VALUES (?,?)',[(i,payload(d,i)) for i in range(n)])
            p.write_bytes(enc(seal(m))); ck('original',verify(p,root,epoch,dbs))
            for d in ('H','J'):
                for kind in ('missing','duplicate','reorder','digest'):
                    a=copy.deepcopy(m); rows=a['domains'][d]
                    if kind=='missing': rows.pop()
                    if kind=='duplicate': rows[1]=rows[0][:]
                    if kind=='reorder': rows[0],rows[1]=rows[1],rows[0]
                    if kind=='digest': rows[0][2]='0'*64
                    p.write_bytes(enc(seal(a))); ck('resigned_manifest_denied',not verify(p,root,epoch,dbs)); ck('changed_root_semantic_denied',not verify(p,sha(enc(a)),epoch,dbs))
            a=copy.deepcopy(m); a['domains']['H'],a['domains']['J']=a['domains']['J'],a['domains']['H']; p.write_bytes(enc(seal(a))); ck('domain_swap',not verify(p,root,epoch,dbs)); ck('domain_swap_new_root',not verify(p,sha(enc(a)),epoch,dbs))
            old=manifest(epoch-1,n); p.write_bytes(enc(seal(old))); ck('rollback',not verify(p,root,epoch,dbs)); ck('epoch_gate',not verify(p,sha(enc(old)),epoch,dbs))
            for r in roles:
                a=seal(m); del a['sigs'][r]; p.write_bytes(enc(a)); ck('missing_witness',not verify(p,root,epoch,dbs))
            p.write_bytes(enc(seal(m)))
            for d,db in dbs.items():
                with sqlite3.connect(db) as c: c.execute('DELETE FROM pages WHERE id=0')
                ck('missing_db_row',not verify(p,root,epoch,dbs))
                with sqlite3.connect(db) as c: c.execute('INSERT INTO pages VALUES (?,?)',(0,payload(d,0)))
                ck('restored_fixture',verify(p,root,epoch,dbs))
            p.unlink(); ck('missing_manifest',not verify(p,root,epoch,dbs))
    print(json.dumps({'checks':sum(counts.values()),'counts':counts,'roots':roots},indent=2))
if __name__=='__main__': main()
