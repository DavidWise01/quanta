// ALCHEMICAL-124R — authenticated checkpoint, single-snapshot ancestry. .dlw
import {createPublicKey,createHash,verify} from 'node:crypto';
import {message} from '../alchemical-123r/anchor.mjs';
const hash=v=>createHash('sha256').update(v).digest('hex');
const hex=v=>typeof v==='string'&&/^[0-9a-f]{64}$/.test(v);
const count=v=>Number.isSafeInteger(v)&&v>=0;
const ZERO='0'.repeat(64);
const LIMIT=16*1024*1024;
const result=(status,detail)=>Object.freeze({status,detail,authority:'HOLD',historicalWrites:0});
export function extension(bytes,a,publicKey,expectedJournal,minimumRecords){
 try{
 if(!Buffer.isBuffer(bytes)||bytes.length>LIMIT)return result('SNAPSHOT_INVALID','type or capacity');
 if(!hex(expectedJournal)||!count(minimumRecords)||!a||a.journal_id!==expectedJournal||!count(a.records)||!hex(a.head)||!hex(a.key_id)||typeof a.signature!=='string'||!/^[0-9a-f]{128}$/.test(a.signature))return result('ANCHOR_INVALID','shape');
 const key=createPublicKey(publicKey);
 if(key.asymmetricKeyType!=='ed25519'||hash(key.export({type:'spki',format:'der'}))!==a.key_id||!verify(null,message(a),key,Buffer.from(a.signature,'hex')))return result('ANCHOR_INVALID','signature');
 if(a.records<minimumRecords)return result('ANCHOR_STALE','minimum');
 const raw=new TextDecoder('utf-8',{fatal:true}).decode(bytes);
 if(raw&&!raw.endsWith('\n'))return result('JOURNAL_INVALID','torn record');
 let seq=0,head=ZERO,prefix=a.records===0?ZERO:null;
 const issued=new Map(),used=new Set();
 for(const line of raw.split('\n').slice(0,-1)){
 const r=JSON.parse(line);
 if(Object.keys(r).length!==7||r.seq!==seq+1||r.prev!==head||!hex(r.challenge)||!hex(r.trust)||!hex(r.binding)||r.digest!==hash(JSON.stringify([r.seq,r.prev,r.kind,r.challenge,r.trust,r.binding])))return result('JOURNAL_INVALID','record ancestry');
 if(r.kind==='ISSUE'){if(issued.has(r.challenge))return result('JOURNAL_INVALID','duplicate issue');issued.set(r.challenge,r);}
 else if(r.kind==='CONSUME'){const i=issued.get(r.challenge);if(!i||used.has(r.challenge)||i.trust!==r.trust||i.binding!==r.binding)return result('JOURNAL_INVALID','consumption');used.add(r.challenge);}
 else return result('JOURNAL_INVALID','event');
 seq=r.seq;head=r.digest;if(seq===a.records)prefix=head;
 }
 if(seq<a.records)return result('ROLLBACK_DETECTED','short history');
 if(prefix!==a.head)return result('DIVERGENT_PREFIX','anchored prefix differs');
 return result(seq===a.records?'CHECKPOINT_MATCH_CUSTODY_UNVERIFIED':'EXTENSION_MATCH_CUSTODY_UNVERIFIED',Object.freeze({records:seq,head,extension:seq-a.records,snapshot_sha256:hash(bytes)}));
 }catch{return result('JOURNAL_OR_ANCHOR_INVALID','parse or key');}
}
