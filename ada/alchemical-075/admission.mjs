import assert from 'node:assert/strict';
import fs from 'node:fs';
import {loadRuntime} from './runtime.mjs';
const bytes=new Uint8Array(fs.readFileSync(process.argv[2]));
let rejected=0;
async function reject(input,pattern){await assert.rejects(loadRuntime(input),pattern);rejected++;}
await reject(null,/binary size/);
await reject(new ArrayBuffer(bytes.length),/binary size/);
await reject(bytes.subarray(0,bytes.length-1),/binary size/);
await reject(new Uint8Array(bytes.length+1),/binary size/);
for(let i=0;i<256;i++){const b=bytes.slice();const bit=Math.floor(i*(bytes.length*8-1)/255);b[bit>>3]^=1<<(bit%8);await reject(b,/binary fingerprint/);}
const r=await loadRuntime(bytes);
assert(Object.isFrozen(r));assert.equal(r.authority,'HOLD');
assert.deepEqual(Object.keys(r).sort(),['authority','observe']);
assert.throws(()=>{r.authority='GO'},TypeError);
const expected={calls:46440,digest:'2613119fa9a798909408a30947fdfdd1014b46c8613fc1d5d97b90d871a04420',linearBytes:1114112,outputBytes:185760,authority:'HOLD'};
let observations=0,overlaps=0;
for(let i=0;i<256;i++){
 const pending=r.observe();
 await assert.rejects(r.observe(),/observation busy/);overlaps++;
 const result=await pending;
 assert.deepEqual(result,expected);assert(Object.isFrozen(result));
 assert.throws(()=>{result.authority='GO'},TypeError);
 observations++;
}
console.log(JSON.stringify({rejected,observations,overlaps,calls:observations*46440,immutable:true,authority:r.authority}));
