const fs=require('node:fs'),a=require('node:assert/strict'),c=require('node:crypto');
const H=s=>c.createHash('sha256').update(s).digest('hex');
const trusted=JSON.parse(fs.readFileSync(process.argv[2],'utf8'));
const raws=Array.from({length:9},(_,i)=>fs.readFileSync('proof-node/batch-'+(i+1)+'.txt','utf8'));
function gate(records,pin){a.deepEqual(pin,trusted);a.equal(records.length,pin.count);let prev='0'.repeat(64);for(let i=0;i<records.length;i++){const f=records[i].split('|');a.equal(f.length,9);a.equal(f[0],pin.domain);a.equal(f[1],String(i+1));a.equal(f[7],prev);prev=H(f.slice(0,8).join('|'));a.equal(f[8],prev);a.equal(prev,pin.pins[i]);}a.equal(prev,pin.terminal)}
gate(raws,trusted);let rollback=0,replacement=0,substituted=0;
for(let i=0;i<9;i++){a.throws(()=>gate(raws.slice(0,i),trusted));rollback++;let p='0'.repeat(64);const changed=raws.map((raw,j)=>{const f=raw.split('|');if(j===i)f[2]='f'.repeat(64);f[7]=p;p=H(f.slice(0,8).join('|'));f[8]=p;return f.join('|')});a.throws(()=>gate(changed,trusted));replacement++;const forged={...trusted,pins:changed.map(x=>x.split('|')[8]),terminal:p};a.throws(()=>gate(changed,forged));substituted++}
console.log(JSON.stringify({rollback,replacement,substituted,terminal:trusted.terminal}));
