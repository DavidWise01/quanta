// ALCHEMICAL-095R: cooperative cancellation, fail-closed retirement. .dlw
export function containment(start,{pressure=1000/30,recovery=20,freshMs=50,streak=12,clock=()=>performance.now()}={}){
 if(![pressure,recovery,freshMs].every(x=>Number.isFinite(x)&&x>0)||recovery>=pressure||!Number.isInteger(streak)||streak<1||streak>1024)throw Error('configuration');
 let last=null,seen=null,good=0,open=false,active=null,quarantine=false;
 const result=status=>Object.freeze({status,authority:'HOLD',historicalWrites:0});
 const close=()=>{open=false;good=0;if(active)active.abort();};
 const now=()=>{const t=clock();if(!Number.isFinite(t)||(seen!==null&&t<seen)){close();last=null;return null;}seen=t;return t;};
 const fresh=t=>{if(t===null||last===null||t-last>freshMs){close();last=null;return false;}return true;};
 return Object.freeze({
 observe(t){const n=now();if(n===null||!Number.isFinite(t)||t>n||n-t>freshMs||(last!==null&&t<=last)){close();last=null;return false;}
 if(last!==null){const d=t-last;if(d>pressure)close();else if(d<=recovery){good=Math.min(streak,good+1);if(good===streak)open=true;}else good=0;}last=t;return true;},
 tick(){fresh(now());return Object.freeze({open,good,active:!!active,quarantine});},
 async admit(buffer){const ok=fresh(now());if(quarantine)return result('QUARANTINED');if(active)return result('BUSY');if(!ok)return result('STALE');if(!open)return result('FRAME_PRESSURE');
 const controller=new AbortController();active=controller;
 try{
 // Adapter contract: resolve only after retirement, with explicit acknowledgement.
 const r=await start(buffer,controller.signal);
 if(r?.retired!==true){quarantine=true;return result('RETIREMENT_UNCONFIRMED');}
 fresh(now());
 if(controller.signal.aborted)return result('PREEMPTED');
 return result(r.status==='ADMITTED_EVIDENCE'?'ADMITTED_EVIDENCE':'REJECTED');
 }catch{quarantine=true;return result('RETIREMENT_UNCONFIRMED');}finally{active=null;}
 }
 });
}
