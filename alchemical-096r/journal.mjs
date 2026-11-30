// ALCHEMICAL-096R: write-ahead reservation journal. .dlw
export function journal(storage, key='neon-reservations-v1', limit=1024){
 let blocked=false;
 function load(){const raw=storage.getItem(key);const rows=raw===null?[]:JSON.parse(raw);if(!Array.isArray(rows)||rows.length>limit)throw Error('bounds');let pending=null;for(let i=0;i<rows.length;i++){const r=rows[i];if(r.seq!==i+1||typeof r.id!=='string'||!r.id)throw Error('sequence');if(r.kind==='RESERVE'&&pending===null&&r.id===String(i+1))pending=r.id;else if(r.kind==='RETIRE'&&pending===r.id)pending=null;else throw Error('ancestry');}return {raw,rows,pending};}
 function append(s,row){if(s.rows.length>=limit)throw Error('capacity');if(storage.getItem(key)!==s.raw)throw Error('conflict');const next=JSON.stringify([...s.rows,row]);storage.setItem(key,next);if(storage.getItem(key)!==next)throw Error('readback');}
 const result=status=>Object.freeze({status,authority:'HOLD'});
 let busy=false;
 return Object.freeze({async run(start){if(blocked)return result('QUARANTINED');if(busy)return result('BUSY');busy=true;try{const s=load();if(s.pending!==null)return result('UNRESOLVED');if(s.rows.length+2>limit)return result('CAPACITY');const id=String(s.rows.length+1);append(s,{seq:s.rows.length+1,id,kind:'RESERVE'});const r=await start(id);if(r?.retired!==true){blocked=true;return result('RETIREMENT_UNCONFIRMED');}const end=load();if(end.pending!==id||end.rows.length!==s.rows.length+1)throw Error('conflict');append(end,{seq:end.rows.length+1,id,kind:'RETIRE'});return result(r.status==='ADMITTED_EVIDENCE'?'ADMITTED_EVIDENCE':'REJECTED');}catch{blocked=true;return result('QUARANTINED');}finally{busy=false;}}});
}
