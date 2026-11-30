// Diodic evidence admission: fixed reference, no writes. .dlw
const SEAL='f374158028fe6c85ac06f5fabde065b6ff494beef9fc9c1f8cb0ec6f63cd08bb';
const HEAD='b06dc1f917879d5200dc65de04364ef90da30803513a5a4bb84ac0914ae3ba32';
const DIGEST='2613119fa9a798909408a30947fdfdd1014b46c8613fc1d5d97b90d871a04420';
const sha=async b=>Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',b)),v=>v.toString(16).padStart(2,'0')).join('');
export async function admit(input){
 const result=(status,count=0)=>Object.freeze({status,count,authority:'HOLD',historicalWrites:0});
 if(!(input instanceof Uint8Array)||input.byteLength!==197552)return result('SIZE_OR_TYPE');
 const bytes=Uint8Array.from(input);
 if(await sha(bytes)!==SEAL)return result('SEAL_MISMATCH');
 let rows;
 try{rows=JSON.parse(new TextDecoder('utf-8',{fatal:true}).decode(bytes));}catch{return result('INVALID_JSON')}
 if(!Array.isArray(rows)||rows.length!==1024)return result('INVALID_CAPACITY');
 let previous='0'.repeat(64);
 for(let i=0;i<rows.length;i++){
  const r=rows[i],n=i+1;
  const expected=await sha(new TextEncoder().encode(JSON.stringify(['ALCHEMICAL-085:v1',n,previous,46440,DIGEST,1114112,185760,'HOLD'])));
  if(!r||r.sequence!==n||r.previous!==previous||r.hash!==expected)return result('ANCESTRY_MISMATCH',i);
  previous=expected;
 }
 if(previous!==HEAD)return result('HEAD_MISMATCH');
 return result('ADMITTED_EVIDENCE',1024);
}
