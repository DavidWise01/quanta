// ALCHEMICAL-101R: Node worker exit is the retirement witness. .dlw
import {Worker} from 'node:worker_threads';
export async function start(buffer,signal){
 if(signal?.aborted)return {status:'PREEMPTED',retired:true};
 if(!(buffer instanceof ArrayBuffer)||buffer.byteLength!==197552)return {status:'REJECTED',retired:true};
 const worker=new Worker(new URL('./worker.mjs',import.meta.url));
 return new Promise(resolve=>{
 let status='REJECTED',cancelled=false;
 const cancel=()=>{cancelled=true;worker.terminate().catch(()=>{});};
 worker.on('error',()=>{status='REJECTED';});
 worker.once('message',r=>{if(r?.status==='ADMITTED_EVIDENCE'&&r.count===1024)status='ADMITTED_EVIDENCE';});
 worker.once('exit',code=>{signal?.removeEventListener('abort',cancel);resolve({status:cancelled?'PREEMPTED':code===0?status:'REJECTED',retired:true});});
 signal?.addEventListener('abort',cancel,{once:true});
 if(signal?.aborted){cancel();return;}
 try{worker.postMessage(buffer,[buffer]);}catch{status='REJECTED';worker.terminate().catch(()=>{});}
 });
}
