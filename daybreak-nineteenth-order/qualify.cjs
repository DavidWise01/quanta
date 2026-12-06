const {chromium}=require('playwright');
const assert=require('node:assert/strict');
const http=require('node:http'),fs=require('node:fs'),path=require('node:path');
(async()=>{
 const server=http.createServer((req,res)=>{res.setHeader('Content-Type','text/html');res.end(fs.readFileSync(path.join(__dirname,'index.html')));});
 await new Promise(r=>server.listen(0,'127.0.0.1',r));
 let browser;
 try{
 browser=await chromium.launch({headless:true});
 const ctx=await browser.newContext(),a=await ctx.newPage(),b=await ctx.newPage(),url='http://127.0.0.1:'+server.address().port;
 await Promise.all([a.goto(url),b.goto(url)]);
 const mutations=await a.evaluate(async()=>{let s={records:[],count:0,head:'0'.repeat(64)};for(const [i,id] of [0n,1n,(1n<<53n)-1n,1n<<53n,(1n<<53n)+1n,(1n<<64n)-1n,1n<<64n,(1n<<64n)+1n,N-1n].entries()){let r={ordinal:i+1,...observe(id,i%3),prev:s.head};r.hash=await digest(r);s.records.push(r);s.count++;s.head=r.hash}await verify(s);let n=0;const reject=async m=>{try{await verify(m)}catch(e){n++;return}throw Error('mutation accepted')};for(let i=0;i<s.count;i++){for(let f=0;f<7;f++){let m=structuredClone(s),r=m.records[i];switch(f){case 0:r.ordinal++;break;case 1:r.id='0'+r.id;break;case 2:r.phase=(r.phase+1)%3;break;case 3:r.path[0]=(r.path[0]+1)%27;break;case 4:r.state=9;break;case 5:r.prev='f'.repeat(64);break;case 6:r.hash='f'.repeat(64);break}await reject(m)}}let m=structuredClone(s);m.count++;await reject(m);m=structuredClone(s);m.head='f'.repeat(64);await reject(m);return n});assert.equal(mutations,65);console.log('PASS: 65 canonical field mutations');
 const bits=await a.evaluate(async()=>{let prev='0'.repeat(64),count=0;const hash=async b=>new Uint8Array(await crypto.subtle.digest('SHA-256',b));const eq=(a,b)=>a.every((v,i)=>v===b[i]);for(const [i,id] of [0n,1n,(1n<<53n)-1n,1n<<53n,(1n<<53n)+1n,(1n<<64n)-1n,1n<<64n,(1n<<64n)+1n,N-1n].entries()){let r={ordinal:i+1,...observe(id,i%3),prev};let bytes=new TextEncoder().encode(['DB27',r.ordinal,r.id,r.phase,r.path.map(x=>String(x).padStart(2,'0')).join(','),r.state,r.prev].join('|'));let original=await hash(bytes);prev=await digest(r);if(prev!==Array.from(original,x=>x.toString(16).padStart(2,'0')).join(''))throw Error('canonical mismatch');for(let j=0;j<bytes.length;j++)for(let b=0;b<8;b++){let m=bytes.slice();m[j]^=1<<b;if(eq(await hash(m),original))throw Error('payload mutation accepted');count++}for(let j=0;j<32;j++)for(let b=0;b<8;b++){let m=original.slice();m[j]^=1<<b;if(eq(m,await hash(bytes)))throw Error('digest mutation accepted');count++}}return count});assert.equal(bits,13008);console.log('PASS: 13008 bit mutations');
 const prefixes=await a.evaluate(async()=>{let prev='0'.repeat(64),count=0;const hash=async b=>new Uint8Array(await crypto.subtle.digest('SHA-256',b));const eq=(a,b)=>a.length===b.length&&a.every((v,i)=>v===b[i]);for(const [i,id] of [0n,1n,(1n<<53n)-1n,1n<<53n,(1n<<53n)+1n,(1n<<64n)-1n,1n<<64n,(1n<<64n)+1n,N-1n].entries()){let r={ordinal:i+1,...observe(id,i%3),prev};let bytes=new TextEncoder().encode(['DB27',r.ordinal,r.id,r.phase,r.path.map(x=>String(x).padStart(2,'0')).join(','),r.state,r.prev].join('|'));let original=await hash(bytes);prev=await digest(r);if(prev!==Array.from(original,x=>x.toString(16).padStart(2,'0')).join(''))throw Error('canonical mismatch');for(let n=0;n<bytes.length;n++){if(eq(await hash(bytes.slice(0,n)),original))throw Error('payload prefix accepted');count++}for(let n=0;n<32;n++){if(eq(original.slice(0,n),original))throw Error('digest prefix accepted');count++}}return count});assert.equal(prefixes,1626);console.log('PASS: 1626 canonical prefixes');
 const pairs=await a.evaluate(async()=>{let prev='0'.repeat(64),count=0;const hash=async b=>new Uint8Array(await crypto.subtle.digest('SHA-256',b));const eq=(a,b)=>a.length===b.length&&a.every((v,i)=>v===b[i]);for(const [i,id] of [0n,1n,(1n<<53n)-1n,1n<<53n,(1n<<53n)+1n,(1n<<64n)-1n,1n<<64n,(1n<<64n)+1n,N-1n].entries()){let r={ordinal:i+1,...observe(id,i%3),prev};let bytes=new TextEncoder().encode(['DB27',r.ordinal,r.id,r.phase,r.path.map(x=>String(x).padStart(2,'0')).join(','),r.state,r.prev].join('|'));let original=await hash(bytes);prev=await digest(r);for(let l=0;l<=bytes.length;l++)for(let d=0;d<=32;d++){let p=bytes.slice(0,l),h=original.slice(0,d);let ok=p.length===bytes.length&&h.length===32&&eq(h,original)&&eq(await hash(p),original);if(ok!==(l===bytes.length&&d===32))throw Error('paired prefix gate');if(!ok)count++}}return count});assert.equal(pairs,44442);console.log('PASS: 44442 paired prefix rejections');
 for(const p of [a,b])await p.waitForFunction(()=>!document.querySelector('#record').disabled);
 await Promise.all([a.click('#record'),b.click('#record')]);
 for(const p of [a,b])await p.waitForFunction(()=>/TRANSACTION COMMITTED|HOLD:/.test(document.querySelector('#out').textContent));
 let texts=await Promise.all([a,b].map(p=>p.locator('#out').innerText()));
 assert.equal(texts.filter(x=>x.includes('TRANSACTION COMMITTED')).length,1);
 assert.equal(texts.filter(x=>x.includes('stale snapshot')).length,1);
 await a.reload();await a.waitForFunction(()=>!document.querySelector('#record').disabled);
 assert.match(await a.locator('#out').innerText(),/1\/1024/);
 const unchanged=await a.evaluate(async()=>{let before=await read();await new Promise((resolve,reject)=>{let tx=db.transaction('ledger','readwrite');let r=tx.objectStore('ledger').put('interrupted','snapshot');r.onsuccess=()=>tx.abort();tx.onabort=resolve;tx.oncomplete=()=>reject(Error('unexpected commit'));});return before===await read();});
 assert.equal(unchanged,true);
 await a.evaluate(async()=>{let old=await read(),s=JSON.parse(old);s.records[0].state=9;await commit(old,JSON.stringify(s));});
 await a.reload();await a.waitForFunction(()=>document.querySelector('#out').textContent.includes('HOLD:'));
 assert.equal(await a.locator('#record').isDisabled(),true);
 console.log('PASS: competing writers, reload, explicit abort, corrupted recovery');
 }finally{if(browser)await browser.close();server.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
