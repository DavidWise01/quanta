import fs from 'node:fs';
import {createHash} from 'node:crypto';
import assert from 'node:assert/strict';
import {sample,chips} from './browser.mjs';
const hash=b=>createHash('sha256').update(b).digest('hex');
const anchor='68a8c73faa08aaf505452e37dd3d60e01d94dd89d17dde016ed691a496a5b122';
const raw=fs.readFileSync(new URL('./replay.jsonl',import.meta.url));
assert.equal(hash(raw),anchor);
const times=[...Array(1080).keys(),4294967294,4294967295];
let s=sample,c=(w,r,k)=>chips(w,r)[k],substrate='JS';
if(process.argv[2]){const mod=await WebAssembly.compile(fs.readFileSync(process.argv[2]));assert.equal(WebAssembly.Module.imports(mod).length,0);const {exports:e}=await WebAssembly.instantiate(mod);assert.equal(e.alc_abi(),1);assert.equal(e.alc_authority(),0);s=e.alc_sample;c=e.alc_chip;substrate='WASM';}
const expected=times.map(t=>{const b=Array.from({length:12},(_,i)=>(t*17+i*53)%256),v=[];for(let j=0;j<3;j++)for(let f=0;f<5;f++)v.push(s(t,j,f));for(let i=0;i<12;i+=3)for(let k=0;k<7;k++)v.push(c(b[i]*65536+b[i+1]*256+b[i+2],t%256,k));return [t,...b,...v];});
const enc=r=>JSON.stringify(r)+'\n';assert.equal(expected.map(enc).join(''),raw.toString());
const same=(a,b)=>Array.isArray(a)&&a.length===56&&a.every((x,i)=>x===b[i]);
const semantic=rs=>rs.length===times.length&&rs.every((r,i)=>same(r,expected[i]));
const structural=rs=>rs.length===times.length&&rs.every((r,i)=>r.length===56&&r.every(Number.isSafeInteger)&&r[0]===times[i]);
const counts={},rejected={},substituted={};
function test(name,rs,semanticResult=false){assert.equal(semantic(rs),semanticResult);counts[name]=(counts[name]||0)+1;if(!semanticResult)rejected[name]=(rejected[name]||0)+1;}
const rows=raw.toString().trimEnd().split('\n').map(JSON.parse);assert(semantic(rows));
for(let i=0;i<rows.length;i++)for(let j=0;j<56;j++){const r=rows[i].slice();r[j]++;const q=rows.slice();q[i]=r;test('scalar_mutation',q);}
for(let i=0;i<rows.length;i++){test('deletion',rows.slice(0,i).concat(rows.slice(i+1)));test('duplication',rows.slice(0,i).concat([rows[i]],rows.slice(i)));}
for(let i=0;i<rows.length-1;i++){const q=rows.slice();[q[i],q[i+1]]=[q[i+1],q[i]];test('adjacent_swap',q);}
for(let i=1;i<rows.length;i++)test('truncation',rows.slice(0,i));
for(let i=0;i<rows.length;i+=120){const q=rows.slice();q[i]=q[i].slice();q[i][1]^=1;const digest=hash(q.map(enc).join(''));assert.notEqual(digest,anchor);test('original_checkpoint',q);assert(structural(q));assert.equal(hash(q.map(enc).join('')),digest);test('substituted_checkpoint',q);substituted.structural_plus_replaced_digest_accepts=(substituted.structural_plus_replaced_digest_accepts||0)+1;}
console.log(JSON.stringify({substrate,counts,rejected,total:Object.values(counts).reduce((a,b)=>a+b,0),substituted,anchor,authority:'HOLD'},null,2));
