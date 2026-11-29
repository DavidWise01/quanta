import {reconcile} from './reconcile.mjs';
import assert from 'node:assert/strict';
import {webcrypto,createHash} from 'node:crypto';
if(!globalThis.crypto)globalThis.crypto=webcrypto;
const zero='0'.repeat(64),digest='2613119fa9a798909408a30947fdfdd1014b46c8613fc1d5d97b90d871a04420';
const rows=[];let previous=zero;
for(let sequence=1;sequence<=1024;sequence++){
 const hash=createHash('sha256').update(JSON.stringify(['ALCHEMICAL-085:v1',sequence,previous,46440,digest,1114112,185760,'HOLD'])).digest('hex');
 rows.push(Object.freeze({sequence,previous,hash,calls:46440,digest,linearBytes:1114112,outputBytes:185760,authority:'HOLD'}));previous=hash;
}
Object.freeze(rows);
const w={sequence:512,hash:rows[511].hash};
const cases=[
 ['match',rows.slice(0,512),w,'MATCH'],
 ['rollback',rows.slice(0,511),w,'ROLLBACK'],
 ['extension',rows,w,'EXTENSION'],
 ['fork',rows,{...w,hash:'f'.repeat(64)},'FORK'],
 ['missing',rows,null,'UNWITNESSED'],
 ['duplicate',[rows[0],rows[0]],w,'INVALID'],
 ['reverse',[rows[1],rows[0]],w,'INVALID'],
 ['tamper',[{...rows[0],calls:0}],w,'INVALID'],
 ['overflow',[...rows,rows[0]],w,'INVALID'],
 ['invalid witness',rows,{sequence:-1,hash:zero},'INVALID_WITNESS'],
 ['capacity',rows,{sequence:1024,hash:previous},'MATCH'],
 ['genesis',[],{sequence:0,hash:zero},'MATCH']
];
for(const [name,ledger,witness,expected] of cases){
 const before=JSON.stringify([ledger,witness]);const result=await reconcile(ledger,witness);
 assert.equal(result.status,expected,name);assert.equal(result.authority,'HOLD');assert.equal(result.historicalWrites,0);assert.equal(JSON.stringify([ledger,witness]),before);
 console.log('PASS',name);
}
