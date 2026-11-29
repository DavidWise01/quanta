// ALCHEMICAL-085: bounded local observation journal. No authority promotion.
const KEY='alchemical-085-ledger-v1',LIMIT=1024,ZERO='0'.repeat(64);
const DIGEST='2613119fa9a798909408a30947fdfdd1014b46c8613fc1d5d97b90d871a04420';
const sha=async s=>Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',new TextEncoder().encode(s))),x=>x.toString(16).padStart(2,'0')).join('');
const valid=r=>r?.calls===46440&&r.digest===DIGEST&&r.linearBytes===1114112&&r.outputBytes===185760&&r.authority==='HOLD';
const pre=(seq,prev)=>JSON.stringify(['ALCHEMICAL-085:v1',seq,prev,46440,DIGEST,1114112,185760,'HOLD']);
export async function openLedger(storage=localStorage){
 let rows=[],busy=false,raw=storage.getItem(KEY);
 if(raw!==null){
  const parsed=JSON.parse(raw);
  if(!Array.isArray(parsed)||parsed.length>LIMIT)throw Error('ledger bounds');
  let prev=ZERO;
  for(let i=0;i<parsed.length;i++){
   const r=parsed[i],seq=i+1;
   if(!r||r.sequence!==seq||r.previous!==prev||!valid(r)||r.hash!==await sha(pre(seq,prev)))throw Error('ledger integrity');
   rows.push(Object.freeze({sequence:seq,previous:prev,calls:46440,digest:DIGEST,linearBytes:1114112,outputBytes:185760,authority:'HOLD',hash:r.hash}));prev=r.hash;
  }
 }
 return Object.freeze({capacity:LIMIT,get count(){return rows.length},get full(){return rows.length===LIMIT},export(){return JSON.stringify(rows,null,2)},async append(observation){
  if(busy)throw Error('ledger busy');busy=true;
  try{
   if(!valid(observation))throw Error('observation boundary');
   if(rows.length===LIMIT)throw Error('ledger capacity');
   if(storage.getItem(KEY)!==raw)throw Error('ledger concurrent change');
   const sequence=rows.length+1,previous=rows.at(-1)?.hash??ZERO;
   const row=Object.freeze({sequence,previous,calls:46440,digest:DIGEST,linearBytes:1114112,outputBytes:185760,authority:'HOLD',hash:await sha(pre(sequence,previous))});
   const next=JSON.stringify([...rows,row]);
   if(storage.getItem(KEY)!==raw)throw Error('ledger concurrent change');
   storage.setItem(KEY,next);
   if(storage.getItem(KEY)!==next)throw Error('ledger readback');
   rows.push(row);raw=next;return row;
  }finally{busy=false;}
 }});
}
