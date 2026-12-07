import hashlib,json
H=lambda s:hashlib.sha256(s.encode()).hexdigest()
counts=[[251272560,28537344],[250855968,28512000],[257711520,28917504],[257271168,28892160],[257271168,28892160],[267800016,29475072],[268276800,29500416],[267800016,29475072],[277129776,29956608]]
p=q='0'*64
rows=[]
pins=[]
for i,(a,b) in enumerate(counts):
 h=H(f'DB48-BATCH|{i}|{a}|{b}|{p}')
 rows.append(dict(index=i,counts=[a,b],prev=p,hash=h))
 p=h
 c=dict(rows=rows,pin=p)
 raw=json.dumps(c,separators=(',',':'))
 L=len(json.dumps(dict(checkpoint=c,digest=H(raw)),separators=(',',':')))
 m=8*L*(L+1)**2
 payload=f'DB48-PROOF|{i+1}|{p}|{L}|{m}|{m-16*L}|{16*L}|{q}'
 q=H(payload)
 pins.append(q)
print(json.dumps(dict(domain='DB48-PROOF',count=9,pins=pins,terminal=q),separators=(',',':')))
