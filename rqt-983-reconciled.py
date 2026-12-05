import importlib.util,json,copy
from pathlib import Path
base=Path(__file__).parent
spec=importlib.util.spec_from_file_location('h490',base/'rqt-982-recheck.py'); b=importlib.util.module_from_spec(spec); spec.loader.exec_module(b)
def verify(chain,roots):
    try:
        if len(chain)!=len(roots): return False
        prev='0'*64
        for i,(m,s) in enumerate(chain):
            if m['epoch']!=i+1 or m['prev']!=prev or set(s)!=set(b.R): return False
            for r in b.R: b.P[r].verify(bytes.fromhex(s[r]),b.enc(['H490',r,m]))
            prev=b.sha(b.enc(m))
            if prev!=roots[i]: return False
        return True
    except Exception: return False

def main():
    roots=json.loads((base/'rqt-982-results.json').read_text())['roots']; chain=[]; prev='0'*64; counts={}
    def ck(k,v):
        assert v,k; counts[k]=counts.get(k,0)+1
    for i,n in enumerate((19,38,76)):
        m=b.manifest(n,i+1,prev); prev=b.sha(b.enc(m)); ck('original_root',prev==roots[i]); chain.append((m,b.sign(m)))
    ck('original_chain',verify(chain,roots))
    for i in range(3):
        ck('omission',not verify(chain[:i]+chain[i+1:],roots))
        for r in b.R:
            a=copy.deepcopy(chain); del a[i][1][r]; ck('missing_signature',not verify(a,roots))
        for key,value in [('prev','f'*64),('epoch',99)]:
            a=copy.deepcopy(chain); m=a[i][0]; m[key]=value; a[i]=(m,b.sign(m)); ck('resigned_mutation',not verify(a,roots))
    ck('reorder',not verify(chain[::-1],roots)); ck('duplicate',not verify([chain[0],chain[0],chain[2]],roots))
    alt=[]; ar=[]; prev='0'*64
    for i,(m,_) in enumerate(chain):
        m=copy.deepcopy(m); m['prev']=prev; m['domains']['H'][0][2]='a'*64; prev=b.sha(b.enc(m)); ar.append(prev); alt.append((m,b.sign(m)))
    ck('alternative_self_consistent',verify(alt,ar)); ck('alternative_denied',not verify(alt,roots))
    print(json.dumps({'checks':sum(counts.values()),'counts':counts,'roots':roots,'row_commitments':266},indent=2))
if __name__=='__main__': main()
