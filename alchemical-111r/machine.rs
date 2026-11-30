// ALCHEMICAL-111R — native integer temporal constitution. .dlw
const MAX:u64=9007199254740991;
#[derive(Debug,Default,Clone,PartialEq,Eq)]
pub struct Machine {
 pub last:Option<u64>,pub high:Option<u64>,pub good:u8,
 pub open:bool,pub active:bool,pub cancel:bool,pub quarantine:bool
}
impl Machine {
 pub const AUTHORITY:&'static str="HOLD";
 fn close(&mut self){self.open=false;self.good=0;if self.active{self.cancel=true;}}
 fn clock(&mut self,n:u64)->bool{
 if n>MAX || self.high.is_some_and(|h|n<h){self.close();self.last=None;return false;}
 self.high=Some(n);true
 }
 fn fresh(&mut self,n:u64)->bool{
 if !self.clock(n)||self.last.is_none_or(|l|n.saturating_sub(l)>50000){self.close();self.last=None;return false;}true
 }
 pub fn observe(&mut self,t:u64,n:u64)->&'static str{
 if !self.clock(n)||t>MAX||t>n||n-t>50000{self.close();self.last=None;return "CLOCK_OR_STALE";}
 let Some(p)=self.last else{self.last=Some(t);return "SEED";};
 if t<=p{self.close();self.last=None;return "CLOCK";}
 self.last=Some(t);
 let d=t-p;
 if d>33333{self.close();"PRESSURE"}
 else if d<=20000{self.good=(self.good+1).min(12);if self.good==12&&!self.quarantine{self.open=true;}"RECOVERY"}
 else{self.good=0;"WITHIN"}
 }
 pub fn tick(&mut self,n:u64){self.fresh(n);}
 pub fn admit(&mut self,n:u64)->&'static str{
 let ok=self.fresh(n);
 if self.quarantine{return "QUARANTINED";}
 if self.active{return "BUSY";}
 if !ok{return "STALE";}
 if !self.open{return "FRAME_PRESSURE";}
 self.active=true;self.cancel=false;"RESERVED"
 }
 pub fn retire(&mut self,ack:bool)->&'static str{
 if !self.active{return "NO_ACTIVE";}
 if !ack{self.quarantine=true;self.close();return "RETIREMENT_UNCONFIRMED";}
 self.active=false;let r=if self.cancel{"PREEMPTED"}else{"RETIRED"};self.cancel=false;r
 }
}
