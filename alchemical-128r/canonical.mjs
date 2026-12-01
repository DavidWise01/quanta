// ALCHEMICAL-128R — strict journal byte language. .dlw
import {extension} from '../alchemical-124r/extension.mjs';
const LIMIT=16*1024*1024;
const hex=s=>typeof s==='string'&&/^[0-9a-f]{64}$/.test(s);
export function canonical(bytes){
 if(!Buffer.isBuffer(bytes)||bytes.length>LIMIT)return 'SNAPSHOT_INVALID';
 if(bytes.length===0)return null;
 if(bytes[bytes.length-1]!==10||bytes.some(b=>b>127))return 'NONCANONICAL_BYTES';
 for(const line of bytes.toString('ascii').split('\n').slice(0,-1)){
  let r;try{r=JSON.parse(line);}catch{return 'NONCANONICAL_BYTES';}
  if(!r||!Number.isSafeInteger(r.seq)||r.seq<1||!['ISSUE','CONSUME'].includes(r.kind)||![r.prev,r.challenge,r.trust,r.binding,r.digest].every(hex))return 'NONCANONICAL_BYTES';
  const exact=JSON.stringify({seq:r.seq,prev:r.prev,kind:r.kind,challenge:r.challenge,trust:r.trust,binding:r.binding,digest:r.digest});
  if(line!==exact)return 'NONCANONICAL_BYTES';
 }
 return null;
}
export function admitted(bytes,...args){
 const error=canonical(bytes);
 return error?Object.freeze({status:error,detail:'byte admission',authority:'HOLD',historicalWrites:0}):extension(bytes,...args);
}
