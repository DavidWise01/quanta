// ALCHEMICAL-099R: cooperative origin-scoped exclusive ownership. .dlw
import {coordinator} from '../alchemical-098r/commit.mjs';
const result=status=>Object.freeze({status,authority:'HOLD',historicalOverwrites:0});
export function ownership(locks,journal,witness){
 const core=coordinator(journal,witness);
 return Object.freeze({async run(start){
 if(!locks||typeof locks.request!=='function')return result('LOCK_UNAVAILABLE');
 try{return await locks.request('neon-reservation-v1',{mode:'exclusive',ifAvailable:true},async lock=>{
 if(!lock)return result('OWNERSHIP_BUSY');
 return await core.run(start);
 });}catch{return result('LOCK_FAILURE');}
 }});
}
