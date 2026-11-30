import {parentPort} from 'node:worker_threads';
import {webcrypto} from 'node:crypto';
import {admit} from '../alchemical-090r/admit.mjs';
if(!globalThis.crypto)globalThis.crypto=webcrypto;
parentPort.once('message',async b=>{try{parentPort.postMessage(await admit(new Uint8Array(b)));}catch{parentPort.postMessage({status:'REJECTED'});}finally{parentPort.close();}});
