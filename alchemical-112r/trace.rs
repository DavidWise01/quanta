// ALCHEMICAL-112R — native trace runner. .dlw
#[path="../alchemical-111r/machine.rs"] mod machine;
use machine::Machine;
fn opt(v:Option<u64>)->String{v.map(|n|n.to_string()).unwrap_or("-".into())}
fn main(){
 let alphabet=["stable","pressure","within","stale","reverse","admit","ack","fail"];
 for seed in [0,11,12]{for path in 0..512{
 let mut m=Machine::default();let mut t=0u64;m.observe(t,t);
 for _ in 0..seed{t+=16000;m.observe(t,t);}
 for step in 0..3{
 let e=alphabet[(path>>(3*(2-step)))&7];
 let r=match e{
 "stable"=>{t+=16000;m.observe(t,t)},
 "pressure"=>{t+=33334;m.observe(t,t)},
 "within"=>{t+=20001;m.observe(t,t)},
 "stale"=>{t+=50001;m.tick(t);"TICK"},
 "reverse"=>{if t==0 {m.tick(u64::MAX)}else{m.tick(t-1)};"TICK"},
 "admit"=>m.admit(t),"ack"=>m.retire(true),"fail"=>m.retire(false),_=>unreachable!()};
 println!("{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|HOLD",seed,path,step,e,r,opt(m.last),opt(m.high),m.good,m.open as u8,m.active as u8,m.cancel as u8,m.quarantine as u8);
 }
 }}
}
