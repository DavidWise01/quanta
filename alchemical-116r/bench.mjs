// .dlw — matched WASM register benchmark; timing is not qualification alone.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const load=async p=>(await WebAssembly.instantiate(readFileSync(p))).instance.exports;
const a=await load(process.argv[2]),b=await load(process.argv[3]);
const NONE=-1n;
function baseline(x){return Array.from({length:5},(_,i)=>a.transition(...x,i));}
function packed(x){assert.equal(b.transition_packed(...x),0);const p=b.register_ptr()>>>0;const v=new DataView(b.memory.buffer,p,40);return Array.from({length:5},(_,i)=>v.getBigInt64(i*8,true));}
const inputs=[];
for(let i=0;i<1024;i++){const t=BigInt(i)*100000n;for(const d of [16000n,20001n,33333n,33334n])inputs.push([t,t,11,0,0,t+d,t+d]);}
for(const x of inputs)assert.deepEqual(packed(x),baseline(x));
function measure(fn){let checksum=0n;const t=performance.now();for(let j=0;j<32;j++)for(const x of inputs)checksum^=fn(x)[0];return {ms:performance.now()-t,checksum:checksum.toString()};}
measure(baseline);measure(packed);
const pairs=[];
for(let i=0;i<10;i++){let original,optimized;if(i%2){optimized=measure(packed);original=measure(baseline);}else{original=measure(baseline);optimized=measure(packed);}assert.equal(original.checksum,optimized.checksum);pairs.push({original,optimized});}
console.log(JSON.stringify({runtime:process.version,inputs:inputs.length,transitionsPerSample:inputs.length*32,pairs,originalMemory:a.memory.buffer.byteLength,packedMemory:b.memory.buffer.byteLength,originalBinary:readFileSync(process.argv[2]).length,packedBinary:readFileSync(process.argv[3]).length,authority:'HOLD'},null,2));
