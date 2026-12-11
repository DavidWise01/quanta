//! Bounded symbolic RSI: no executable candidate code, network or permission changes.
use crate::{hash,Hash};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
#[repr(u8)]
pub enum Tier { I=0, Id=1, Sid=2 }
pub fn coordinate(tick:u64)->(Tier,u8) {
    ([Tier::I,Tier::Id,Tier::Sid][((tick/3)%3) as usize], (tick%3+1) as u8)
}
const TARGET:[u8;9]=[1,0,1,0,1,0,1,0,1];
fn score(v:&[u8;9])->usize { v.iter().zip(TARGET.iter()).filter(|(a,b)| a==b).count() }
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct State { identity:Hash, other:Hash, tick:u64, tip:Hash, cells:[u8;9] }
#[derive(Clone,Debug)]
pub struct Proposal { pub identity:Hash, pub other:Hash, pub predecessor:Hash, pub tick:u64, pub cells:[u8;9] }
impl Proposal {
    pub fn digest(&self)->Hash {
        let mut b=b"RSI-002/proposal/v1".to_vec();
        b.extend(self.identity); b.extend(self.other); b.extend(self.predecessor);
        b.extend(self.tick.to_be_bytes()); b.extend(self.cells); hash(&b)
    }
}
/// Trusted caller must authenticate regulator identity and approval provenance externally.
#[derive(Clone,Copy)]
pub struct Approval { pub tier:Tier, pub proposal:Hash }
#[derive(Debug,PartialEq,Eq)]
pub enum Denial { Identity, Stale, Bounds, Scope, NoGain, Approval, Overflow }
impl State {
    pub fn new(identity:Hash,other:Hash)->Result<Self,Denial> {
        if identity==other {return Err(Denial::Identity)}
        let mut b=b"RSI-002/genesis/v1".to_vec(); b.extend(identity); b.extend(other);
        Ok(Self{identity,other,tick:0,tip:hash(&b),cells:[0;9]})
    }
    pub fn tip(&self)->Hash {self.tip}
    pub fn tick(&self)->u64 {self.tick}
    pub fn score(&self)->usize {score(&self.cells)}
    pub fn proposal(&self,cells:[u8;9])->Proposal {
        Proposal{identity:self.identity,other:self.other,predecessor:self.tip,tick:self.tick,cells}
    }
    /// One active tier may change only its three cells. No evaluator or authority changes.
    /// Receipts are returned; durable storage and authenticated approvals are outside this model.
    pub fn admit(&mut self,p:&Proposal,a:[Approval;2])->Result<Hash,Denial> {
        if p.identity!=self.identity || p.other!=self.other {return Err(Denial::Identity)}
        if p.predecessor!=self.tip || p.tick!=self.tick {return Err(Denial::Stale)}
        if p.cells.iter().any(|&v|v>1) {return Err(Denial::Bounds)}
        let (active,_)=coordinate(self.tick);
        let start=active as usize*3;
        if (0..9).any(|i| (i<start || i>=start+3) && p.cells[i]!=self.cells[i]) {return Err(Denial::Scope)}
        if score(&p.cells)<=score(&self.cells) {return Err(Denial::NoGain)}
        let d=p.digest();
        if a[0].tier==a[1].tier || a.iter().any(|x|x.tier==active || x.proposal!=d) {return Err(Denial::Approval)}
        let next=self.tick.checked_add(1).ok_or(Denial::Overflow)?;
        let mut b=b"RSI-002/receipt/v1".to_vec(); b.extend(self.tip); b.extend(d); b.extend(next.to_be_bytes());
        let tip=hash(&b); self.cells=p.cells; self.tick=next; self.tip=tip; Ok(tip)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture()->(State,Proposal,[Approval;2]) {
        let s=State::new(hash(b"self"),hash(b"other")).unwrap();
        let p=s.proposal([1,0,0,0,0,0,0,0,0]);
        let d=p.digest();
        (s,p,[Approval{tier:Tier::Id,proposal:d},Approval{tier:Tier::Sid,proposal:d}])
    }
    #[test] fn rotation(){for n in 0..27 {assert_eq!(coordinate(n),coordinate(n%9));} assert_eq!(coordinate(8),(Tier::Sid,3));}
    #[test] fn accepts_gain_and_denies_replay(){let(mut s,p,a)=fixture();let old=s.tip();assert!(s.admit(&p,a).is_ok());assert_ne!(s.tip(),old);assert_eq!(s.score(),5);assert_eq!(s.admit(&p,a),Err(Denial::Stale));}
    #[test] fn identity(){let(mut s,mut p,a)=fixture();p.identity=hash(b"fake");assert_eq!(s.admit(&p,a),Err(Denial::Identity));}
    #[test] fn otherness(){let(mut s,mut p,a)=fixture();p.other=p.identity;assert_eq!(s.admit(&p,a),Err(Denial::Identity));assert_eq!(State::new(p.identity,p.identity),Err(Denial::Identity));}
    #[test] fn rollback(){let(mut s,mut p,a)=fixture();p.predecessor=[0;32];assert_eq!(s.admit(&p,a),Err(Denial::Stale));}
    #[test] fn scope(){let(mut s,mut p,a)=fixture();p.cells[4]=1;assert_eq!(s.admit(&p,a),Err(Denial::Scope));}
    #[test] fn bounds(){let(mut s,mut p,a)=fixture();p.cells[0]=2;assert_eq!(s.admit(&p,a),Err(Denial::Bounds));}
    #[test] fn no_gain(){let(mut s,_,a)=fixture();let p=s.proposal([0;9]);assert_eq!(s.admit(&p,a),Err(Denial::NoGain));}
    #[test] fn approvals(){let(mut s,p,a)=fixture();let old=s.clone();for bad in [[a[0],a[0]],[Approval{tier:Tier::I,proposal:p.digest()},a[1]],[Approval{tier:Tier::Id,proposal:[0;32]},a[1]]] {assert_eq!(s.admit(&p,bad),Err(Denial::Approval));assert_eq!(s,old);}}
}
