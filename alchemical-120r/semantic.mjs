// ALCHEMICAL-120R — reference replay and external pin comparison. .dlw
import {machine} from '../alchemical-109r/machine.mjs';
import {verify} from '../alchemical-119r/verify.mjs';
import {createHash} from 'node:crypto';
const hash=b=>createHash('sha256').update(b).digest('hex');
const alphabet=['stable','pressure','within','stale','reverse','admit','ack','fail'];
export function reference(){
 const lines=[];
 for(const seed of [0,11,12])for(let path=0;path<512;path++){
 const m=machine();let t=0;m.observe(t,t);
 for(let i=0;i<seed;i++){t+=16000;m.observe(t,t);}
 for(let step=0;step<3;step++){
 const e=alphabet[(path>>(3*(2-step)))&7];let r;
 switch(e){case 'stable':t+=16000;r=m.observe(t,t);break;case 'pressure':t+=33334;r=m.observe(t,t);break;case 'within':t+=20001;r=m.observe(t,t);break;case 'stale':t+=50001;m.tick(t);r='TICK';break;case 'reverse':m.tick(t-1);r='TICK';break;case 'admit':r=m.admit(t);break;case 'ack':r=m.retire(true);break;case 'fail':r=m.retire(false);break;}
 const s=m.snapshot();
 lines.push([seed,path,step,e,r,s.last??'-',s.high??'-',s.good,+s.open,+s.active,+s.cancel,+s.quarantine,'HOLD'].join('|'));
 }}
 return Buffer.from(lines.join('\n')+'\n');
}
const result=(status,detail)=>Object.freeze({status,detail,authority:'HOLD',historicalWrites:0});
export function semantic(meta,files,pin){
 const base=verify(meta,files);
 if(base.status!=='CONSISTENT_RECEIPT_UNAUTHENTICATED')return base;
 const expected=reference(),trace=files.get('js.trace');
 if(!trace.equals(expected))return result('SEMANTIC_MISMATCH','canonical replay');
 if(!pin)return result('SEMANTIC_MATCH_UNPINNED',hash(expected));
 if(pin.head_sha!==meta.head_sha||pin.run_id!==meta.run_id||pin.run_attempt!==meta.run_attempt||pin.artifact_id!==meta.artifact_id)return result('PIN_IDENTITY_MISMATCH','external identity');
 if(pin.trace_sha256!==hash(expected)||pin.manifest_sha256!==hash(files.get('SHA256SUMS')))return result('PIN_DIGEST_MISMATCH','external digest');
 return result('PIN_MATCH_CUSTODY_UNVERIFIED',hash(expected));
}
