// .dlw — bounded caller response, permanent quarantine on uncertain retirement.
export function watchdog(start,{activeMs=10000,retireMs=2000}={}){
 if(![activeMs,retireMs].every(x=>Number.isFinite(x)&&x>0&&x<=2147483647))throw Error('configuration');
 let state='IDLE';
 const result=status=>Object.freeze({status,authority:'HOLD',historicalWrites:0});
 return Object.freeze({state:()=>state,async run(buffer,signal){
 if(state!=='IDLE')return result(state==='QUARANTINED'?state:'BUSY');
 if(signal?.aborted)return result('PREEMPTED');
 state='ACTIVE';const c=new AbortController();let activeTimer,retireTimer,settled=false;
 return await new Promise(resolve=>{
 const finish=(status,retired)=>{if(settled)return;settled=true;clearTimeout(activeTimer);clearTimeout(retireTimer);signal?.removeEventListener('abort',cancel);state=retired?'IDLE':'QUARANTINED';resolve(result(status));};
 const cancel=()=>{if(settled||c.signal.aborted)return;state='RETIRING';clearTimeout(activeTimer);retireTimer=setTimeout(()=>finish('RETIREMENT_UNCONFIRMED',false),retireMs);c.abort();};
 signal?.addEventListener('abort',cancel,{once:true});
 activeTimer=setTimeout(cancel,activeMs);
 if(signal?.aborted)cancel();
 Promise.resolve().then(()=>start(buffer,c.signal)).then(r=>{
 if(settled)return;
 if(r?.retired!==true)return finish('RETIREMENT_UNCONFIRMED',false);
 finish(c.signal.aborted?'PREEMPTED':r.status==='ADMITTED_EVIDENCE'?'ADMITTED_EVIDENCE':'REJECTED',true);
 },()=>finish('RETIREMENT_UNCONFIRMED',false));
 });
 }});
}
