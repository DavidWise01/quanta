// ALCHEMICAL-100R — centennial composition. .dlw
import {containment} from '../alchemical-095r/preempt.mjs';
import {watchdog} from '../alchemical-095q/watchdog.mjs';
import {ownership} from '../alchemical-099r/ownership.mjs';
// start must transfer the buffer, verify canonical evidence, and acknowledge actual retirement.
export function chamber({locks,journal,witness,start,scheduling,deadlines}){
 const owner=ownership(locks,journal,witness);
 const guard=watchdog(start,deadlines);
 const scheduler=containment(async(buffer,signal)=>{
  let transport=null;
  const committed=await owner.run(async()=>{
   if(signal.aborted){transport={status:'PREEMPTED'};return {...transport,retired:true};}
   transport=await guard.run(buffer,signal);
   return {...transport,retired:guard.state()==='IDLE'};
  });
  // Never treat a failed commitment or unresolved reservation as confirmed retirement.
  const retired=['ADMITTED_EVIDENCE','REJECTED'].includes(committed.status);
  return {retired,status:retired&&transport?.status==='ADMITTED_EVIDENCE'?'ADMITTED_EVIDENCE':'REJECTED'};
 },scheduling);
 return Object.freeze({observe:scheduler.observe,tick:scheduler.tick,async admit(buffer){
  if(!(buffer instanceof ArrayBuffer)||buffer.byteLength!==197552)return Object.freeze({status:'SIZE_OR_TYPE',authority:'HOLD',historicalWrites:0});
  return scheduler.admit(buffer);
 }});
}
