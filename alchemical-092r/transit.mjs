// ALCHEMICAL-092R: retirement acknowledgement; fail closed. .dlw
export function transit(makeWorker, timeoutMs=10000, retirementMs=2000){
 let state='IDLE';
 const result=(status,extra={})=>Object.freeze({status,...extra,authority:'HOLD',historicalWrites:0});
 return async function send(buffer){
  if(state!=='IDLE')return result(state==='QUARANTINED'?'QUARANTINED':'BUSY');
  if(!(buffer instanceof ArrayBuffer)||buffer.byteLength!==197552)return result('SIZE_OR_TYPE');
  state='ACTIVE';let worker,timer,retireTimer,out;
  try{worker=makeWorker();}catch{state='IDLE';return result('WORKER_FAILURE');}
  try{
   out=await new Promise(resolve=>{
    worker.onmessage=e=>resolve(e.data?.status==='ADMITTED_EVIDENCE'&&e.data.count===1024?result('ADMITTED_EVIDENCE',{count:1024}):result('REJECTED'));
    worker.onerror=()=>resolve(result('WORKER_FAILURE'));
    timer=setTimeout(()=>resolve(result('TIMEOUT')),timeoutMs);
    try{worker.postMessage(buffer,[buffer]);}catch{resolve(result('TRANSFER_FAILURE'));}
   });
  }catch{out=result('WORKER_FAILURE');}finally{clearTimeout(timer);}
  state='RETIRING';
  try{
   const ack=worker.terminate();
   if(!ack||typeof ack.then!=='function')throw Error('no retirement acknowledgement');
   await Promise.race([ack,new Promise((_,reject)=>{retireTimer=setTimeout(()=>reject(Error('retirement timeout')),retirementMs);})]);
   state='IDLE';return out;
  }catch{state='QUARANTINED';return result('RETIREMENT_UNCONFIRMED');}finally{clearTimeout(retireTimer);}
 };
}
