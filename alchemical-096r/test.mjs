import assert from 'node:assert/strict';import {journal} from './journal.mjs';
const store=()=>{let x=null;return {getItem:()=>x,setItem:(_,v)=>{x=v;}}};
const ok=async()=>({retired:true,status:'ADMITTED_EVIDENCE'});let n=0;const eq=(a,b)=>{assert.equal(a,b);n++};
let s=store(),j=journal(s);eq((await j.run(ok)).status,'ADMITTED_EVIDENCE');eq(JSON.parse(s.getItem()).length,2);eq((await journal(s).run(ok)).status,'ADMITTED_EVIDENCE');eq(JSON.parse(s.getItem()).length,4);
s=store();j=journal(s);let done;const p=j.run(()=>new Promise(r=>done=r));eq((await j.run(ok)).status,'BUSY');eq((await journal(s).run(ok)).status,'UNRESOLVED');done({retired:false});eq((await p).status,'RETIREMENT_UNCONFIRMED');eq((await journal(s).run(ok)).status,'UNRESOLVED');eq((await j.run(ok)).status,'QUARANTINED');
s=store();j=journal(s,'x',2);eq((await j.run(ok)).status,'ADMITTED_EVIDENCE');eq((await j.run(ok)).status,'CAPACITY');s=store();s.setItem('x','bad');eq((await journal(s).run(ok)).status,'QUARANTINED');let called=false;eq((await journal({getItem:()=>null,setItem(){throw Error('storage')}}).run(()=>{called=true})).status,'QUARANTINED');eq(called,false);console.log(`${n}/${n} PASS`);
