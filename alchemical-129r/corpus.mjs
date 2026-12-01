import {readFileSync,writeFileSync} from 'node:fs';
import assert from 'node:assert/strict';
import {admitted} from '../alchemical-128r/canonical.mjs';
const f=JSON.parse(readFileSync(process.argv[2],'utf8'));
const {createPublicKey}=await import('node:crypto');
const pem=createPublicKey({key:Buffer.from(f.spki_hex,'hex'),format:'der',type:'spki'}).export({format:'pem',type:'spki'});
const expected=name=>name==='canonical'?'CHECKPOINT_MATCH_CUSTODY_UNVERIFIED':['zero_signature','noncanonical_scalar'].includes(name)?'ANCHOR_INVALID':'NONCANONICAL_BYTES';
assert.equal(f.cases.length,13);
for(const c of f.cases){
 const r=admitted(Buffer.from(c.snapshot_hex,'hex'),c.anchor,pem,f.journal,c.minimum);
 assert.equal(r.status,expected(c.name),c.name);
 assert.equal(r.authority,'HOLD');
 c.strict_expected={status:r.status,detail:r.status.endsWith('CUSTODY_UNVERIFIED')?r.detail:null};
}
writeFileSync(process.argv[3],JSON.stringify(f)+'\n',{flag:'wx'});
console.log('13 strict shared corpus classifications; HOLD');
