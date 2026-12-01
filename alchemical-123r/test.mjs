import assert from 'node:assert/strict';
import {mkdtempSync,rmSync,writeFileSync,readFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {generateKeyPairSync,createHash,sign} from 'node:crypto';
import {issue,inspect} from '../alchemical-122r/journal.mjs';
import {message,reconcile} from './anchor.mjs';
const dir=mkdtempSync(join(tmpdir(),'neon123-')),p=join(dir,'journal'),q=join(dir,'branch');
const {publicKey,privateKey}=generateKeyPairSync('ed25519');
const pem=publicKey.export({type:'spki',format:'pem'});
const key_id=createHash('sha256').update(publicKey.export({type:'spki',format:'der'})).digest('hex');
const journal_id='ab'.repeat(32);
const trust=Object.fromEntries(['SOURCE','EXECUTION','ARTIFACT'].map(r=>[r,generateKeyPairSync('ed25519').publicKey.export({type:'spki',format:'pem'})]));
const c={repository:'DavidWise01/quanta',head_sha:'678e922204653ab5847665f7c5712ff95f20ab38',workflow:'.github/workflows/alchemical-117r-register.yml',run_id:1,run_attempt:1,artifact_id:2,trace_sha256:'cd'.repeat(32),manifest_sha256:'ef'.repeat(32)};
function anchor(s){const a={journal_id,records:s.records,head:s.head,key_id};return {...a,signature:sign(null,message(a),privateKey).toString('hex')};}
let checks=0;
function check(path,a,min,status){const r=reconcile(path,a,pem,journal_id,min);assert.equal(r.status,status);assert.equal(r.authority,'HOLD');assert.equal(r.historicalWrites,0);checks+=3;}
try{
 const initial=inspect(p),a0=anchor(initial);
 issue(p,c,trust,initial.head);
 const first=inspect(p),a1=anchor(first),prefix=readFileSync(p);
 check(p,a1,1,'CHECKPOINT_MATCH_CUSTODY_UNVERIFIED');
 check(p,a0,0,'UNANCHORED_PROGRESS');
 check(p,a0,1,'ANCHOR_STALE');
 check(q,a1,1,'ROLLBACK_DETECTED');
 issue(q,c,trust,initial.head);
 check(q,a1,1,'DIVERGENT_HEAD');
 check(p,{...a1,signature:'00'.repeat(64)},1,'ANCHOR_INVALID');
 check(p,{...a1,journal_id:'00'.repeat(32)},1,'ANCHOR_INVALID');
 writeFileSync(q,Buffer.concat([prefix,Buffer.from('{')]));
 check(q,a1,1,'JOURNAL_OR_ANCHOR_INVALID');
 assert.deepEqual(readFileSync(p),prefix);checks++;
 console.log(JSON.stringify({synthetic:true,cases:8,assertions:checks,authority:'HOLD'}));
}finally{rmSync(dir,{recursive:true,force:true});}
