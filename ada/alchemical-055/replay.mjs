import fs from 'node:fs';
import {createHash} from 'node:crypto';
import {sample,chips} from './browser.mjs';
const expected='68a8c73faa08aaf505452e37dd3d60e01d94dd89d17dde016ed691a496a5b122';
function stream(s,c){return [...Array(1080).keys(),4294967294,4294967295].map(t=>{const b=Array.from({length:12},(_,i)=>(t*17+i*53)%256),v=[];for(let j=0;j<3;j++)for(let f=0;f<5;f++)v.push(s(t,j,f));for(let i=0;i<12;i+=3)for(let k=0;k<7;k++)v.push(c(b[i]*65536+b[i+1]*256+b[i+2],t%256,k));return JSON.stringify([t,...b,...v])+'\n';}).join('');}
function verify(v){const sha=createHash('sha256').update(v).digest('hex');if(sha!==expected)throw Error('replay digest mismatch: '+sha);return sha;}
const js=stream(sample,(w,c,k)=>chips(w,c)[k]);const result={rows:1082,fields:56,js_sha256:verify(js),wasm:'HOLD',authority:'HOLD'};
if(process.argv[2]){const bytes=fs.readFileSync(process.argv[2]);const mod=await WebAssembly.compile(bytes);if(WebAssembly.Module.imports(mod).length)throw Error('unexpected imports');const {exports:e}=await WebAssembly.instantiate(mod);if(e.alc_abi()!==1||e.alc_authority()!==0)throw Error('ABI or authority mismatch');const wasm=stream(e.alc_sample,e.alc_chip);if(wasm!==js)throw Error('byte mismatch');result.wasm_sha256=verify(wasm);result.binary_sha256=createHash('sha256').update(bytes).digest('hex');result.wasm='PASS';}
fs.writeFileSync('replay.jsonl',js);console.log(JSON.stringify(result,null,2));
