// ALCHEMICAL-112R — canonical ASCII trace, LF terminated. .dlw
import {machine} from '../alchemical-109r/machine.mjs';
import {createHash} from 'node:crypto';
import {writeFileSync} from 'node:fs';
const alphabet=['stable','pressure','within','stale','reverse','admit','ack','fail'];
const lines=[];
for(const seed of [0,11,12])for(let path=0;path<512;path++){
 const m=machine();let t=0;m.observe(t,t);
 for(let i=0;i<seed;i++){t+=16000;m.observe(t,t);}
 for(let step=0;step<3;step++){
 const e=alphabet[(path>>(3*(2-step)))&7];let r;
 switch(e){case 'stable':t+=16000;r=m.observe(t,t);break;case 'pressure':t+=33334;r=m.observe(t,t);break;case 'within':t+=20001;r=m.observe(t,t);break;case 'stale':t+=50001;m.tick(t);r='TICK';break;case 'reverse':m.tick(t-1);r='TICK';break;case 'admit':r=m.admit(t);break;case 'ack':r=m.retire(true);break;case 'fail':r=m.retire(false);break;}
 const s=m.snapshot();
 lines.push([seed,path,step,e,r,s.last??'-',s.high??'-',s.good,+s.open,+s.active,+s.cancel,+s.quarantine,'HOLD'].join('|'));
 }
}
const trace=lines.join('\n')+'\n';
writeFileSync(process.argv[2]??'js.trace',trace,{flag:'wx'});
console.log(JSON.stringify({rows:lines.length,sha256:createHash('sha256').update(trace).digest('hex')}));
