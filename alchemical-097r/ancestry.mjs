// ALCHEMICAL-097R — read-only reservation ancestry. .dlw
const ZERO='0'.repeat(64);
const hex=s=>typeof s==='string'&&/^[0-9a-f]{64}$/.test(s);
export async function receiptHash(seq,id,kind,previous){
 const bytes=new TextEncoder().encode(JSON.stringify(['ALCHEMICAL-097R:v1',seq,id,kind,previous]));
 return Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',bytes)),x=>x.toString(16).padStart(2,'0')).join('');
}
export async function inspect(input,witness){
 const result=(status,extra={})=>Object.freeze({status,...extra,authority:'HOLD',historicalWrites:0});
 if(!Array.isArray(input)||input.length>1024)return result('INVALID');
 const rows=input.map(r=>r&&({seq:r.seq,id:r.id,kind:r.kind,previous:r.previous,hash:r.hash}));
 const w=witness&&{sequence:witness.sequence,hash:witness.hash};
 let previous=ZERO,pending=null;
 for(let i=0;i<rows.length;i++){
 const r=rows[i],seq=i+1;
 if(!r||r.seq!==seq||r.previous!==previous||!hex(r.hash))return result('INVALID');
 if(r.kind==='RESERVE'&&pending===null&&r.id===String(seq))pending=r.id;
 else if(r.kind==='RETIRE'&&pending!==null&&r.id===pending)pending=null;
 else return result('INVALID');
 if(r.hash!==await receiptHash(seq,r.id,r.kind,previous))return result('INVALID');
 previous=r.hash;
 }
 if(!w)return result('UNWITNESSED');
 if(!Number.isInteger(w.sequence)||w.sequence<0||w.sequence>1024||!hex(w.hash)||(w.sequence===0&&w.hash!==ZERO))return result('INVALID_WITNESS');
 if(rows.length<w.sequence)return result('ROLLBACK');
 if((w.sequence===0?ZERO:rows[w.sequence-1].hash)!==w.hash)return result('FORK');
 if(rows.length>w.sequence)return result('UNWITNESSED_EXTENSION');
 if(pending!==null)return result('UNRESOLVED',{pending});
 if(rows.length+2>1024)return result('CAPACITY');
 return result('MATCH',{sequence:rows.length,hash:previous});
}
