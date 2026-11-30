// .dlw — pressure sweep; preserve original 105R harness.
import {readFileSync,writeFileSync,mkdtempSync,rmSync} from 'node:fs';
import {spawnSync} from 'node:child_process';
import assert from 'node:assert/strict';
const base=new URL('../alchemical-105r/saturation.mjs',import.meta.url);
const source=readFileSync(base,'utf8');
const results=[];
for(const ms of [34,40,50,75,100]){
 const modified=source.replace('frame(40);','frame('+ms+');').replace('forcedIntervalMs:40','forcedIntervalMs:'+ms);
 assert.notEqual(modified,source);
 // Keep relative imports intact; exclusive temporary file.
 const file=new URL('./case-'+ms+'-'+process.pid+'.mjs',base);
 writeFileSync(file,modified,{flag:'wx'});
 try{
 const r=spawnSync(process.execPath,[file.pathname],{encoding:'utf8',timeout:15000});
 results.push({ms,status:r.status,signal:r.signal,error:r.error?.message,stdout:r.stdout,stderr:r.stderr});
 }finally{rmSync(file);}
}
console.log(JSON.stringify(results,null,2));
if(results.some(r=>r.status!==0))process.exitCode=1;
