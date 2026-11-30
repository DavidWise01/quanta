// .dlw — integrated synthetic computational load qualification.
import {chamber} from '../alchemical-100r/chamber.mjs';
import {start} from '../alchemical-101r/adapter.mjs';
import {readFileSync} from 'node:fs';
import {createHash,webcrypto} from 'node:crypto';
import assert from 'node:assert/strict';
if(!globalThis.crypto)globalThis.crypto=webcrypto;
const bytes=readFileSync(new URL('../alchemical-088r/vectors.json',import.meta.url));
assert.equal(createHash('sha256').update(bytes).digest('hex'),'f374158028fe6c85ac06f5fabde065b6ff494beef9fc9c1f8cb0ec6f63cd08bb');
let rows=[],w={sequence:0,hash:'0'.repeat(64)},held=false;
const copy=x=>JSON.parse(JSON.stringify(x));
const locks={async request(n,o,f){if(held)return f(null);held=true;try{return await f({name:n});}finally{held=false;}}};
const journal={read:async()=>copy(rows),append:async(old,r)=>{assert.deepEqual(old,rows);rows.push(copy(r));}};
const witness={read:async()=>copy(w),advance:async(old,n)=>{assert.deepEqual(old,w);w=copy(n);}};
const c=chamber({locks,journal,witness,start});
let previous=performance.now(),calls=0,acc=0;const intervals=[],cycles=[];
const timer=setInterval(()=>{const t=performance.now();intervals.push(t-previous);previous=t;c.observe(t);for(let i=0;i<46440;i++)acc=(Math.imul(acc,1664525)+1013904223)|0;calls+=46440;},16);
try{
 for(let i=0;i<20;i++){
 const deadline=performance.now()+3000;
 while(!c.tick().open&&performance.now()<deadline)await new Promise(r=>setTimeout(r,16));
 if(!c.tick().open){cycles.push({status:'RECOVERY_TIMEOUT'});break;}
 const b=Uint8Array.from(bytes).buffer,t=performance.now(),r=await c.admit(b);
 cycles.push({status:r.status,ms:performance.now()-t,detached:b.byteLength===0,authority:r.authority});
 assert.equal(r.authority,'HOLD');
 if(!['ADMITTED_EVIDENCE','PREEMPTED'].includes(r.status))break;
 }
}finally{clearInterval(timer);}
const sorted=[...intervals].sort((a,b)=>a-b);
const q=p=>sorted.length?sorted[Math.ceil(sorted.length*p)-1]:null;
console.log(JSON.stringify({runtime:process.version,synthetic:true,storage:'memory',calls,acc,cycles,receipts:rows.length,highwater:w,intervals:{count:sorted.length,p50:q(.5),p95:q(.95),max:q(1),overBudget:sorted.filter(x=>x>1000/30).length}},null,2));
