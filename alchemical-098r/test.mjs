import assert from 'node:assert/strict';
import {webcrypto} from 'node:crypto';
import {coordinator} from './commit.mjs';
import {inspect} from '../alchemical-097r/ancestry.mjs';
if(!globalThis.crypto)globalThis.crypto=webcrypto;
const clone=x=>JSON.parse(JSON.stringify(x));
function fixture(fail=0){
 let rows=[],w={sequence:0,hash:'0'.repeat(64)},writes=0,calls=0;
 const fault=()=>{if(++writes===fail)throw Error('interrupted');};
 const j={read:async()=>clone(rows),append:async(old,r)=>{assert.deepEqual(old,rows);fault();rows.push(clone(r));}};
 const h={read:async()=>clone(w),advance:async(old,n)=>{assert.deepEqual(old,w);fault();w=clone(n);}};
 return {j,h,start:async()=>{calls++;return {retired:true,status:'ADMITTED_EVIDENCE'};},calls:()=>calls};
}
for(const [fail,expected,calls] of [[0,'MATCH',1],[1,'MATCH',0],[2,'UNWITNESSED_EXTENSION',0],[3,'UNRESOLVED',1],[4,'UNWITNESSED_EXTENSION',1]]){
 const f=fixture(fail);
 const r=await coordinator(f.j,f.h).run(f.start);
 assert.equal(r.status,fail?'QUARANTINED':'ADMITTED_EVIDENCE');
 assert.equal(f.calls(),calls);
 assert.equal((await inspect(await f.j.read(),await f.h.read())).status,expected);
 assert.equal(r.authority,'HOLD');
}
const f=fixture();await coordinator(f.j,f.h).run(async()=>({retired:false}));
assert.equal((await coordinator(f.j,f.h).run(f.start)).status,'UNRESOLVED');
console.log('21 explicit qualification assertions passed');
