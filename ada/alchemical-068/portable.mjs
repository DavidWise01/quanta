import fs from 'node:fs';
import {createHash} from 'node:crypto';
import assert from 'node:assert/strict';
const bytes=fs.readFileSync(process.argv[2]),mod=await WebAssembly.compile(bytes);
assert.equal(WebAssembly.Module.imports(mod).length,0);
const {exports:e}=await WebAssembly.instantiate(mod);
assert.equal(e.alc_abi(),1);assert.equal(e.alc_authority(),0);
function run(){const out=[];for(let t=0;t<1080;t++){for(let j=0;j<3;j++)for(let f=0;f<5;f++)out.push(e.alc_sample(t,j,f));const b=Array.from({length:12},(_,i)=>(t*17+i*53)%256);for(let i=0;i<12;i+=3){const w=b[i]*65536+b[i+1]*256+b[i+2];for(let k=0;k<7;k++)out.push(e.alc_chip(w,t%256,k));}}return out;}
const expected=run(),times=[];
for(let i=0;i<5;i++)assert.deepEqual(run(),expected);
for(let i=0;i<31;i++){const t=process.hrtime.bigint(),out=run();times.push(Number(process.hrtime.bigint()-t));assert.deepEqual(out,expected);}
const buf=Buffer.alloc(expected.length*4);expected.forEach((v,i)=>buf.writeInt32LE(v,i*4));
console.log(JSON.stringify({substrate:'wasm_node',calls:expected.length,samples_ns:times,median_ns:[...times].sort((a,b)=>a-b)[15],digest:createHash('sha256').update(buf).digest('hex'),binary_bytes:bytes.length,authority:'HOLD'}));
