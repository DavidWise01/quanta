const fs=require('node:fs'),a=require('node:assert/strict'),c=require('node:crypto');
const H=b=>c.createHash('sha256').update(b).digest('hex');
const parentRun='47844372377',parentArtifact='16070471731',parentCommit='1e3a8462d3c3e880af5f55f54b0c553eb837fd9c',archiveDigest='d80360585fd1a0850398c5010742235ef7508cf1eba02f962d0d1761e18ff4ce';
const parent=JSON.parse(fs.readFileSync('predecessor/retained-highwater.json','utf8')),expected=JSON.parse(fs.readFileSync('expected-parent.json','utf8')),next=JSON.parse(fs.readFileSync('retained/retained-highwater.json','utf8'));
a.deepEqual(parent,expected);a.equal(parent.count,9);a.equal(next.count,9);a.equal(parent.domain,'DB48-PROOF');a.equal(next.domain,'DB49-PROOF');
function make(p,n,run,artifact,commit,digest){const payload=['DB49-SUCCESSION',run,artifact,commit,digest,p.domain,p.count,p.terminal,n.domain,n.count,n.terminal].join('|');return {payload,hash:H(payload)}}
const receipt=make(parent,next,parentRun,parentArtifact,parentCommit,archiveDigest);
function gate(r){a.deepEqual(r,receipt);a.equal(H(r.payload),r.hash)}
gate(receipt);let rejected=0;for(let i=1;i<11;i++){const f=receipt.payload.split('|');f[i]='substituted';const payload=f.join('|');a.throws(()=>gate({payload,hash:H(payload)}));rejected++}
for(let i=0;i<9;i++){const p={...parent,count:i,terminal:i?parent.pins[i-1]:'0'.repeat(64)};a.throws(()=>gate(make(p,next,parentRun,parentArtifact,parentCommit,archiveDigest)));rejected++}
a.equal(rejected,19);fs.writeFileSync('succession.json',JSON.stringify({receipt,rejected}),{flag:'wx'});console.log(JSON.stringify({receipt,rejected}));
