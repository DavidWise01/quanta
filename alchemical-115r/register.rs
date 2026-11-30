// ALCHEMICAL-115R — fixed register, single transition. .dlw
#[path="../alchemical-111r/machine.rs"] mod machine;
use machine::Machine;
const NONE:u64=u64::MAX;
const MAX:u64=9007199254740991;
#[repr(C)]
pub struct Register{pub last:u64,pub high:u64,pub good:u64,pub flags:u64,pub result:u64}
fn valid(v:u64)->bool{v==NONE||v<=MAX}
fn opt(v:u64)->Option<u64>{if v==NONE{None}else{Some(v)}}
pub fn step(last:u64,high:u64,good:u32,flags:u32,event:u32,t:u64,n:u64)->Option<Register>{
 if !valid(last)||!valid(high)||good>12||flags>15||event>4{return None;}
 let(open,active,cancel,q)=(flags&1!=0,flags&2!=0,flags&4!=0,flags&8!=0);
 if (last!=NONE&&(high==NONE||last>high))||(cancel&&!active)||(q&&open)||(last==NONE&&(good!=0||open)){return None;}
 let mut m=Machine{last:opt(last),high:opt(high),good:good as u8,open,active,cancel,quarantine:q};
 let r=match event{0=>m.observe(t,n),1=>{m.tick(n);"TICK"},2=>m.admit(n),3=>m.retire(true),4=>m.retire(false),_=>return None};
 let result=match r{"SEED"=>0,"CLOCK_OR_STALE"=>1,"CLOCK"=>2,"PRESSURE"=>3,"RECOVERY"=>4,"WITHIN"=>5,"TICK"=>6,"QUARANTINED"=>7,"BUSY"=>8,"STALE"=>9,"FRAME_PRESSURE"=>10,"RESERVED"=>11,"NO_ACTIVE"=>12,"RETIREMENT_UNCONFIRMED"=>13,"PREEMPTED"=>14,"RETIRED"=>15,_=>return None};
 Some(Register{last:m.last.unwrap_or(NONE),high:m.high.unwrap_or(NONE),good:m.good as u64,flags:(m.open as u64)|((m.active as u64)<<1)|((m.cancel as u64)<<2)|((m.quarantine as u64)<<3),result})
}
// WASM instance-local output, synchronous single caller only. No arbitrary pointer writes.
#[cfg(target_arch="wasm32")]
static mut OUT:Register=Register{last:NONE,high:NONE,good:0,flags:0,result:NONE};
#[cfg(target_arch="wasm32")]
#[no_mangle]
pub extern "C" fn register_ptr()->*const Register{core::ptr::addr_of!(OUT)}
#[cfg(target_arch="wasm32")]
#[no_mangle]
pub extern "C" fn transition_packed(last:u64,high:u64,good:u32,flags:u32,event:u32,t:u64,n:u64)->u32{
 let (r,status)=match step(last,high,good,flags,event,t,n){Some(r)=>(r,0),None=>(Register{last:NONE,high:NONE,good:0,flags:0,result:NONE},1)};
 unsafe{core::ptr::addr_of_mut!(OUT).write(r);}
 status
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn size(){assert_eq!(core::mem::size_of::<Register>(),40);}
 #[test]fn seed(){let r=step(NONE,NONE,0,0,0,0,0).unwrap();assert_eq!((r.last,r.high,r.result),(0,0,0));}
 #[test]fn invalid(){for (l,h,g,f,e) in [(MAX+1,NONE,0,0,0),(0,NONE,0,0,0),(NONE,NONE,13,0,0),(NONE,NONE,0,16,0),(NONE,NONE,0,4,0),(0,0,0,9,0),(NONE,NONE,0,0,5)]{assert!(step(l,h,g,f,e,0,0).is_none());}}
}
