import hashlib,json
H=lambda s:hashlib.sha256(s.encode()).hexdigest()
counts=[[256812864,28849920],[256391520,28824576],[263323104,29230080],[262878000,29204736],[262878000,29204736],[273516144,29787648],[273997680,29812992],[273516144,29787648],[283447824,30294528]]
p=q='0'*64
rows=[]
pins=[]
for i,(a,b) in enumerate(counts):
 h=H(f'DB49-BATCH|{i}|{a}|{b}|{p}')
 rows.append(dict(index=i,counts=[a,b],prev=p,hash=h))
 p=h
 c=dict(rows=rows,pin=p)
 raw=json.dumps(c,separators=(',',':'))
 L=len(json.dumps(dict(checkpoint=c,digest=H(raw)),separators=(',',':')))
 m=8*L*(L+1)**2
 payload=f'DB49-PROOF|{i+1}|{p}|{L}|{m}|{m-16*L}|{16*L}|{q}'
 q=H(payload)
 pins.append(q)
print(json.dumps(dict(domain='DB49-PROOF',count=9,pins=pins,terminal=q),separators=(',',':')))
