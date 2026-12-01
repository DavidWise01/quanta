import assert from 'node:assert/strict';
import {mkdtempSync,rmSync,readFileSync,appendFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {generateKeyPairSync,createHash,sign} from 'node:crypto';
import {issue,consume,inspect} from './journal.mjs';
import {message} from '../alchemical-121r/witness.mjs';
const dir=mkdtempSync(join(tmpdir(),'neon122-')),path=join(dir,'journal');
const roles=['SOURCE','EXECUTION','ARTIFACT'];
const trust={},keys={};
for(const role of roles){keys[role]=generateKeyPairSync('ed25519');trust[role]=keys[role].publicKey.export({type:'spki',format:'pem'});}
const c={repository:'DavidWise01/quanta',head_sha:'678e922204653ab5847665f7c5712ff95f20ab38',workflow:'.github/workflows/alchemical-117r-register.yml',run_id:1,run_attempt:1,artifact_id:2,trace_sha256:'cd'.repeat(32),manifest_sha256:'ef'.repeat(32)};
try{
 const genesis=inspect(path).head,i=issue(path,c,trust,genesis),commit={...c,challenge:i.challenge};
 const receipts=roles.map(role=>({role,key_id:createHash('sha256').update(keys[role].publicKey.export({type:'spki',format:'der'})).digest('hex'),signature:sign(null,message(commit,role),keys[role].privateKey).toString('hex')}));
 assert.throws(()=>issue(path,c,trust,genesis),/STALE_HEAD/);
 assert.throws(()=>consume(path,{...commit,run_id:2},receipts,trust,i.digest),/ISSUANCE_MISMATCH/);
 const other={...trust,SOURCE:generateKeyPairSync('ed25519').publicKey.export({type:'spki',format:'pem'})};
 assert.throws(()=>consume(path,commit,receipts,other,i.digest),/ISSUANCE_MISMATCH/);
 const prefix=readFileSync(path);
 const r=consume(path,commit,receipts,trust,i.digest);
 assert.equal(r.authority,'HOLD');
 assert.equal(inspect(path).consumed,1);
 assert.ok(readFileSync(path).subarray(0,prefix.length).equals(prefix));
 assert.throws(()=>consume(path,commit,receipts,trust,r.digest),/REPLAY/);
 assert.throws(()=>consume(path,{...commit,challenge:'00'.repeat(32)},receipts,trust,r.digest),/UNKNOWN_CHALLENGE/);
 appendFileSync(path,'{');
 assert.throws(()=>inspect(path),/TORN_JOURNAL/);
 console.log('9 explicit assertions; synthetic witnesses; authority HOLD');
}finally{rmSync(dir,{recursive:true,force:true});}
