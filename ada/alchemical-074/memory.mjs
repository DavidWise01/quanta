import fs from 'node:fs';
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
const bytes=fs.readFileSync(process.argv[2]);
const mod=await WebAssembly.compile(bytes);
assert.equal(WebAssembly.Module.imports(mod).length,0);
const {exports:e}=await WebAssembly.instantiate(mod);
assert.equal(e.alc_abi(),1);assert.equal(e.alc_authority(),0);
const initial=e.memory.buffer.byteLength;
const out=new Int32Array(46440);
function run(){
 let at=0;
 for(let t=0;t<1080;t++){
  for(let j=0;j<3;j++)for(let f=0;f<5;f++)out[at++]=e.alc_sample(t,j,f);
  for(let i=0;i<12;i+=3){
   const w=((t*17+i*53)%256)*65536+((t*17+(i+1)*53)%256)*256+(t*17+(i+2)*53)%256;
   for(let k=0;k<7;k++)out[at++]=e.alc_chip(w,t%256,k);
  }
 }
 assert.equal(at,out.length);
 assert.equal(e.memory.buffer.byteLength,initial);
 const b=Buffer.alloc(out.length*4);
 out.forEach((v,i)=>b.writeInt32LE(v,i*4));
 assert.equal(createHash('sha256').update(b).digest('hex'),'2613119fa9a798909408a30947fdfdd1014b46c8613fc1d5d97b90d871a04420');
}
const samples=[];
for(let i=0;i<256;i++){
 run();
 if(i%32===0||i===255)samples.push({iteration:i+1,linear_bytes:e.memory.buffer.byteLength,rss:process.memoryUsage().rss,heap_used:process.memoryUsage().heapUsed});
}
console.log(JSON.stringify({iterations:256,calls:256*out.length,initial_bytes:initial,final_bytes:e.memory.buffer.byteLength,output_bytes:out.byteLength,samples,authority:'HOLD'}));
