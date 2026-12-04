import json,pathlib,urllib.request,os,sys
root=pathlib.Path(sys.argv[1]);root.mkdir()
api="https://api.github.com/repos/DavidWise01/quanta";run=47235990869
class SafeRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self,req,fp,code,msg,headers,newurl):
        r=super().redirect_request(req,fp,code,msg,headers,newurl)
        if r is not None and urllib.parse.urlsplit(newurl).netloc!="api.github.com":r.remove_header("Authorization")
        return r
import urllib.parse
opener=urllib.request.build_opener(SafeRedirect())
def fetch(path,limit=64*1024*1024):
    req=urllib.request.Request(api+path,headers={"Authorization":"Bearer "+os.environ["GH_TOKEN"],"Accept":"application/vnd.github+json","User-Agent":"quanta-239r"})
    with opener.open(req,timeout=120) as f:b=f.read(limit+1)
    if len(b)>limit:raise ValueError("DOWNLOAD_LIMIT")
    return b
r=json.loads(fetch(f"/actions/runs/{run}"))
if not(r["status"]=="completed" and r["conclusion"]=="success" and r["head_sha"]=="7573a071e260b7a31a27c012376310b20df38389"):raise ValueError("HOSTED_GATE")
a=json.loads(fetch(f"/actions/runs/{run}/artifacts?per_page=100"))
names={"alchemical-238r-adversarial-matrix",*(f"custody-shard-{i}" for i in range(32))}
selected=[x for x in a["artifacts"] if x["name"] in names and not x["expired"]]
if len(selected)!=33 or {x["name"] for x in selected}!=names:raise ValueError("ARTIFACT_INVENTORY")
import re,hashlib
arts={}
for x in sorted(selected,key=lambda x:x["name"]):
    digest=x["digest"]
    if not re.fullmatch("sha256:[0-9a-f]{64}",digest):raise ValueError("DIGEST")
    b=fetch(f'/actions/artifacts/{x["id"]}/zip')
    if hashlib.sha256(b).hexdigest()!=digest[7:]:raise ValueError("ZIP_PIN")
    (root/(x["name"]+".zip")).write_bytes(b)
    arts[x["name"]]={"id":x["id"],"sha256":digest[7:]}
(root/"236.zip").write_bytes(fetch("/actions/artifacts/15780145664/zip"))
(root/"acquisition.json").write_text(json.dumps({"run_id":run,"head_sha":r["head_sha"],"conclusion":r["conclusion"],"artifacts":arts},sort_keys=True,separators=(",",":"))+"\n")
