// ALCHEMICAL-108R — integer microsecond constitution. .dlw
export function classify(previous,current,now){
 if(![previous,current,now].every(v=>Number.isSafeInteger(v)&&v>=0))return 'INVALID';
 if(current<=previous||now<current)return 'CLOCK';
 if(now-current>50000)return 'STALE';
 const delta=current-previous;
 if(delta>33333)return 'PRESSURE';
 return delta<=20000?'RECOVERY':'WITHIN';
}
