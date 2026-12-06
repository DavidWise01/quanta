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
 const fixture=JSON.parse(fs.readFileSync(path.join(__dirname,'parity.json'),'utf8'));
 await a.evaluate(async fixture=>{await verify(fixture)},fixture);
 console.log('PASS: nine canonical parity receipts');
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
