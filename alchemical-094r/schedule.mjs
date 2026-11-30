// ALCHEMICAL-094R: monotonic freshness and hysteresis. .dlw
export function scheduler(send, {clock=()=>performance.now(), pressure=1000/30, recovery=20, freshMs=50, streak=12}={}) {
 if (![pressure,recovery,freshMs].every(x=>Number.isFinite(x)&&x>0)||recovery>=pressure||!Number.isInteger(streak)||streak<1||streak>1024) throw Error('configuration');
 let last=null, seen=null, good=0, open=false, busy=false;
 const reset=()=>{good=0;open=false;last=null;};
 const now=()=>{const t=clock();if(!Number.isFinite(t)||(seen!==null&&t<seen)){reset();return null;}seen=t;return t;};
 const result=status=>Object.freeze({status,authority:'HOLD',historicalWrites:0});
 function freshness(t){if(t===null||last===null||t-last>freshMs){reset();return false;}return true;}
 return Object.freeze({observe(t){const n=now();if(n===null||!Number.isFinite(t)||t>n||n-t>freshMs||(last!==null&&t<=last)){reset();return false;}if(last!==null){const d=t-last;if(d>pressure){good=0;open=false;}else if(d<=recovery){good=Math.min(streak,good+1);if(good===streak)open=true;}else{good=0;}}last=t;return true;},report(){const fresh=freshness(now());return Object.freeze({fresh,open,good,busy});},async admit(buffer){const fresh=freshness(now());if(busy)return result('BUSY');if(!fresh)return result('STALE');if(!open)return result('FRAME_PRESSURE');busy=true;try{return await send(buffer);}catch{return result('TRANSPORT_FAILURE');}finally{busy=false;}}});
}
