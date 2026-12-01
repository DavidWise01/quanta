import assert from 'node:assert/strict';
import {generateKeyPairSync,createHash,sign} from 'node:crypto';
import {message} from '../alchemical-123r/anchor.mjs';
import {extension} from './extension.mjs';
const hash=v=>createHash('sha256').update(v).digest('hex'),zero='0'.repeat(64),journal='ab'.repeat(32);
const {publicKey,privateKey}=generateKeyPairSync('ed25519'),pem=publicKey.export({type:'spki',format:'pem'});
const key_id=hash(publicKey.export({type:'spki',format:'der'}));
function rec(seq,prev,kind,challenge){const trust='cd'.repeat(32),binding='ef'.repeat(32);return {seq,prev,kind,challenge,trust,binding,digest:hash(JSON.stringify([seq,prev,kind,challenge,trust,binding]))};}
const r1=rec(1,zero,'ISSUE','11'.repeat(32)),r2=rec(2,r1.digest,'CONSUME',r1.challenge),r3=rec(3,r2.digest,'ISSUE','22'.repeat(32));
const fork=rec(1,zero,'ISSUE','33'.repeat(32)),fork2=rec(2,fork.digest,'ISSUE','44'.repeat(32));
const bytes=(...rows)=>Buffer.from(rows.map(r=>JSON.stringify(r)+'\n').join(''));
function anchor(records,head){const a={journal_id:journal,records,head,key_id};return {...a,signature:sign(null,message(a),privateKey).toString('hex')};}
const a=anchor(1,r1.digest);
let checks=0;
function check(b,p,min,status){const copy=Buffer.from(b),r=extension(b,p,pem,journal,min);assert.equal(r.status,status);assert.equal(r.authority,'HOLD');assert.equal(r.historicalWrites,0);assert.deepEqual(b,copy);checks+=4;return r;}
check(bytes(r1),a,1,'CHECKPOINT_MATCH_CUSTODY_UNVERIFIED');
const valid=check(bytes(r1,r2,r3),a,1,'EXTENSION_MATCH_CUSTODY_UNVERIFIED');assert.equal(valid.detail.extension,2);checks++;
check(bytes(fork,fork2),a,1,'DIVERGENT_PREFIX');
check(bytes(),a,1,'ROLLBACK_DETECTED');
check(bytes(r1),a,2,'ANCHOR_STALE');
check(bytes(r1),{...a,signature:'00'.repeat(64)},1,'ANCHOR_INVALID');
check(bytes(r1,r2,rec(3,r2.digest,'CONSUME',r1.challenge)),a,1,'JOURNAL_INVALID');
check(Buffer.concat([bytes(r1),Buffer.from('{')]),a,1,'JOURNAL_INVALID');
check(Buffer.alloc(16*1024*1024+1),a,1,'SNAPSHOT_INVALID');
check(bytes(r1,r2),anchor(0,zero),0,'EXTENSION_MATCH_CUSTODY_UNVERIFIED');
console.log(JSON.stringify({synthetic:true,cases:10,assertions:checks,authority:'HOLD'}));
