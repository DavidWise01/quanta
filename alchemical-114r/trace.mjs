import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import assert from 'node:assert/strict';
const {instance}=await WebAssembly.instantiate(readFileSync(process.argv[2]));
const run=instance.exports.transition;
const NONE=-1n;
const labels=['SEED','CLOCK_OR_STALE','CLOCK','PRESSURE','RECOVERY','WITHIN','TICK','QUARANTINED','BUSY','STALE','FRAME_PRESSURE','RESERVED','NO_ACTIVE','RETIREMENT_UNCONFIRMED','PREEMPTED','RETIRED'];
const alphabet=['stable','pressure','within','stale','reverse','admit','ack','fail'];
const lines=[];
for(const seed of [0,11,12])for(let path=0;path<512;path++){
 let last=NONE,high=NONE,good=0,flags=0,t=0n;
 function step(event,n=t){const a=[last,high,good,flags,event,t,n];const out=Array.from({length:5},(_,i)=>run(...a,i));last=out[0];high=out[1];good=Number(out[2]);flags=Number(out[3]);const r=labels[Number(out[4])];assert.ok(r);return r;}
 step(0);for(let i=0;i<seed;i++){t+=16000n;step(0);}
 for(let i=0;i<3;i++){
 const e=alphabet[(path>>(3*(2-i)))&7];let r;
 switch(e){case 'stable':t+=16000n;r=step(0);break;case 'pressure':t+=33334n;r=step(0);break;case 'within':t+=20001n;r=step(0);break;case 'stale':t+=50001n;r=step(1);break;case 'reverse':r=step(1,t-1n);break;case 'admit':r=step(2);break;case 'ack':r=step(3);break;case 'fail':r=step(4);break;}
 lines.push([seed,path,i,e,r,last===NONE?'-':last.toString(),high===NONE?'-':high.toString(),good,flags&1,(flags>>1)&1,(flags>>2)&1,(flags>>3)&1,'HOLD'].join('|'));
 }
}
const trace=lines.join('\n')+'\n';assert.equal(lines.length,4608);
writeFileSync(process.argv[3],trace,{flag:'wx'});
console.log(createHash('sha256').update(trace).digest('hex'));
