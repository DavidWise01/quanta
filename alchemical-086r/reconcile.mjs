// ALCHEMICAL-086R — read-only temporal reconciliation. .dlw
const ZERO='0'.repeat(64);
const DIGEST='2613119fa9a798909408a30947fdfdd1014b46c8613fc1d5d97b90d871a04420';
const hex=x=>typeof x==='string'&&/^[0-9a-f]{64}$/.test(x);
const sha=async s=>Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',new TextEncoder().encode(s))),x=>x.toString(16).padStart(2,'0')).join('');
const pre=(n,p)=>JSON.stringify(['ALCHEMICAL-085:v1',n,p,46440,DIGEST,1114112,185760,'HOLD']);
export async function reconcile(rows,witness){
 const result=status=>Object.freeze({status,authority:'HOLD',historicalWrites:0});
 if(!Array.isArray(rows)||rows.length>1024)return result('INVALID');
 let previous=ZERO;
 for(let i=0;i<rows.length;i++){
  const r=rows[i];
  if(!r||r.sequence!==i+1||r.previous!==previous||r.calls!==46440||r.digest!==DIGEST||r.linearBytes!==1114112||r.outputBytes!==185760||r.authority!=='HOLD'||r.hash!==await sha(pre(i+1,previous)))return result('INVALID');
  previous=r.hash;
 }
 if(witness==null)return result('UNWITNESSED');
 if(!Number.isInteger(witness.sequence)||witness.sequence<0||witness.sequence>1024||!hex(witness.hash)||(witness.sequence===0&&witness.hash!==ZERO))return result('INVALID_WITNESS');
 if(rows.length<witness.sequence)return result('ROLLBACK');
 const ancestor=witness.sequence===0?ZERO:rows[witness.sequence-1].hash;
 if(ancestor!==witness.hash)return result('FORK');
 return result(rows.length===witness.sequence?'MATCH':'EXTENSION');
}
