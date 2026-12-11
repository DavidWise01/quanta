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
    /// Advance logical time without changing any mutable cell.
    /// Observation is domain-separated from improvement receipts.
    pub fn observation_digest(&self)->Hash {
        let mut b=b"RSI-002/observe/v1".to_vec();
        b.extend(self.identity); b.extend(self.other); b.extend(self.tip);
        b.extend(self.tick.to_be_bytes()); b.extend(self.cells); hash(&b)
    }
    pub fn observe(&mut self,a:[Approval;2])->Result<Hash,Denial> {
        let (active,_)=coordinate(self.tick);
        let d=self.observation_digest();
        if a[0].tier==a[1].tier || a.iter().any(|x|x.tier==active || x.proposal!=d) {return Err(Denial::Approval)}
        let next=self.tick.checked_add(1).ok_or(Denial::Overflow)?;
        let mut b=b"RSI-002/observation-receipt/v1".to_vec();
        b.extend(self.tip); b.extend(d); b.extend(next.to_be_bytes());
        let tip=hash(&b); self.tick=next; self.tip=tip; Ok(tip)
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
    fn approvals_for(s:&State,d:Hash)->[Approval;2] {
        let (active,_)=coordinate(s.tick());
        let mut tiers=[Tier::I,Tier::Id,Tier::Sid].into_iter().filter(|t|*t!=active);
        [Approval{tier:tiers.next().unwrap(),proposal:d},Approval{tier:tiers.next().unwrap(),proposal:d}]
    }
    #[test] fn observation_rotation(){
        let (mut s,_,_)=fixture();let initial=s.clone();
        for n in 0..27 {
            let d=s.observation_digest();let a=approvals_for(&s,d);let old=s.tip();
            assert!(s.observe(a).is_ok());assert_eq!(s.tick(),n+1);
            assert_ne!(s.tip(),old);assert_eq!(s.cells,initial.cells);
            assert_eq!(s.identity,initial.identity);assert_eq!(s.other,initial.other);
            let snapshot=s.clone();assert_eq!(s.observe(a),Err(Denial::Approval));assert_eq!(s,snapshot);
        }
    }
    #[test] fn observation_domain_separation(){
        let (mut s,p,a)=fixture();let initial=s.clone();
        assert_eq!(s.observe(a),Err(Denial::Approval));assert_eq!(s,initial);
        let a=approvals_for(&s,s.observation_digest());
        assert_eq!(s.admit(&p,a),Err(Denial::Approval));assert_eq!(s,initial);
    }
    #[test] fn optimum_does_not_stall(){
        let (mut s,_,_)=fixture();
        for _ in 0..18 {
            let (tier,_)=coordinate(s.tick());let start=tier as usize*3;
            let mut cells=s.cells;cells[start..start+3].copy_from_slice(&TARGET[start..start+3]);
            if score(&cells)>s.score() {
                let p=s.proposal(cells);let a=approvals_for(&s,p.digest());s.admit(&p,a).unwrap();
            } else {let a=approvals_for(&s,s.observation_digest());s.observe(a).unwrap();}
        }
        assert_eq!(s.score(),9);assert_eq!(s.tick(),18);assert_eq!(s.cells,TARGET);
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

 /// Authenticated bounded interface. The legacy State API is not an authorization boundary.
 pub mod signed {
    use super::*;
    use ed25519_dalek::{Signature,VerifyingKey};
    #[derive(Clone,Copy)]
    pub struct SignedApproval { pub tier:Tier, pub signature:[u8;64] }
    pub struct Engine { state:State, keys:[VerifyingKey;3], enrollment:Hash }
    pub fn message(enrollment:Hash,tier:Tier,digest:Hash)->Vec<u8>{
        let mut m=b"RSI-003/approval/v1".to_vec();
        m.extend(enrollment);m.push(tier as u8);m.extend(digest);m
    }
    impl Engine {
        /// Keys and instance identifier must come from trusted external provisioning.
        pub fn new(identity:Hash,other:Hash,instance:Hash,keys:[VerifyingKey;3])->Result<Self,Denial>{
            if keys.iter().any(|k|k.is_weak()) || keys[0]==keys[1] || keys[0]==keys[2] || keys[1]==keys[2] {return Err(Denial::Approval)}
            let mut state=State::new(identity,other)?;
            let mut b=b"RSI-003/enrollment/v1".to_vec();
            b.extend(identity);b.extend(other);b.extend(instance);
            for k in &keys {b.extend(k.to_bytes());}
            let enrollment=hash(&b);state.tip=enrollment;
            Ok(Self{state,keys,enrollment})
        }
        pub fn state(&self)->&State {&self.state}
        pub fn enrollment(&self)->Hash {self.enrollment}
        fn verify(&self,d:Hash,a:[SignedApproval;2])->Result<[Approval;2],Denial>{
            let (active,_)=coordinate(self.state.tick);
            if a[0].tier==a[1].tier || a.iter().any(|x|x.tier==active){return Err(Denial::Approval)}
            for x in &a {
                self.keys[x.tier as usize].verify_strict(&message(self.enrollment,x.tier,d),&Signature::from_bytes(&x.signature)).map_err(|_|Denial::Approval)?;
            }
            Ok(a.map(|x|Approval{tier:x.tier,proposal:d}))
        }
        pub fn observe(&mut self,a:[SignedApproval;2])->Result<Hash,Denial>{
            let verified=self.verify(self.state.observation_digest(),a)?;
            self.state.observe(verified)
        }
        pub fn admit(&mut self,p:&Proposal,a:[SignedApproval;2])->Result<Hash,Denial>{
            let verified=self.verify(p.digest(),a)?;
            self.state.admit(p,verified)
        }
    }
    #[cfg(test)]
    mod tests {
        use super::*;
        use ed25519_dalek::{Signer,SigningKey};
        fn fixture(instance:u8)->(Engine,[SigningKey;3]){
            let keys=[1,2,3].map(|v|SigningKey::from_bytes(&[v;32]));
            let engine=Engine::new(hash(b"self"),hash(b"other"),[instance;32],keys.each_ref().map(|k|k.verifying_key())).unwrap();
            (engine,keys)
        }
        fn sign(e:&Engine,k:&[SigningKey;3],t:Tier,d:Hash)->SignedApproval{
            SignedApproval{tier:t,signature:k[t as usize].sign(&message(e.enrollment(),t,d)).to_bytes()}
        }
        fn pair(e:&Engine,k:&[SigningKey;3],d:Hash)->[SignedApproval;2]{
            [sign(e,k,Tier::Id,d),sign(e,k,Tier::Sid,d)]
        }
        #[test] fn signed_gain_and_replay(){
            let(mut e,k)=fixture(7);let p=e.state().proposal([1,0,0,0,0,0,0,0,0]);let a=pair(&e,&k,p.digest());
            assert!(e.admit(&p,a).is_ok());let old=e.state().clone();
            assert!(e.admit(&p,a).is_err());assert_eq!(e.state(),&old);
        }
        #[test] fn signature_mutation(){
            let(mut e,k)=fixture(7);let d=e.state().observation_digest();let a=pair(&e,&k,d);let old=e.state().clone();
            for bit in 0..1024 {let mut bad=a;bad[bit/512].signature[(bit%512)/8]^=1u8<<(bit%8);
                assert_eq!(e.observe(bad),Err(Denial::Approval));assert_eq!(e.state(),&old);}
            assert!(e.observe(a).is_ok());
        }
        #[test] fn cross_instance(){
            let(e,k)=fixture(7);let(mut other,_)=fixture(8);let a=pair(&e,&k,e.state().observation_digest());
            assert_eq!(other.observe(a),Err(Denial::Approval));
        }
        #[test] fn domain_and_role(){
            let(mut e,k)=fixture(7);let d=e.state().observation_digest();let a=pair(&e,&k,d);
            let p=e.state().proposal([1,0,0,0,0,0,0,0,0]);
            assert_eq!(e.admit(&p,a),Err(Denial::Approval));
            assert_eq!(e.observe([a[0],a[0]]),Err(Denial::Approval));
            assert_eq!(e.observe([sign(&e,&k,Tier::I,d),a[1]]),Err(Denial::Approval));
            let mut swapped=a;swapped[0].signature=a[1].signature;
            assert_eq!(e.observe(swapped),Err(Denial::Approval));
        }
        #[test] fn duplicate_enrollment(){
            let(_,k)=fixture(7);let v=k[0].verifying_key();
            assert!(matches!(Engine::new([1;32],[2;32],[3;32],[v,v,k[2].verifying_key()]),Err(Denial::Approval)));
        }
    }
 }
