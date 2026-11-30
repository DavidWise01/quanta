import {admit} from '../alchemical-090r/admit.mjs';
self.onmessage=async e=>{try{self.postMessage(await admit(new Uint8Array(e.data)));}catch{self.postMessage({status:'WORKER_FAILURE',authority:'HOLD'});}};
