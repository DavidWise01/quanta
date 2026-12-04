"""H481: request-specific frozen enrollment over H480 signed intent fixtures."""
import importlib.util, json, sqlite3, tempfile
from pathlib import Path
spec=importlib.util.spec_from_file_location('h480',Path(__file__).with_name('rqt-972-verifier.py'))
b=importlib.util.module_from_spec(spec); spec.loader.exec_module(b)

def commitment(row):
    m,_=json.loads(row[4]); return b.h(['H481-enrollment',m[3],*m[5:]])

def enroll(path, rows):
    pairs=sorted((r[1],commitment(r)) for r in rows)
    if len(set(c for c,_ in pairs))!=len(pairs) or not all(b.valid(r) for r in rows): raise ValueError('enrollment')
    with sqlite3.connect(path) as d:
        d.execute('CREATE TABLE enrollment(c TEXT PRIMARY KEY,j TEXT NOT NULL)')
        d.executemany('INSERT INTO enrollment VALUES (?,?)',pairs)
    return b.h(['H481-root',pairs])

def authorize(path, root, row):
    try:
        if not b.valid(row): return False
        with sqlite3.connect(path.resolve().as_uri()+'?mode=ro',uri=True) as d:
            pairs=d.execute('SELECT c,j FROM enrollment ORDER BY c').fetchall()
        return b.h(['H481-root',pairs])==root and dict(pairs).get(row[1])==commitment(row)
    except Exception: return False

def main():
    counts={}
    def ck(k,v):
        assert v,k; counts[k]=counts.get(k,0)+1
    with tempfile.TemporaryDirectory() as t:
        p=Path(t)/'enroll.db'; rows=[b.signed(1,f'{i:02}',b.G,i%2) for i in range(38)]; root=enroll(p,rows)
        for i,r in enumerate(rows):
            ck('original',authorize(p,root,r))
            alt=b.signed(1,r[1],b.G,1-i%2)
            ck('alternate_valid',b.valid(alt)); ck('cross_field_denied',not authorize(p,root,alt))
            m,_=json.loads(r[4]); m[3]=rows[i^1][1]; alt=b.pack(m)
            ck('reassigned_valid',b.valid(alt)); ck('reassigned_denied',not authorize(p,root,alt))
            ck('unknown_denied',not authorize(p,root,b.signed(1,'unknown',b.G,i%2)))
            ck('wrong_root_denied',not authorize(p,'0'*64,r))
        with sqlite3.connect(p) as d: d.execute('UPDATE enrollment SET j=? WHERE c=?',(commitment(b.signed(1,'00',b.G,1)),'00'))
        ck('rewritten_enrollment_denied',not authorize(p,root,rows[1]))
        ck('missing_store_denied',not authorize(Path(t)/'missing.db',root,rows[0]))
    print(json.dumps({'checks':sum(counts.values()),'counts':counts,'root':root,'enrollment':b.K},indent=2))
if __name__=='__main__': main()
