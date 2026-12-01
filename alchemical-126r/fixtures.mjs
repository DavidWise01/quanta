// ALCHEMICAL-126R — deterministic synthetic signed fixtures. .dlw
import {createHash,createPrivateKey,createPublicKey,sign} from 'node:crypto';
import {writeFileSync} from 'node:fs';
import assert from 'node:assert/strict';
import {extension} from '../alchemical-124r/extension.mjs';
const hash=b=>createHash('sha256').update(b).digest('hex');
const zero='0'.repeat(64),journal='ab'.repeat(32);
const privateKey=createPrivateKey({key:Buffer.concat([Buffer.from('302e020100300506032b657004220420','hex'),Buffer.alloc(32,7)]),format:'der',type:'pkcs8'});
const publicKey=createPublicKey(privateKey),spki=publicKey.export({format:'der',type:'spki'}),pem=publicKey.export({format:'pem',type:'spki'});
const key_id=hash(spki);
function record(seq,prev,kind,challenge){
 const trust='cd'.repeat(32),binding='ef'.repeat(32);
 return {seq,prev,kind,challenge,trust,binding,digest:hash(JSON.stringify([seq,prev,kind,challenge,trust,binding]))};
}
function anchor(records,head){
 const a={journal_id:journal,records,head,key_id};
 return {...a,signature:sign(null,Buffer.from(JSON.stringify(['ALCHEMICAL-123R:v1',journal,records,head,key_id])),privateKey).toString('hex')};
}
const r1=record(1,zero,'ISSUE','11'.repeat(32)),r2=record(2,r1.digest,'CONSUME',r1.challenge),r3=record(3,r2.digest,'ISSUE','22'.repeat(32));
const fork=record(1,zero,'ISSUE','33'.repeat(32)),fork2=record(2,fork.digest,'ISSUE','44'.repeat(32));
const bytes=(...rows)=>Buffer.from(rows.map(r=>JSON.stringify(r)+'\n').join(''));
const a=anchor(1,r1.digest);
const cases=[];
function add(name,b,p,min,status){
 const r=extension(b,p,pem,journal,min);assert.equal(r.status,status,name);
 const expected={status,detail:status.endsWith('CUSTODY_UNVERIFIED')?r.detail:null};
 cases.push({name,snapshot_hex:b.toString('hex'),anchor:p,minimum:min,expected});
}
add('checkpoint',bytes(r1),a,1,'CHECKPOINT_MATCH_CUSTODY_UNVERIFIED');
add('extension',bytes(r1,r2,r3),a,1,'EXTENSION_MATCH_CUSTODY_UNVERIFIED');
add('fork',bytes(fork,fork2),a,1,'DIVERGENT_PREFIX');
add('rollback',bytes(),a,1,'ROLLBACK_DETECTED');
add('stale',bytes(r1),a,2,'ANCHOR_STALE');
add('signature',bytes(r1),{...a,signature:'00'.repeat(64)},1,'ANCHOR_INVALID');
add('duplicate',bytes(r1,r2,record(3,r2.digest,'CONSUME',r1.challenge)),a,1,'JOURNAL_INVALID');
add('torn',Buffer.concat([bytes(r1),Buffer.from('{')]),a,1,'JOURNAL_INVALID');
add('genesis',bytes(r1,r2),anchor(0,zero),0,'EXTENSION_MATCH_CUSTODY_UNVERIFIED');
const out=JSON.stringify({synthetic:true,journal,spki_hex:spki.toString('hex'),cases})+'\n';
writeFileSync(process.argv[2],out,{flag:'wx'});
console.log(JSON.stringify({cases:cases.length,sha256:hash(out),authority:'HOLD'}));
