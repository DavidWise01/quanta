import hashlib,json,zipfile,pathlib,sys
H=lambda b:hashlib.sha256(b).hexdigest()
ZIP='ab6c40e2bb6697a2dc7abf3d59467d3b3913fba360dace3f2bd047d225ba1e9b'
PIN='bbedb610bf0bb39ad8ddc20bc575d6f6ea1182f9589b2fb24b9f890476709078'
SOURCES=[(221,291,'00c6943df78778dc8da8068482498dbda07d344d1a09a68ae502e7e1fef110f8','9f14fe4e2706631f0873c38c045e1cb76bd58bfaf62beb2fb55b1ef7bdde7853'),(222,3420,'6c92c9461543567268543641456c35e9b12d7d23e43e066756ce771ceecf8226','154cf498b82ae417335a1de9ffab3059ff8c53a99cd0904d39a02a130b6449aa')]
def need(x,label):
    if not x: raise ValueError(label)
def reconcile(root,out):
    b=(root/'alchemical-219r-frozen-corpus.zip').read_bytes();need(H(b)==ZIP,'CORPUS_ZIP')
    with zipfile.ZipFile(root/'alchemical-219r-frozen-corpus.zip') as z:
        raw=z.read('frozen219/manifest.json');need(H(raw)==PIN,'MANIFEST');m=json.loads(raw)
        files=m['files'];need(len(files)==1237,'FILE_COUNT')
        for p,d in files.items():need(H(z.read('frozen219/'+p))==d,'CORPUS_FILE')
    rows=[];sources=[];seen=set()
    for n,count,zh,rh in SOURCES:
        p=root/f'matrix{n}.zip';need(H(p.read_bytes())==zh,'REPORT_ZIP')
        with zipfile.ZipFile(p) as z:
            name=f'matrix{n}.json';need(z.namelist()==[name],'REPORT_INVENTORY');raw=z.read(name)
        need(H(raw)==rh,'REPORT_JSON');r=json.loads(raw)
        need(r['schema']==f'ALCHEMICAL-{n}R:v1' and r['authority']=='HOLD' and r['original_zip_sha256']==ZIP and r['original_manifest_sha256']==PIN,'REPORT_ANCESTRY')
        need(len(r['rows'])==r['mutation_cases']==count and r['rejection_decisions']==2*count and r['control_acceptances']==4,'REPORT_COUNTS')
        for c in ('baseline','terminal'):
            need(len(r[c])==2 and all(x['decision']=='ACCEPT' and x['diagnostic'].startswith('PASS:') for x in r[c]),'CONTROL')
        expected={(p,k) for p in files if (p.startswith('cases/')==(n==222)) for k in ('deletion','truncation','substitution')};local=set()
        for i,x in enumerate(r['rows']):
            k=(x['record'],x['mutation']);need(k in expected and k not in seen,'ROW_IDENTITY');seen.add(k);local.add(k)
            need(x['original_sha256']==files[k[0]],'ROW_ANCESTRY')
            need(all(x[v]['decision']=='REJECT' and x[v]['diagnostic'].startswith('HOLD:') for v in ('rust','python')),'ROW_DECISION')
            need((x['test_manifest_sha256']==PIN)==(k[1]!='substitution'),'ROW_PIN')
            rows.append({'source':n,'ordinal':i,'original':x})
        need(local==expected,'REPORT_COVERAGE');sources.append({'revision':n,'zip_sha256':zh,'json_sha256':rh,'baseline':r['baseline'],'terminal':r['terminal']})
    need(len(seen)==3711,'TOTAL_COVERAGE')
    ledger={'schema':'ALCHEMICAL-223R:v1','authority':'HOLD','original_zip_sha256':ZIP,'original_manifest_sha256':PIN,'sources':sources,'records':1237,'paired_mutations':3711,'rejections':7422,'controls':8,'rows':rows}
    b=json.dumps(ledger,sort_keys=True,separators=(',',':')).encode()+b'\n'
    with out.open('xb') as f:f.write(b)
    print('PASS: 3711 original rows, 7422 rejections, 8 controls; HOLD',H(b))
if __name__=='__main__':reconcile(pathlib.Path(sys.argv[1]),pathlib.Path(sys.argv[2]))
