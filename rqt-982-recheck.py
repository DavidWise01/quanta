import hashlib as h,json,tempfile,sqlite3,copy
from pathlib import Path
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
R=('W1','W2','W3')
K={r:Ed25519PrivateKey.from_private_bytes(h.sha256(('PUBLIC TEST ONLY H476 '+r).encode()).digest()) for r in R}
P={r:k.public_key() for r,k in K.items()}
def enc(x): return json.dumps(x,sort_keys=True,separators=(',',':')).encode()
def sha(x): return h.sha256(x).hexdigest()
def payload(d,i): return h.shake_256(f'H489:{d}:{i}'.encode()).digest(3500)
def sign(m): return {r:K[r].sign(enc(['H490',r,m])).hex() for r in R}
def manifest(n,e,prev): return {'epoch':e,'prev':prev,'domains':{d:[[i,3500,sha(payload(d,i))] for i in range(n)] for d in ('H','J')}}
def verify(m,s,root,epoch,paths):
    try:
        if sha(enc(m))!=root or m['epoch']!=epoch or set(s)!=set(R) or set(m['domains'])!={'H','J'}: return False
        for r in R: P[r].verify(bytes.fromhex(s[r]),enc(['H490',r,m]))
        for d in ('H','J'):
            with sqlite3.connect(paths[d].resolve().as_uri()+'?mode=ro',uri=True) as db:
                rows=db.execute('SELECT id,payload FROM pages ORDER BY id').fetchall()
            if [[i,len(p),sha(p)] for i,p in rows]!=m['domains'][d]: return False
            if [i for i,_,_ in m['domains'][d]]!=list(range(len(rows))): return False
        return True
    except Exception: return False

def main():
    counts={}; roots=[]; prev='0'*64; prior=None
    def ck(k,v):
        assert v,k
        counts[k]=counts.get(k,0)+1
    with tempfile.TemporaryDirectory() as t:
        for epoch,n in enumerate((19,38,76),1):
            m=manifest(n,epoch,prev); s=sign(m); root=sha(enc(m)); roots.append(root)
            f=Path(t)/f'manifest{epoch}.json'; f.write_bytes(enc([m,s])); m,s=json.loads(f.read_bytes())
            paths={d:Path(t)/f'{d}{epoch}.db' for d in ('H','J')}
            for d,p in paths.items():
                with sqlite3.connect(p) as db:
                    db.execute('CREATE TABLE pages(id INTEGER PRIMARY KEY,payload BLOB)'); db.executemany('INSERT INTO pages VALUES (?,?)',[(i,payload(d,i)) for i in range(n)])
            ck('original',verify(m,s,root,epoch,paths))
            for d,p in paths.items():
                for kind in ('missing','duplicate','reorder','digest','domain'):
                    a=copy.deepcopy(m); v=a['domains'][d]
                    if kind=='missing': v.pop()
                    elif kind=='duplicate': v[1]=v[0]
                    elif kind=='reorder': v.reverse()
                    elif kind=='digest': v[0][2]='0'*64
                    else: a['domains'][d]=copy.deepcopy(a['domains']['H' if d=='J' else 'J'])
                    ck('resigned_manifest_denied',not verify(a,sign(a),root,epoch,paths))
                with sqlite3.connect(p) as db: db.execute('DELETE FROM pages WHERE id=0')
                ck('missing_row_denied',not verify(m,s,root,epoch,paths))
                with sqlite3.connect(p) as db: db.execute('INSERT INTO pages VALUES (?,?)',(0,payload(d,0)))
                ck('restored',verify(m,s,root,epoch,paths))
                with sqlite3.connect(p) as db: db.execute('UPDATE pages SET payload=? WHERE id=0',(payload('H' if d=='J' else 'J',0),))
                ck('cross_domain_denied',not verify(m,s,root,epoch,paths))
                with sqlite3.connect(p) as db: db.execute('UPDATE pages SET payload=? WHERE id=0',(payload(d,0),))
            for r in R:
                ck('missing_signature_denied',not verify(m,{k:v for k,v in s.items() if k!=r},root,epoch,paths))
                ck('wrong_signature_denied',not verify(m,{**s,r:s[R[(R.index(r)+1)%3]]},root,epoch,paths))
            ck('wrong_epoch_denied',not verify(m,s,root,epoch+1,paths))
            if prior: ck('rollback_denied',not verify(*prior,root,epoch,paths))
            prior=(m,s); prev=root
    print(json.dumps({'checks':sum(counts.values()),'counts':counts,'roots':roots,'rows':266},indent=2))
if __name__=='__main__': main()
