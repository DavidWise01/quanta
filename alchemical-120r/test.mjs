import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {reference,semantic} from './semantic.mjs';
const hash=b=>createHash('sha256').update(b).digest('hex');
const sha='678e922204653ab5847665f7c5712ff95f20ab38';
function fixture(trace=reference()){
 const meta={repository:'DavidWise01/quanta',head_sha:sha,path:'.github/workflows/alchemical-117r-register.yml',run_id:1,run_attempt:1,artifact_id:2,conclusion:'success',job_conclusion:'success',artifact_name:'alchemical-117r-'+sha+'-1',artifact_run_id:1,expired:false};
 const files=new Map(),put=(k,v)=>files.set(k,Buffer.from(v));
 for(const k of ['js','rust','baseline','packed'])put(k+'.trace',trace);
 for(const k of ['baseline','packed'])put(k+'.wasm',[0,97,115,109,1,0,0,0]);
 put('runtime.txt',sha+'\nv22.16.0\n');
 put('native-tests.txt','test result: ok. 3 passed; 0 failed;');
 put('qualification.txt','REGISTER_QUALIFICATION=PASS\nAUTHORITY=HOLD\n');
 put('register.json',JSON.stringify({rows:4608,malformedCases:7,sha256:hash(trace),authority:'HOLD'}));
 const benchmark={runtime:'v22.16.0',inputs:4096,transitionsPerSample:131072,authority:'HOLD',originalBinary:8,packedBinary:8,originalMemory:65536,packedMemory:65536,pairs:Array.from({length:10},()=>({original:{ms:2,checksum:'0'},optimized:{ms:1,checksum:'0'}}))};
 const seal=()=>{put('benchmark.json',JSON.stringify(benchmark));files.delete('SHA256SUMS');put('SHA256SUMS',[...files].map(([k,v])=>hash(v)+'  ./'+k).join('\n')+'\n');};
 seal();
 const pin={head_sha:sha,run_id:1,run_attempt:1,artifact_id:2,trace_sha256:hash(trace),manifest_sha256:hash(files.get('SHA256SUMS'))};
 return {meta,files,pin,benchmark,seal};
}
let count=0;
function check(f,pin,expected){const r=semantic(f.meta,f.files,pin);assert.equal(r.status,expected);assert.equal(r.authority,'HOLD');assert.equal(r.historicalWrites,0);count+=3;}
const f=fixture();check(f,undefined,'SEMANTIC_MATCH_UNPINNED');check(f,f.pin,'PIN_MATCH_CUSTODY_UNVERIFIED');
check(f,{...f.pin,run_id:99},'PIN_IDENTITY_MISMATCH');
const bad=fixture(Buffer.from(('0|0|0|stable|RECOVERY|0|0|0|0|0|0|0|HOLD\n').repeat(4608)));
check(bad,bad.pin,'SEMANTIC_MISMATCH');
f.benchmark.pairs[0].optimized.ms=.01;f.seal();check(f,f.pin,'PIN_DIGEST_MISMATCH');
check(f,{...f.pin,manifest_sha256:hash(f.files.get('SHA256SUMS'))},'PIN_MATCH_CUSTODY_UNVERIFIED');
console.log(JSON.stringify({synthetic:true,cases:6,assertions:count,authority:'HOLD'}));
