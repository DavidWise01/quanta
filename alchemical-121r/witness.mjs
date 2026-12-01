// ALCHEMICAL-121R — three role-bound Ed25519 witnesses. .dlw
import {createPublicKey,createHash,verify} from 'node:crypto';
const roles=['SOURCE','EXECUTION','ARTIFACT'];
const hex=(v,n)=>typeof v==='string'&&new RegExp('^[0-9a-f]{'+n+'}$').test(v);
const pos=v=>Number.isSafeInteger(v)&&v>0;
const result=(status,detail)=>Object.freeze({status,detail,authority:'HOLD',historicalWrites:0});
export function message(c,role){
 return Buffer.from(JSON.stringify(['ALCHEMICAL-121R:v1',role,c.repository,c.head_sha,c.workflow,c.run_id,c.run_attempt,c.artifact_id,c.challenge,c.trace_sha256,c.manifest_sha256]));
}
export function witness(c,receipts,trust,expectedChallenge){
 try{
 if(!c||c.repository!=='DavidWise01/quanta'||c.head_sha!=='678e922204653ab5847665f7c5712ff95f20ab38'||c.workflow!=='.github/workflows/alchemical-117r-register.yml'||![c.run_id,c.run_attempt,c.artifact_id].every(pos)||!hex(c.challenge,64)||!hex(expectedChallenge,64)||c.challenge!==expectedChallenge||!hex(c.trace_sha256,64)||!hex(c.manifest_sha256,64))return result('CHALLENGE_INVALID','commitment');
 if(!Array.isArray(receipts)||receipts.length!==3||!trust||Object.keys(trust).length!==3)return result('WITNESS_SET_INVALID','count');
 const seen=new Set(),keys=new Set();
 for(const role of roles){
 const matches=receipts.filter(r=>r?.role===role);
 if(matches.length!==1||!Object.hasOwn(trust,role))return result('WITNESS_SET_INVALID',role);
 const r=matches[0],key=createPublicKey(trust[role]);
 if(key.asymmetricKeyType!=='ed25519')return result('KEY_INVALID',role);
 const id=createHash('sha256').update(key.export({type:'spki',format:'der'})).digest('hex');
 if(keys.has(id))return result('KEY_REUSE',role);
 keys.add(id);
 if(r.key_id!==id||seen.has(r.key_id)||!hex(r.signature,128))return result('RECEIPT_INVALID',role);
 seen.add(id);
 if(!verify(null,message(c,role),key,Buffer.from(r.signature,'hex')))return result('SIGNATURE_INVALID',role);
 }
 return result('THREE_SIGNATURES_VALID_CUSTODY_UNVERIFIED','distinct keys; independent control not established');
 }catch{return result('INVALID','parse or key');}
}
