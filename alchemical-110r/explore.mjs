import assert from 'node:assert/strict';
import {machine} from '../alchemical-109r/machine.mjs';
const alphabet=['stable','pressure','within','stale','reverse','admit','ack','fail'];
let transitions=0,checks=0,paths=0;const states=new Set();
function check(x){assert.ok(x);checks++;}
function run(seed,events){const m=machine();let t=0;m.observe(t,t);for(let i=0;i<seed;i++){t+=16000;m.observe(t,t);}
 for(const e of events){const before=m.snapshot();let r;
 switch(e){case 'stable':t+=16000;r=m.observe(t,t);break;case 'pressure':t+=33334;r=m.observe(t,t);break;case 'within':t+=20001;r=m.observe(t,t);break;case 'stale':t+=50001;r=m.tick(t);break;case 'reverse':r=m.tick(t-1);break;case 'admit':r=m.admit(t);break;case 'ack':r=m.retire(true);break;case 'fail':r=m.retire(false);break;}
 const s=m.snapshot();transitions++;states.add(JSON.stringify([s.good,s.open,s.active,s.cancel,s.quarantine,s.last===null]));
 check(s.authority==='HOLD');check(s.good>=0&&s.good<=12);check(!s.quarantine||!s.open);check(!before.quarantine||s.quarantine);check(!s.cancel||s.active);check(before.high===null||s.high>=before.high);check(r!=='RESERVED'||(!before.active&&!before.quarantine&&before.open));check(!before.cancel||!s.active||s.cancel);check(e!=='fail'||!before.active||s.quarantine);}
 paths++;
}
function walk(seed,prefix,depth){if(depth===0){run(seed,prefix);return;}for(const e of alphabet)walk(seed,[...prefix,e],depth-1);}
for(const seed of [0,11,12])walk(seed,[],5);
console.log(JSON.stringify({runtime:process.version,alphabet,depth:5,seeds:[0,11,12],paths,transitions,checks,abstractStates:states.size},null,2));
