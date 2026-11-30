// ALCHEMICAL-091R: single-flight transfer; caller retains no buffer ownership. .dlw
export function transit(makeWorker, timeoutMs=10000){
 let busy=false;
 const result=status=>Object.freeze({status,authority:'HOLD',historicalWrites:0});
 return async function send(buffer){
  if(busy)return result('BUSY');
  if(!(buffer instanceof ArrayBuffer)||buffer.byteLength!==197552)return result('SIZE_OR_TYPE');
  busy=true;let worker,timer;
  try{
   worker=makeWorker();
   return await new Promise(resolve=>{
    worker.onmessage=e=>{const r=e.data;resolve(r?.status==='ADMITTED_EVIDENCE'&&r.count===1024?Object.freeze({status:r.status,count:1024,authority:'HOLD',historicalWrites:0}):result('REJECTED'));};
    worker.onerror=()=>resolve(result('WORKER_FAILURE'));
    timer=setTimeout(()=>resolve(result('TIMEOUT')),timeoutMs);
    try{worker.postMessage(buffer,[buffer]);}catch{resolve(result('TRANSFER_FAILURE'));}
   });
  }catch{return result('WORKER_FAILURE');}finally{clearTimeout(timer);try{worker?.terminate();}finally{busy=false;}}
 };
}
