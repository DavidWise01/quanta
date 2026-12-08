import pathlib,subprocess,sys,hashlib,json,os
b=str(pathlib.Path(sys.argv[1]).resolve())
archive=str(pathlib.Path(sys.argv[2]).resolve())
out=pathlib.Path(sys.argv[3]);out.mkdir(exist_ok=True)
totals=[6039834304,22412879104,22412879104,17139391104]
digest="cdd7b4da1c96f0dfb5463724b43862e64d41ff15d979895d241e63ad5d1a7fe7"
assert hashlib.sha256(pathlib.Path(archive).read_bytes()).hexdigest()==digest
def run(t,s,e,ok=True):
 p=subprocess.run([b,"partition",str(t),str(s),str(e),archive],capture_output=True,text=True)
 assert (p.returncode==0)==ok,(t,s,e,p.returncode,p.stderr)
 if not ok:return
 line=p.stdout.strip()
 body=f"DB86-PARTITION|{digest}|{t}|{s}|{e}|{e-s}|PASS"
 assert line==body+"|"+hashlib.sha256(body.encode()).hexdigest()
 return line
# First campaign: bounded edges and interior, not full coverage.
ranges=[]
for t,n in enumerate(totals):
 ranges.extend([(t,0,1000000),(t,n//2,n//2+1000000),(t,n-1000000,n)])
for t,s,e in [(4,0,1),(0,0,0),(0,2,1),(0,0,100000001),(0,totals[0],totals[0]+1)]:
 run(t,s,e,False)
receipts=[]
for t,s,e in ranges:
 line=run(t,s,e)
 p=out/f"{t}-{s}-{e}.txt"
 with p.open("x") as f:
  f.write(line+"\n");f.flush();os.fsync(f.fileno())
 receipts.append({"triad":t,"start":s,"end":e,"count":e-s,"receipt_sha256":hashlib.sha256(p.read_bytes()).hexdigest()})
for t in range(4):
 r=sorted((x for x in receipts if x["triad"]==t),key=lambda x:x["start"])
 assert all(a["end"]<=b["start"] for a,b in zip(r,r[1:]))
count=sum(x["count"] for x in receipts)
assert count==12000000
report={"schema":"DB86-coverage-v1","archive":digest,"target":sum(totals),"executed":count,"remaining":sum(totals)-count,"full_coverage":False,"ranges":receipts}
with (out/"coverage.json").open("x") as f:
 json.dump(report,f,sort_keys=True,indent=2);f.write("\n");f.flush();os.fsync(f.fileno())
fd=os.open(out,os.O_RDONLY);os.fsync(fd);os.close(fd)
print(json.dumps(report,sort_keys=True))
