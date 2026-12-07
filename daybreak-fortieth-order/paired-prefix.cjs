const fs=require('node:fs'),assert=require('node:assert/strict'),os=require('node:os'),path=require('node:path'),cp=require('./checkpoint.cjs');
const final=JSON.parse(fs.readFileSync('browser/coverage.json')),a=[],b=[];
for(let i=1;i<=9;i++){a.push(fs.readFileSync('native/batch-'+i+'.json'));b.push(fs.readFileSync('browser/intermediate/batch-'+i+'.json'))}
const dir=fs.mkdtempSync(path.join(os.tmpdir(),'db48-pair-'));let prefixes=0,foreign=0,valid=0;
try{for(let i=0;i<9;i++){const x=a[i],y=b[i],pin=final.rows[i].hash;function gate(p,q){if(p.length!==x.length||q.length!==y.length||!p.equals(q))return false;try{for(const [name,data] of [['a',p],['b',q]]){const f=path.join(dir,name);fs.writeFileSync(f,data);cp.read(f,pin,i+1)}return true}catch{return false}}
for(let l=0;l<=x.length;l++)for(let r=0;r<=y.length;r++){const ok=gate(x.subarray(0,l),y.subarray(0,r));if(l===x.length&&r===y.length){assert.ok(ok);valid++}else{assert.ok(!ok);prefixes++}}
for(let j=0;j<9;j++){if(j===i)continue;for(const [p,q] of [[a[j],y],[x,b[j]],[a[j],b[j]]]){assert.ok(!gate(p,q));foreign++}}}
assert.equal(prefixes,13556616);assert.equal(foreign,216);assert.equal(valid,9);console.log(JSON.stringify({prefixes,foreign,valid}));}finally{fs.rmSync(dir,{recursive:true,force:true})}
