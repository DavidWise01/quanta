const fs=require('node:fs'),assert=require('node:assert/strict'),crypto=require('node:crypto'),os=require('node:os'),path=require('node:path'),cp=require('./checkpoint.cjs');
const final=JSON.parse(fs.readFileSync('browser/coverage.json'));
const root=fs.mkdtempSync(path.join(os.tmpdir(),'db45-bit-'));let total=0n,explicit=0n,structural=0n;
try{for(let i=0;i<9;i++){const x=fs.readFileSync('native/batch-'+(i+1)+'.json'),y=fs.readFileSync('browser/intermediate/batch-'+(i+1)+'.json'),L=x.length,pin=final.rows[i].hash;assert.deepEqual(x,y);const f=path.join(root,'candidate');function gate(a,b){if(a.length!==L||b.length!==L||!a.equals(b))return false;try{for(const data of [a,b]){fs.writeFileSync(f,data);cp.read(f,pin,i+1)}return true}catch{return false}}assert.ok(gate(x,y));let count=0n;
 // Incomplete pairs cannot pass the length gate under any length-preserving bit flip.
 // Enumerate prefix pairs and account for their complete mutation multiplicity.
 for(let l=0;l<=L;l++)for(let r=0;r<=L;r++){if(l===L&&r===L)continue;assert.ok(!gate(x.subarray(0,l),y.subarray(0,r)));const n=8n*BigInt(l+r);count+=n;structural+=n}
 // Execute every full-length single-bit mutation explicitly on either side.
 for(let side=0;side<2;side++){const m=Buffer.from(side?y:x);for(let k=0;k<L;k++)for(let bit=0;bit<8;bit++){m[k]^=1<<bit;assert.ok(!gate(side?x:m,side?m:y));m[k]^=1<<bit;count++;explicit++}}
 assert.equal(count,8n*BigInt(L)*BigInt(L+1)**2n);total+=count;console.log('batch',i+1,String(count))}
assert.equal(total,160889172000n);assert.equal(explicit,161856n);assert.equal(structural+explicit,total);const report={represented:String(total),structural:String(structural),explicit:String(explicit)};fs.writeFileSync('weighted-node.json',JSON.stringify(report),{flag:'wx'});console.log(JSON.stringify(report))}finally{fs.rmSync(root,{recursive:true,force:true})}
