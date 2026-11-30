import {start} from '../alchemical-101r/adapter.mjs';
import {readFileSync} from 'node:fs';
import assert from 'node:assert/strict';
const bytes=readFileSync(new URL('../alchemical-088r/vectors.json',import.meta.url));
const times=[];
for(let i=0;i<20;i++){const b=Uint8Array.from(bytes).buffer;const t=performance.now();const r=await start(b);times.push(performance.now()-t);assert.equal(r.status,'ADMITTED_EVIDENCE');assert.equal(r.retired,true);assert.equal(b.byteLength,0);}
const sorted=[...times].sort((a,b)=>a-b);console.log(JSON.stringify({node:process.version,observations:times.length,assertions:60,median:(sorted[9]+sorted[10])/2,p95:sorted[18],max:sorted[19],times},null,2));
