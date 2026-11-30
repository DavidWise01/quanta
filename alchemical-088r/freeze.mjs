// Generate or verify canonical receipt vectors; never overwrite. .dlw
import {createHash,webcrypto} from 'node:crypto';
import {readFileSync,writeFileSync} from 'node:fs';
import assert from 'node:assert/strict';
const sha=s=>createHash('sha256').update(s).digest('hex');
const digest='2613119fa9a798909408a30947fdfdd1014b46c8613fc1d5d97b90d871a04420';
let previous='0'.repeat(64);const vectors=[];
for(let sequence=1;sequence<=1024;sequence++){
 const preimage=JSON.stringify(['ALCHEMICAL-085:v1',sequence,previous,46440,digest,1114112,185760,'HOLD']);
 const hash=sha(preimage);
 const browser=Buffer.from(await webcrypto.subtle.digest('SHA-256',new TextEncoder().encode(preimage))).toString('hex');
 assert.equal(browser,hash);
 vectors.push({sequence,previous,hash});previous=hash;
}
const bytes=JSON.stringify(vectors,null,2)+'\n';
const path=new URL('./vectors.json',import.meta.url);
if(process.argv.includes('--freeze'))writeFileSync(path,bytes,{flag:'wx'});
else assert.equal(readFileSync(path,'utf8'),bytes);
console.log('1024 vectors; SHA256 '+sha(bytes)+'; head '+previous);
