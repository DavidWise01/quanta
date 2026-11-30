// .dlw — single-writer journal/witness commitment; no automatic repair.
import {inspect,receiptHash} from '../alchemical-097r/ancestry.mjs';
export function coordinator(journal,witness){
 let busy=false,blocked=false;
 const result=status=>Object.freeze({status,authority:'HOLD',historicalOverwrites:0});
 const read=async()=>({rows:await journal.read(),w:await witness.read()});
 const equal=(a,b)=>JSON.stringify(a)===JSON.stringify(b);
 async function append(s,kind,id){
  const seq=s.rows.length+1,previous=s.w.hash;
  const hash=await receiptHash(seq,id,kind,previous);
  const rows=[...s.rows,{seq,id,kind,previous,hash}],w={sequence:seq,hash};
  if(!equal(await read(),s))throw Error('conflict');
  await journal.append(s.rows,rows.at(-1));
  if(!equal(await journal.read(),rows)||!equal(await witness.read(),s.w))throw Error('journal readback');
  await witness.advance(s.w,w);
  const next=await read();
  if(!equal(next,{rows,w}))throw Error('witness readback');
  return next;
 }
 return Object.freeze({async run(start){
  if(blocked)return result('QUARANTINED');
  if(busy)return result('BUSY');
  busy=true;
  try{
   const s=await read(),v=await inspect(s.rows,s.w);
   if(v.status!=='MATCH')return result(v.status);
   const id=String(s.rows.length+1);
   const reserved=await append(s,'RESERVE',id);
   if((await inspect(reserved.rows,reserved.w)).status!=='UNRESOLVED')throw Error('reservation');
   const r=await start(id);
   if(r?.retired!==true){blocked=true;return result('RETIREMENT_UNCONFIRMED');}
   const retired=await append(reserved,'RETIRE',id);
   const end=await inspect(retired.rows,retired.w);
   if(!['MATCH','CAPACITY'].includes(end.status))throw Error('retirement');
   return result(r.status==='ADMITTED_EVIDENCE'?'ADMITTED_EVIDENCE':'REJECTED');
  }catch{blocked=true;return result('QUARANTINED');}finally{busy=false;}
 }});
}
