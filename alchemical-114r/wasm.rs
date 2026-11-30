// ALCHEMICAL-114R — stateless ABI over the retained Rust machine. .dlw
#[path="../alchemical-111r/machine.rs"] mod machine;
use machine::Machine;
const NONE:u64=u64::MAX;
fn opt(v:u64)->Option<u64>{if v==NONE{None}else{Some(v)}}
fn enc(v:Option<u64>)->u64{v.unwrap_or(NONE)}
// Return one output field per invocation; all inputs are immutable.
#[no_mangle]
pub extern "C" fn transition(last:u64,high:u64,good:u32,flags:u32,event:u32,t:u64,n:u64,field:u32)->u64{
 if good>12||flags>15||event>4||field>4{return NONE;}
 let mut m=Machine{last:opt(last),high:opt(high),good:good as u8,open:flags&1!=0,active:flags&2!=0,cancel:flags&4!=0,quarantine:flags&8!=0};
 let r=match event{0=>m.observe(t,n),1=>{m.tick(n);"TICK"},2=>m.admit(n),3=>m.retire(true),4=>m.retire(false),_=>unreachable!()};
 match field{
 0=>enc(m.last),1=>enc(m.high),2=>m.good as u64,
 3=>(m.open as u64)|((m.active as u64)<<1)|((m.cancel as u64)<<2)|((m.quarantine as u64)<<3),
 4=>match r{"SEED"=>0,"CLOCK_OR_STALE"=>1,"CLOCK"=>2,"PRESSURE"=>3,"RECOVERY"=>4,"WITHIN"=>5,"TICK"=>6,"QUARANTINED"=>7,"BUSY"=>8,"STALE"=>9,"FRAME_PRESSURE"=>10,"RESERVED"=>11,"NO_ACTIVE"=>12,"RETIREMENT_UNCONFIRMED"=>13,"PREEMPTED"=>14,"RETIRED"=>15,_=>NONE},
 _=>NONE}
}
