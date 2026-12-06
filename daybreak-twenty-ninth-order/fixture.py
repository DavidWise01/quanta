import hashlib,json,pathlib
N=27**29
ids=[0,1,2**53-1,2**53,2**53+1,2**128-1,2**128,2**128+1,N-1]
rows=[];prev='0'*64
for i,n in enumerate(ids):
 k=n;p=[];phase=i%3;s=phase
 for j in range(29):
  k,q=divmod(k,27);p.insert(0,q);s+=q%3+q//3%3+q//9
 be=n.to_bytes(32,'big').hex()
 r=dict(ordinal=i+1,id=str(n),be=be,phase=phase,path=p,state=s%3-1,prev=prev)
 raw='|'.join(['DB37R',str(i+1),str(n),be,str(phase),','.join(f'{q:02d}' for q in p),str(r['state']),prev])
 r['hash']=hashlib.sha256(raw.encode()).hexdigest();prev=r['hash'];rows.append(r)
pathlib.Path(__file__).with_name('parity.json').write_text(json.dumps(dict(records=rows,count=len(rows),head=prev)))
