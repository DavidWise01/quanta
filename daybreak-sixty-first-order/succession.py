import hashlib,pathlib,sys,json
H=lambda b:hashlib.sha256(b).hexdigest()
P="c06d06d44aa3a80eb7302bc1be9a0f31132ca917d463c66b3540172ede3ddafc"
A="f94fce4be08661cb5274e7b816d503b56fdcd8d734f4ed8f7d6cdb7e26529129"
def verify(parent,child,archive):
 if H(archive)!=A or parent!=(P+'\n').encode():raise ValueError("historical acquisition mismatch")
 root=child.decode().strip()
 if len(root)!=64 or any(c not in '0123456789abcdef' for c in root) or child!=(root+'\n').encode() or root==P:raise ValueError("invalid successor root")
 p=f"DB69-SUCCESSION|47926318494|16108351638|950fbbb974769d4d048b177bdc4b09bf18bd52c3|{A}|{P}|{root}"
 return {"payload":p,"digest":H(p.encode())}
parent,child,archive=[pathlib.Path(x).read_bytes() for x in sys.argv[1:4]]
receipt=verify(parent,child,archive)
cases=0
for i in range(len(parent)):
 try:verify(parent[:i],child,archive)
 except ValueError:cases+=1
 else:raise AssertionError("truncated parent accepted")
for args in [(parent,child,archive+b'x'),(parent,P.encode()+b'\n',archive),(parent,b'bad',archive),(b'f'*64+b'\n',child,archive)]:
 try:verify(*args)
 except ValueError:cases+=1
 else:raise AssertionError("substitution accepted")
assert cases==69
with open('inventory69-succession.json','x') as f:json.dump(receipt,f,separators=(',',':'))
print('PASS acquired historical inventory, 69 rejection cases',receipt)
