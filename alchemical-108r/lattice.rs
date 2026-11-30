// ALCHEMICAL-108R — safe-integer parity with JavaScript. .dlw
pub fn classify(previous:u64,current:u64,now:u64)->u32 {
 const MAX:u64=9007199254740991;
 if previous>MAX || current>MAX || now>MAX {return 0;}
 if current<=previous || now<current {return 1;}
 if now-current>50000 {return 2;}
 let delta=current-previous;
 if delta>33333 {return 3;}
 if delta<=20000 {return 4;}
 5
}
#[no_mangle]
pub extern "C" fn neon_classify(previous:u64,current:u64,now:u64)->u32 {
 classify(previous,current,now)
}
