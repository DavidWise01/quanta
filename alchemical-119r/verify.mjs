// ALCHEMICAL-119R — offline receipt consistency, not proof of independent custody. .dlw
import {createHash} from 'node:crypto';
const SHA='678e922204653ab5847665f7c5712ff95f20ab38';
const WORKFLOW='.github/workflows/alchemical-117r-register.yml';
const REQUIRED=['runtime.txt','native-tests.txt','js.trace','rust.trace','baseline.trace','packed.trace','baseline.wasm','packed.wasm','register.json','benchmark.json','qualification.txt'];
const hash=b=>createHash('sha256').update(b).digest('hex');
const pos=x=>Number.isSafeInteger(x)&&x>0;
const result=(status,detail)=>Object.freeze({status,detail,authority:'HOLD',historicalWrites:0});
export function verify(meta,files){
 try{
 if(!meta||meta.repository!=='DavidWise01/quanta'||meta.head_sha!==SHA||meta.path!==WORKFLOW||!pos(meta.run_id)||!pos(meta.run_attempt)||!pos(meta.artifact_id))return result('IDENTITY_MISMATCH','run identity');
 if(meta.conclusion!=='success'||meta.job_conclusion!=='success')return result('EXECUTION_UNVERIFIED','conclusion');
 if(meta.artifact_name!=='alchemical-117r-'+SHA+'-'+meta.run_attempt||meta.artifact_run_id!==meta.run_id||meta.expired!==false)return result('ARTIFACT_MISMATCH','custody metadata');
 if(!(files instanceof Map)||files.size!==REQUIRED.length+1||[...files.keys()].some(k=>!REQUIRED.includes(k)&&k!=='SHA256SUMS'))return result('MANIFEST_INVALID','file set');
 for(const k of [...REQUIRED,'SHA256SUMS'])if(!Buffer.isBuffer(files.get(k)))return result('MANIFEST_INVALID','missing bytes');
 const manifest=files.get('SHA256SUMS').toString('utf8');const seen=new Set();
 for(const line of manifest.trimEnd().split('\n')){
 const m=/^([0-9a-f]{64})  \.\/([a-zA-Z0-9.-]+)$/.exec(line);
 if(!m||!REQUIRED.includes(m[2])||seen.has(m[2]))return result('MANIFEST_INVALID','entry');
 seen.add(m[2]);if(hash(files.get(m[2]))!==m[1])return result('DIGEST_MISMATCH',m[2]);
 }
 if(seen.size!==REQUIRED.length)return result('MANIFEST_INVALID','coverage');
 const str=k=>files.get(k).toString('utf8');
 if(str('runtime.txt').split('\n')[0]!==SHA||str('qualification.txt')!=='REGISTER_QUALIFICATION=PASS\nAUTHORITY=HOLD\n')return result('EXECUTION_UNVERIFIED','runtime or marker');
 if(!/test result: ok\. 3 passed; 0 failed;/.test(str('native-tests.txt')))return result('EXECUTION_UNVERIFIED','native tests');
 const ref=files.get('js.trace'),rows=str('js.trace').split('\n');
 if(rows.length!==4609||rows.pop()!==''||rows.some(r=>r.split('|').length!==13||!r.endsWith('|HOLD')))return result('TRACE_INVALID','shape');
 for(const k of ['rust.trace','baseline.trace','packed.trace'])if(!ref.equals(files.get(k)))return result('TRACE_MISMATCH',k);
 for(const k of ['baseline.wasm','packed.wasm'])if(!WebAssembly.validate(files.get(k)))return result('BINARY_INVALID',k);
 const reg=JSON.parse(str('register.json')),b=JSON.parse(str('benchmark.json'));
 if(reg.rows!==4608||reg.malformedCases!==7||reg.sha256!==hash(ref)||reg.authority!=='HOLD')return result('REGISTER_INVALID','summary');
 if(b.runtime!=='v22.16.0'||b.inputs!==4096||b.transitionsPerSample!==131072||b.authority!=='HOLD'||!Array.isArray(b.pairs)||b.pairs.length!==10)return result('BENCHMARK_INVALID','shape');
 if(b.originalBinary!==files.get('baseline.wasm').length||b.packedBinary!==files.get('packed.wasm').length||![b.originalMemory,b.packedMemory].every(v=>pos(v)&&v%65536===0))return result('BENCHMARK_INVALID','footprints');
 for(const p of b.pairs)if(![p.original?.ms,p.optimized?.ms].every(v=>Number.isFinite(v)&&v>0)||typeof p.original.checksum!=='string'||!/^[-]?\d+$/.test(p.original.checksum)||p.original.checksum!==p.optimized.checksum)return result('BENCHMARK_INVALID','pair');
 return result('CONSISTENT_RECEIPT_UNAUTHENTICATED',hash(ref));
 }catch{return result('INVALID','parse or type');}
}
