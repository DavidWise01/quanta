// ALCHEMICAL-109R — integer temporal state machine. .dlw
import {classify} from '../alchemical-108r/lattice.mjs';
const valid=t=>Number.isSafeInteger(t)&&t>=0;
export function machine(){
 let last=null,high=null,good=0,open=false,active=false,cancel=false,quarantine=false;
 const close=()=>{open=false;good=0;if(active)cancel=true;};
 const clock=n=>{if(!valid(n)||(high!==null&&n<high)){close();last=null;return false;}high=n;return true;};
 const fresh=n=>{if(!clock(n)||last===null||n-last>50000){close();last=null;return false;}return true;};
 const snapshot=()=>Object.freeze({last,high,good,open,active,cancel,quarantine,authority:'HOLD'});
 return Object.freeze({
 observe(t,n){
 if(!clock(n)||!valid(t)||t>n||n-t>50000){close();last=null;return 'CLOCK_OR_STALE';}
 if(last===null){last=t;return 'SEED';}
 const k=classify(last,t,n);
 if(['CLOCK','INVALID','STALE'].includes(k)){close();last=null;return k;}
 last=t;
 if(k==='PRESSURE')close();
 else if(k==='RECOVERY'){good=Math.min(12,good+1);if(good===12&&!quarantine)open=true;}
 else good=0;
 return k;
 },
 tick(n){fresh(n);return snapshot();},
 admit(n){const ok=fresh(n);if(quarantine)return 'QUARANTINED';if(active)return 'BUSY';if(!ok)return 'STALE';if(!open)return 'FRAME_PRESSURE';active=true;cancel=false;return 'RESERVED';},
 retire(ack){if(!active)return 'NO_ACTIVE';if(ack!==true){quarantine=true;close();return 'RETIREMENT_UNCONFIRMED';}active=false;const outcome=cancel?'PREEMPTED':'RETIRED';cancel=false;return outcome;},
 snapshot
 });
}
