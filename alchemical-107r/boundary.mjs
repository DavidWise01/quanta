import assert from 'node:assert/strict';
import {containment} from '../alchemical-095r/preempt.mjs';
// Integer threshold isolates equality from floating-point timestamp rounding.
const cases=[];
for(const [name,delta,observe,expected,open] of [
 ['below',32.999,true,'ADMITTED_EVIDENCE',true],['equal',33,true,'ADMITTED_EVIDENCE',true],['above',33.001,true,'PREEMPTED',false],
 ['freshness_equal',50,false,'ADMITTED_EVIDENCE',true],['freshness_above',50.001,false,'PREEMPTED',false],['clock_reversal',-1,false,'PREEMPTED',false]]){
 let t=0,release,signal;
 const c=containment((_b,s)=>{signal=s;return new Promise(r=>release=r);},{clock:()=>t,pressure:33});
 for(let i=0;i<13;i++){t+=16;c.observe(t);}
 const p=c.admit(null);t+=delta;if(observe)c.observe(t);else c.tick();
 assert.equal(c.tick().open,open);assert.equal(signal.aborted,!open);
 release({retired:true,status:'ADMITTED_EVIDENCE'});const r=await p;
 assert.equal(r.status,expected);assert.equal(r.authority,'HOLD');
 cases.push({name,delta,status:r.status,open});
}
console.log(JSON.stringify({cases,assertions:24,pressure:33,clock:'synthetic'},null,2));
