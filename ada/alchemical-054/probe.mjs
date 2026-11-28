import fs from 'node:fs';
import {sample,chips} from './browser.mjs';
const bytes=fs.readFileSync(process.argv[2]);
const mod=await WebAssembly.compile(bytes);
const imports=WebAssembly.Module.imports(mod), exports=WebAssembly.Module.exports(mod);
if(imports.length) throw Error('unexpected imports');
const allowed=new Set(['alc_abi','alc_authority','alc_sample','alc_chip','memory','__data_end','__heap_base']);
if(exports.some(x=>!allowed.has(x.name))) throw Error('unexpected export');
const {exports:e}=await WebAssembly.instantiate(mod);let n=0;
function eq(a,b){if(a!==b)throw Error(`mismatch ${a} != ${b}`);n++;}
eq(e.alc_abi(),1);eq(e.alc_authority(),0);
for(const t of [...Array(720).keys(),4294967295])for(let j=0;j<3;j++)for(let f=0;f<5;f++)eq(e.alc_sample(t,j,f),sample(t,j,f));
for(const r of [0,1,127,128,254,255])for(const b of [0,1,127,128,254,255])for(const g of [0,1,127,128,254,255])for(const c of [0,1,127,128,254,255]){let w=r*65536+b*256+g;chips(w,c).forEach((v,i)=>eq(e.alc_chip(w,c,i),v));}
eq(e.alc_sample(0,3,0),-1);eq(e.alc_sample(0,0,5),-1);eq(e.alc_chip(0x1000000,0,0),-2147483648);eq(e.alc_chip(0,256,0),-2147483648);eq(e.alc_chip(0,0,7),-2147483648);
console.log(JSON.stringify({checks:n,imports,exports,authority:'HOLD'}));
