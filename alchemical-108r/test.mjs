import assert from 'node:assert/strict';
import {classify} from './lattice.mjs';
const cases=[[0,33332,33332,'WITHIN'],[0,33333,33333,'WITHIN'],[0,33334,33334,'PRESSURE'],[0,20000,20000,'RECOVERY'],[0,20001,20001,'WITHIN'],[0,1,50001,'RECOVERY'],[0,1,50002,'STALE'],[1,1,1,'CLOCK'],[2,1,2,'CLOCK'],[0,2,1,'CLOCK'],[-1,2,2,'INVALID'],[0,1.5,2,'INVALID'],[0,1,9007199254740992,'INVALID'],[9007199254740990,9007199254740991,9007199254740991,'RECOVERY']];
for(const [p,c,n,e] of cases)assert.equal(classify(p,c,n),e);
console.log(JSON.stringify({runtime:process.version,passed:cases.length,cases},null,2));
