export const BINARY_SHA256='a0f3e90493b0ec25fcbbb19ac46be008be0f041c6e9b33d4d947710b0404654f';
const OUTPUT_SHA256='2613119fa9a798909408a30947fdfdd1014b46c8613fc1d5d97b90d871a04420';
const hash=async b=>Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',b)),x=>x.toString(16).padStart(2,'0')).join('');
export async function loadRuntime(bytes){
 if(!(bytes instanceof Uint8Array)||bytes.byteLength!==21638)throw Error('binary size');
 const owned=bytes.slice();
 if(await hash(owned)!==BINARY_SHA256)throw Error('binary fingerprint');
 const mod=await WebAssembly.compile(owned);
 if(WebAssembly.Module.imports(mod).length)throw Error('imports prohibited');
 const {exports:e}=await WebAssembly.instantiate(mod);
 if(e.alc_abi()!==1||e.alc_authority()!==0||e.memory.buffer.byteLength!==1114112)throw Error('ABI boundary');
 const buffer=new ArrayBuffer(185760),view=new DataView(buffer);
 let busy=false;
 return Object.freeze({authority:'HOLD',async observe(){
 if(busy)throw Error('observation busy');
 busy=true;
 try{
 let at=0;
 const write=v=>{view.setInt32(at,v,true);at+=4};
 for(let t=0;t<1080;t++){
 for(let j=0;j<3;j++)for(let f=0;f<5;f++)write(e.alc_sample(t,j,f));
 for(let i=0;i<12;i+=3){
 const w=((t*17+i*53)%256)*65536+((t*17+(i+1)*53)%256)*256+(t*17+(i+2)*53)%256;
 for(let k=0;k<7;k++)write(e.alc_chip(w,t%256,k));
 }}
 if(at!==buffer.byteLength||e.memory.buffer.byteLength!==1114112||e.alc_authority()!==0)throw Error('resource boundary');
 const digest=await hash(buffer);
 if(digest!==OUTPUT_SHA256)throw Error('output fingerprint');
 return Object.freeze({calls:46440,digest,linearBytes:1114112,outputBytes:185760,authority:'HOLD'});
 }finally{busy=false;}
 }});
}

let instance=null,busy=false;
self.onmessage=async({data:m})=>{
 if(!m||!Number.isSafeInteger(m.id)||m.id<1)return;
 if(busy){self.postMessage({id:m.id,ok:false,error:'worker busy'});return;}
 busy=true;
 try{
  if(m.op==='admit'){instance=null;instance=await loadRuntime(m.bytes);self.postMessage({id:m.id,ok:true,value:{authority:'HOLD'}});}
  else if(m.op==='observe'&&instance){self.postMessage({id:m.id,ok:true,value:await instance.observe()});}
  else throw Error('worker operation rejected');
 }catch(e){instance=null;self.postMessage({id:m.id,ok:false,error:String(e.message)});}
 finally{busy=false;}
};
