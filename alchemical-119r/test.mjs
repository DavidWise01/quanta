import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {verify} from './verify.mjs';
const sha='678e922204653ab5847665f7c5712ff95f20ab38';
const hash=b=>createHash('sha256').update(b).digest('hex');
function fixture(){
 const meta={repository:'DavidWise01/quanta',head_sha:sha,path:'.github/workflows/alchemical-117r-register.yml',run_id:1,run_attempt:1,artifact_id:2,conclusion:'success',job_conclusion:'success',artifact_name:'alchemical-117r-'+sha+'-1',artifact_run_id:1,expired:false};
 const files=new Map();const put=(k,v)=>files.set(k,Buffer.isBuffer(v)?v:Buffer.from(v));
 const trace=Buffer.from(('0|0|0|stable|RECOVERY|0|0|0|0|0|0|0|HOLD\n').repeat(4608));
 for(const k of ['js','rust','baseline','packed'])put(k+'.trace',trace);
 const wasm=Buffer.from([0,97,115,109,1,0,0,0]);
 put('baseline.wasm',wasm);put('packed.wasm',wasm);
 put('runtime.txt',sha+'\nv22.16.0\n');put('native-tests.txt','test result: ok. 3 passed; 0 failed;');
 put('qualification.txt','REGISTER_QUALIFICATION=PASS\nAUTHORITY=HOLD\n');
 put('register.json',JSON.stringify({rows:4608,malformedCases:7,sha256:hash(trace),authority:'HOLD'}));
 put('benchmark.json',JSON.stringify({runtime:'v22.16.0',inputs:4096,transitionsPerSample:131072,authority:'HOLD',originalBinary:8,packedBinary:8,originalMemory:65536,packedMemory:65536,pairs:Array.from({length:10},()=>({original:{ms:2,checksum:'0'},optimized:{ms:1,checksum:'0'}}))}));
 const seal=()=>{files.delete('SHA256SUMS');put('SHA256SUMS',[...files].map(([k,b])=>hash(b)+'  ./'+k).join('\n')+'\n');};
 seal();return {meta,files,put,seal};
}
const cases=[
 ['consistent synthetic receipt',()=>{},'CONSISTENT_RECEIPT_UNAUTHENTICATED'],
 ['wrong commit',f=>f.meta.head_sha='0'.repeat(40),'IDENTITY_MISMATCH'],
 ['failed job',f=>f.meta.job_conclusion='failure','EXECUTION_UNVERIFIED'],
 ['wrong artifact run',f=>f.meta.artifact_run_id=3,'ARTIFACT_MISMATCH'],
 ['missing file',f=>f.files.delete('packed.trace'),'MANIFEST_INVALID'],
 ['tampered bytes',f=>f.put('packed.trace','altered'),'DIGEST_MISMATCH'],
 ['repinned divergent trace',f=>{f.put('packed.trace','altered');f.seal();},'TRACE_MISMATCH'],
 ['repinned invalid wasm',f=>{f.put('packed.wasm','bad');f.seal();},'BINARY_INVALID'],
 ['invalid timing',f=>{f.put('benchmark.json','{}');f.seal();},'BENCHMARK_INVALID'],
 ['duplicate manifest',f=>f.put('SHA256SUMS',f.files.get('SHA256SUMS').toString().repeat(2)),'MANIFEST_INVALID']
];
for(const [name,change,expected] of cases){const f=fixture();change(f);const r=verify(f.meta,f.files);assert.equal(r.status,expected,name);assert.equal(r.authority,'HOLD');assert.equal(r.historicalWrites,0);}
console.log('10 synthetic cases; 30 explicit assertions');
