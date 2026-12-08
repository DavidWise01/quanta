import pathlib,subprocess,sys,hashlib,json,os,zipfile
b=str(pathlib.Path(sys.argv[1]).resolve())
old=pathlib.Path(sys.argv[2]);domain=pathlib.Path(sys.argv[3]).resolve();out=pathlib.Path(sys.argv[4])
H=lambda b:hashlib.sha256(b).hexdigest()
archive="ae14e935ac1305336ba8f0528b32582c610f7f143efb308058ee541e4f38fe6e"
digest="cdd7b4da1c96f0dfb5463724b43862e64d41ff15d979895d241e63ad5d1a7fe7"
totals=[6039834304,22412879104,22412879104,17139391104]
assert H(old.read_bytes())==archive and H(domain.read_bytes())==digest
def canonical(t,s,e):
 body=f"DB86-PARTITION|{digest}|{t}|{s}|{e}|{e-s}|PASS"
 return (body+"|"+H(body.encode())+"\n").encode()
def validate(report,files):
 assert report["schema"]=="DB86-coverage-v1" and report["archive"]==digest
 assert report["target"]==sum(totals) and report["full_coverage"] is False
 expected={(t,s,e) for t,n in enumerate(totals) for s,e in [(0,1000000),(n//2,n//2+1000000),(n-1000000,n)]}
 seen=set()
 for r in report["ranges"]:
  t,s,e=(r[k] for k in ("triad","start","end"))
  assert (t,s,e) in expected and (t,s,e) not in seen
  seen.add((t,s,e));name=f"{t}-{s}-{e}.txt"
  assert files[name]==canonical(t,s,e) and H(files[name])==r["receipt_sha256"] and r["count"]==e-s
 assert seen==expected and set(files)=={f"{t}-{s}-{e}.txt" for t,s,e in expected}
 assert report["executed"]==12000000 and report["remaining"]==sum(totals)-12000000
 return sorted(seen)
with zipfile.ZipFile(old) as z:
 names=z.namelist()
 assert len(names)==len(set(names))
 report=json.loads(z.read("coverage/coverage.json"))
 files={n.removeprefix("coverage/"):z.read(n) for n in names if n.startswith("coverage/") and n.endswith(".txt")}
 retained=validate(report,files)
def admit(t,s,e,inventory):
 return 0<=t<4 and 0<=s<e<=totals[t] and e-s<=100000000 and not any(t==u and s<y and x<e for u,x,y in inventory)
# Exact replay, partial overlap, containment, crossing and invalid bounds.
for t,s,e in retained:
 for x,y in [(s,e),(s,e-1),(s+1,e),(max(0,s-1),e),(s,min(totals[t],e+1))]:
  assert not admit(t,x,y,retained)
for t,s,e in [(4,0,1),(0,-1,1),(0,2,1),(0,0,100000001),(0,totals[0],totals[0]+1)]:
 assert not admit(t,s,e,retained)
# Corruption of each original receipt and deletion, with original bytes restored.
for name in files:
 for bad in (files[name][:-1],b"foreign"):
  altered=dict(files);altered[name]=bad
  try:validate(report,altered)
  except (AssertionError,KeyError):pass
  else:raise AssertionError("corrupt receipt accepted")
 altered=dict(files);del altered[name]
 try:validate(report,altered)
 except (AssertionError,KeyError):pass
 else:raise AssertionError("missing receipt accepted")
out.mkdir()
for name,raw in files.items():
 with (out/name).open("xb") as f:f.write(raw);f.flush();os.fsync(f.fileno())
inventory=list(retained)
for t in range(4):
 s,e=1000000,11000000
 assert admit(t,s,e,inventory)
 p=subprocess.run([b,"partition",str(t),str(s),str(e),str(domain)],capture_output=True,check=True)
 assert p.stdout==canonical(t,s,e)
 with (out/f"{t}-{s}-{e}.txt").open("xb") as f:f.write(p.stdout);f.flush();os.fsync(f.fileno())
 inventory.append((t,s,e))
count=sum(e-s for t,s,e in inventory);assert count==52000000
ranges=[{"triad":t,"start":s,"end":e,"count":e-s,"receipt_sha256":H((out/f"{t}-{s}-{e}.txt").read_bytes())} for t,s,e in sorted(inventory)]
result={"schema":"DB87-coverage-v1","archive":digest,"parent_archive":archive,"target":sum(totals),"executed":count,"new":40000000,"remaining":sum(totals)-count,"full_coverage":False,"ranges":ranges}
with (out/"coverage.json").open("x") as f:json.dump(result,f,sort_keys=True,indent=2);f.write("\n");f.flush();os.fsync(f.fileno())
fd=os.open(out,os.O_RDONLY);os.fsync(fd);os.close(fd)
print("PASS 12 original receipts, 65 admission denials, 36 receipt corruption/deletion denials, 40000000 new assertions, 52000000 cumulative")
