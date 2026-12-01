// ALCHEMICAL-123R — read-only externally signed highwater comparison. .dlw
import {createPublicKey,createHash,verify} from 'node:crypto';
import {inspect} from '../alchemical-122r/journal.mjs';
const hex=v=>typeof v==='string'&&/^[0-9a-f]{64}$/.test(v);
const count=v=>Number.isSafeInteger(v)&&v>=0;
const hash=v=>createHash('sha256').update(v).digest('hex');
const result=(status,detail)=>Object.freeze({status,detail,authority:'HOLD',historicalWrites:0});
export function message(a){return Buffer.from(JSON.stringify(['ALCHEMICAL-123R:v1',a.journal_id,a.records,a.head,a.key_id]));}
export function reconcile(path,a,publicKey,expectedJournal,minimumRecords){
 try{
 if(!hex(expectedJournal)||!count(minimumRecords)||!a||a.journal_id!==expectedJournal||!count(a.records)||!hex(a.head)||!hex(a.key_id)||typeof a.signature!=='string'||!/^[0-9a-f]{128}$/.test(a.signature))return result('ANCHOR_INVALID','shape or identity');
 const key=createPublicKey(publicKey);
 if(key.asymmetricKeyType!=='ed25519'||hash(key.export({type:'spki',format:'der'}))!==a.key_id||!verify(null,message(a),key,Buffer.from(a.signature,'hex')))return result('ANCHOR_INVALID','signature or key');
 if(a.records<minimumRecords)return result('ANCHOR_STALE','external minimum');
 const s=inspect(path);
 if(s.records<a.records)return result('ROLLBACK_DETECTED','local count below checkpoint');
 if(s.records>a.records)return result('UNANCHORED_PROGRESS','local count above checkpoint; ancestry not established');
 if(s.head!==a.head)return result('DIVERGENT_HEAD','equal count, different commitment');
 return result('CHECKPOINT_MATCH_CUSTODY_UNVERIFIED',s.head);
 }catch{return result('JOURNAL_OR_ANCHOR_INVALID','read or parse failure');}
}
