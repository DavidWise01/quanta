// ALCHEMICAL-115R — bounded register readback and full trace parity. .dlw
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
const {instance}=await WebAssembly.instantiate(readFileSync(process.argv[2]));
const {memory,register_ptr,transition_packed}=instance.exports;
const NONE=-1n,MAX=9007199254740991n;
function step(last,high,good,flags,event,t,n){
 const code=transition_packed(last,high,good,flags,event,t,n);
 const ptr=register_ptr()>>>0;
 assert.equal(ptr%8,0);assert.ok(ptr+40<=memory.buffer.byteLength);
 const v=new DataView(memory.buffer,ptr,40);
 return {code,words:Array.from({length:5},(_,i)=>v.getBigInt64(i*8,true))};
}
for(const a of [[MAX+1n,NONE,0,0,0],[0n,NONE,0,0,0],[NONE,NONE,13,0,0],[NONE,NONE,0,16,0],[NONE,NONE,0,4,0],[0n,0n,0,9,0],[NONE,NONE,0,0,5]]){
 const r=step(...a,0n,0n);assert.equal(r.code,1);assert.deepEqual(r.words,[NONE,NONE,0n,0n,NONE]);
}
const labels=['SEED','CLOCK_OR_STALE','CLOCK','PRESSURE','RECOVERY','WITHIN','TICK','QUARANTINED','BUSY','STALE','FRAME_PRESSURE','RESERVED','NO_ACTIVE','RETIREMENT_UNCONFIRMED','PREEMPTED','RETIRED'];
const alphabet=['stable','pressure','within','stale','reverse','admit','ack','fail'];
const lines=[];
let calls=0;
for(const seed of [0,11,12])for(let path=0;path<512;path++){
 let last=NONE,high=NONE,good=0,flags=0,t=0n;
 function run(event,n=t){calls++;const r=step(last,high,good,flags,event,t,n);assert.equal(r.code,0);last=r.words[0];high=r.words[1];good=Number(r.words[2]);flags=Number(r.words[3]);const label=labels[Number(r.words[4])];assert.ok(label);return label;}
 run(0);for(let i=0;i<seed;i++){t+=16000n;run(0);}
 for(let i=0;i<3;i++){
 const e=alphabet[(path>>(3*(2-i)))&7];let r;
 switch(e){case 'stable':t+=16000n;r=run(0);break;case 'pressure':t+=33334n;r=run(0);break;case 'within':t+=20001n;r=run(0);break;case 'stale':t+=50001n;r=run(1);break;case 'reverse':r=run(1,t-1n);break;case 'admit':r=run(2);break;case 'ack':r=run(3);break;case 'fail':r=run(4);break;}
 lines.push([seed,path,i,e,r,last===NONE?'-':last.toString(),high===NONE?'-':high.toString(),good,flags&1,(flags>>1)&1,(flags>>2)&1,(flags>>3)&1,'HOLD'].join('|'));
 }
}
const trace=lines.join('\n')+'\n';assert.equal(lines.length,4608);
writeFileSync(process.argv[3],trace,{flag:'wx'});
assert.equal(trace,readFileSync(process.argv[4],'utf8'));
console.log(JSON.stringify({rows:lines.length,calls,malformedCases:7,sha256:createHash('sha256').update(trace).digest('hex'),authority:'HOLD'}));
