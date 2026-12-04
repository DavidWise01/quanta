import hashlib, json, sqlite3, subprocess, sys, tempfile
from pathlib import Path
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey, Ed25519PublicKey
from cryptography.exceptions import InvalidSignature
from cryptography.hazmat.primitives.serialization import Encoding, PublicFormat

def canonical(x): return json.dumps(x,separators=(',',':'),ensure_ascii=True).encode()
def digest(x): return hashlib.sha256(canonical(x)).hexdigest()
ROLES=('W1','W2','W3')
def fixtures():
    return {r:Ed25519PrivateKey.from_private_bytes(hashlib.sha256(('PUBLIC TEST ONLY H476 '+r).encode()).digest()) for r in ROLES}
def message(role,m): return canonical(['H476-Ed25519-v1',role,m])
def claims(m,keys): return {r:keys[r].sign(message(r,m)).hex() for r in ROLES}
def consume(path,m,sigs,public,expected):
    try:
        if m!=expected or len(m)!=8 or m[6]!='H476' or m[5] not in ('ADMIT','HOLD'): return False
        if any(type(x) is not int or x<0 for x in m[2:5]) or m[2]!=m[3]+m[4]: return False
        if set(sigs)!=set(ROLES) or set(public)!=set(ROLES) or len(set(public.values()))!=3: return False
        for r in ROLES: Ed25519PublicKey.from_public_bytes(bytes.fromhex(public[r])).verify(bytes.fromhex(sigs[r]),message(r,m))
    except (ValueError,TypeError,KeyError,InvalidSignature): return False
    with sqlite3.connect(path,timeout=10) as db:
        db.execute('PRAGMA synchronous=FULL')
        db.execute('CREATE TABLE IF NOT EXISTS consumed (challenge TEXT PRIMARY KEY, commitment TEXT NOT NULL)')
        try: db.execute('INSERT INTO consumed VALUES (?,?)',(m[7],digest(m)))
        except sqlite3.IntegrityError: return False
    return True

def main():
    keys=fixtures(); public={r:k.public_key().public_bytes(Encoding.Raw,PublicFormat.Raw).hex() for r,k in keys.items()}
    anchors=[('be1b9084e1afd947074b99ae570596d679536dba0cb1360845bc29e668b35291','25a3235122c4b249dd1d6f50d8160f51ad08013c1a14cf71564bd2ff1191f5be',267951,267932,19),('bca1530d14c00d8d31fe59058dad3fb2172c26fbfe64b7e7adf8d1e2bdbfcd8b','5cf5e2d270baf9d8781229c10545a204942d3d2f72f725256220583032fc496f',413751,413732,19)]
    counts={}
    def check(label,x):
        assert x,label
        counts[label]=counts.get(label,0)+1
    with tempfile.TemporaryDirectory() as tmp:
        path=str(Path(tmp)/'registry.db')
        def child(m,sigs,pub,expected):
            return subprocess.check_output([sys.executable,__file__,'consume',path],input=canonical([m,sigs,pub,expected])).strip()==b'true'
        for i,a in enumerate(anchors):
            for j in range(19):
                m=[*a,'ADMIT','H476',digest(['challenge',i,j])]; s=claims(m,keys)
                check('missing',not consume(path,m,{r:s[r] for r in ROLES[:2]},public,m))
                check('wrong_key',not consume(path,m,s,{**public,'W1':public['W2']},m))
                check('wrong_signature',not consume(path,m,{**s,'W1':s['W2']},public,m))
                for k in (0,1,2,3,4,5,7):
                    alt=m.copy(); alt[k]=alt[k]+1 if type(alt[k]) is int else alt[k]+'x'
                    check('conflicting_statement',not consume(path,alt,claims(alt,keys),public,m))
                check('first_admission',consume(path,m,s,public,m))
                check('restart_replay',not (child(m,s,public,m) if j==0 else consume(path,m,s,public,m)))
        with sqlite3.connect(path) as db: check('registry_count',db.execute('SELECT count(*) FROM consumed').fetchone()[0]==38)
        m=[*anchors[0],'ADMIT','H476',digest(['race'])]; s=claims(m,keys); payload=canonical([m,s,public,m]); procs=[subprocess.Popen([sys.executable,__file__,'consume',path],stdin=subprocess.PIPE,stdout=subprocess.PIPE) for _ in range(3)]; outcomes=[p.communicate(payload)[0].strip() for p in procs];check('concurrent_single_admission',outcomes.count(b'true')==1 and outcomes.count(b'false')==2)
    print(json.dumps({'checks':sum(counts.values()),'counts':counts,'public_keys':public},indent=2))
if __name__=='__main__':
    if len(sys.argv)>1:
        m,s,p,e=json.load(sys.stdin); print(json.dumps(consume(sys.argv[2],m,s,p,e)))
    else: main()
