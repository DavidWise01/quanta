import assert from 'node:assert/strict';
import {generateKeyPairSync,createHash,sign} from 'node:crypto';
import {message,witness} from './witness.mjs';
const roles=['SOURCE','EXECUTION','ARTIFACT'];
const c={repository:'DavidWise01/quanta',head_sha:'678e922204653ab5847665f7c5712ff95f20ab38',workflow:'.github/workflows/alchemical-117r-register.yml',run_id:1,run_attempt:1,artifact_id:2,challenge:'ab'.repeat(32),trace_sha256:'cd'.repeat(32),manifest_sha256:'ef'.repeat(32)};
function fixture(reuse=false){
 const trust={},receipts=[];
 const shared=generateKeyPairSync('ed25519');
 for(const role of roles){
 const {publicKey,privateKey}=reuse?shared:generateKeyPairSync('ed25519');
 trust[role]=publicKey.export({type:'spki',format:'pem'});
 const key_id=createHash('sha256').update(publicKey.export({type:'spki',format:'der'})).digest('hex');
 receipts.push({role,key_id,signature:sign(null,message(c,role),privateKey).toString('hex')});
 }
 return {trust,receipts};
}
let assertions=0;
function check(commit,f,challenge,expected){
 const r=witness(commit,f.receipts,f.trust,challenge);
 assert.equal(r.status,expected);assert.equal(r.authority,'HOLD');assert.equal(r.historicalWrites,0);assertions+=3;
}
let f=fixture();check(c,f,c.challenge,'THREE_SIGNATURES_VALID_CUSTODY_UNVERIFIED');
check(c,fixture(true),c.challenge,'KEY_REUSE');
check(c,f,'00'.repeat(32),'CHALLENGE_INVALID');
check({...c,run_id:99},f,c.challenge,'SIGNATURE_INVALID');
check({...c,manifest_sha256:'00'.repeat(32)},f,c.challenge,'SIGNATURE_INVALID');
f=fixture();f.receipts.pop();check(c,f,c.challenge,'WITNESS_SET_INVALID');
f=fixture();f.receipts[0].signature='00'.repeat(64);check(c,f,c.challenge,'SIGNATURE_INVALID');
f=fixture();f.receipts[0].role='ARTIFACT';check(c,f,c.challenge,'WITNESS_SET_INVALID');
f=fixture();f.receipts[0].key_id='00'.repeat(32);check(c,f,c.challenge,'RECEIPT_INVALID');
console.log(JSON.stringify({synthetic:true,cases:9,assertions,authority:'HOLD'}));
