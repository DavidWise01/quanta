// ALCHEMICAL-093R: bounded frame-aware admission. .dlw
export function scheduler(send,{window=60,minSamples=12,budget=33.3333333333}={}){
 if(!Number.isInteger(window)||!Number.isInteger(minSamples)||minSamples<1||window<minSamples||window>1024||!Number.isFinite(budget)||budget<=0)throw Error('configuration');
 let samples=[],last=null,busy=false,latencies=[];
 const percentile=(a,p)=>a.length?[...a].sort((x,y)=>x-y)[Math.ceil(a.length*p)-1]:null;
 const report=()=>Object.freeze({samples:samples.length,p50:percentile(samples,.5),p95:percentile(samples,.95),max:samples.length?Math.max(...samples):null,latencyP95:percentile(latencies,.95),busy});
 const result=status=>Object.freeze({status,authority:'HOLD',historicalWrites:0});
 return Object.freeze({observe(t){if(!Number.isFinite(t)||(last!==null&&t<=last))return false;if(last!==null){samples.push(t-last);if(samples.length>window)samples.shift();}last=t;return true;},report,async admit(buffer){if(busy)return result('BUSY');if(samples.length<minSamples)return result('WARMUP');if(Math.max(...samples)>budget)return result('FRAME_PRESSURE');busy=true;const start=performance.now();try{return await send(buffer);}finally{latencies.push(performance.now()-start);if(latencies.length>window)latencies.shift();busy=false;}}});
}
