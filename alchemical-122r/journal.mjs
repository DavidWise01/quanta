// ALCHEMICAL-122R — single-writer challenge journal, append-only logical ancestry. .dlw
import {createHash,createPublicKey,randomBytes} from 'node:crypto';
import {openSync,closeSync,readFileSync,writeSync,fsyncSync,unlinkSync} from 'node:fs';
import {witness} from '../alchemical-121r/witness.mjs';
const hash=v=>createHash('sha256').update(v).digest('hex');
const hex=v=>typeof v==='string'&&/^[0-9a-f]{64}$/.test(v);
const genesis='0'.repeat(64);
const roles=['SOURCE','EXECUTION','ARTIFACT'];
export function trustDigest(trust){
 if(Object.keys(trust).length!==3)throw Error('TRUST_INVALID');
 const keys=roles.map(role=>{const k=createPublicKey(trust[role]);if(k.asymmetricKeyType!=='ed25519')throw Error('TRUST_INVALID');return hash(k.export({type:'spki',format:'der'}));});
 if(new Set(keys).size!==3)throw Error('KEY_REUSE');
 return hash(JSON.stringify(keys));
}
function parse(path){
 let raw;try{raw=readFileSync(path,'utf8');}catch(e){if(e.code==='ENOENT')return {head:genesis,seq:0,issued:new Map(),used:new Set()};throw e;}
 if(raw&&!raw.endsWith('\n'))throw Error('TORN_JOURNAL');
 let head=genesis,seq=0;const issued=new Map(),used=new Set();
 for(const line of raw.split('\n').slice(0,-1)){
 const r=JSON.parse(line);
 if(r.seq!==seq+1||r.prev!==head||!hex(r.challenge)||!hex(r.trust)||!hex(r.binding)||r.digest!==hash(JSON.stringify([r.seq,r.prev,r.kind,r.challenge,r.trust,r.binding])))throw Error('ANCESTRY_INVALID');
 if(r.kind==='ISSUE'){if(issued.has(r.challenge))throw Error('DUPLICATE_ISSUE');issued.set(r.challenge,r);}
 else if(r.kind==='CONSUME'){const i=issued.get(r.challenge);if(!i||used.has(r.challenge)||i.trust!==r.trust||i.binding!==r.binding)throw Error('CONSUMPTION_INVALID');used.add(r.challenge);}
 else throw Error('EVENT_INVALID');
 seq=r.seq;head=r.digest;
 }
 return {head,seq,issued,used};
}
function binding(c){return hash(JSON.stringify([c.repository,c.head_sha,c.workflow,c.run_id,c.run_attempt,c.artifact_id,c.trace_sha256,c.manifest_sha256]));}
function append(path,s,kind,challenge,trust,b){
 const r={seq:s.seq+1,prev:s.head,kind,challenge,trust,binding:b};
 r.digest=hash(JSON.stringify([r.seq,r.prev,r.kind,r.challenge,r.trust,r.binding]));
 const fd=openSync(path,'a',0o600);
 try{const bytes=Buffer.from(JSON.stringify(r)+'\n');if(writeSync(fd,bytes)!==bytes.length)throw Error('SHORT_WRITE');fsyncSync(fd);}finally{closeSync(fd);}
 return r;
}
function locked(path,fn){
 const lock=path+'.lock',fd=openSync(lock,'wx',0o600);
 try{return fn(parse(path));}finally{closeSync(fd);unlinkSync(lock);}
}
export function issue(path,commit,trust,expectedHead){
 return locked(path,s=>{
 if(s.head!==expectedHead)throw Error('STALE_HEAD');
 const challenge=randomBytes(32).toString('hex');
 if(s.issued.has(challenge))throw Error('CHALLENGE_COLLISION');
 return Object.freeze({...append(path,s,'ISSUE',challenge,trustDigest(trust),binding(commit)),authority:'HOLD'});
 });
}
export function consume(path,c,receipts,trust,expectedHead){
 return locked(path,s=>{
 if(s.head!==expectedHead)throw Error('STALE_HEAD');
 const i=s.issued.get(c.challenge);
 if(!i)throw Error('UNKNOWN_CHALLENGE');
 if(s.used.has(c.challenge))throw Error('REPLAY');
 const t=trustDigest(trust),b=binding(c);
 if(i.trust!==t||i.binding!==b)throw Error('ISSUANCE_MISMATCH');
 const w=witness(c,receipts,trust,i.challenge);
 if(w.status!=='THREE_SIGNATURES_VALID_CUSTODY_UNVERIFIED')throw Error(w.status);
 return Object.freeze({...append(path,s,'CONSUME',c.challenge,t,b),authority:'HOLD',custody:'UNVERIFIED'});
 });
}
export function inspect(path){const s=parse(path);return Object.freeze({head:s.head,records:s.seq,issued:s.issued.size,consumed:s.used.size,authority:'HOLD'});}
