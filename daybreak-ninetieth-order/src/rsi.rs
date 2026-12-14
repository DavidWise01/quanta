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
    // Synthetic fixtures cover the entire bounded state space, including unreachable histories.
    #[test] fn exhaustive_state_space(){
        let mut counts=[0usize;3];let mut observations=0usize;
        let reference=0b101010101u16;
        for mask in 0u16..512{
            for tick in 0u64..9{
                let mut original=State::new(hash(b"self"),hash(b"other")).unwrap();
                original.cells=std::array::from_fn(|i|((mask>>i)&1) as u8);
                original.tick=tick;
                let mut context=b"RSI-008/fixture".to_vec();
                context.extend(mask.to_be_bytes());context.extend(tick.to_be_bytes());
                original.tip=hash(&context);
                let start=(tick as usize/3)*3;
                let initial_distance=(mask^reference).count_ones();
                assert_eq!(original.score(),9-initial_distance as usize);
                for local in 0u16..8{
                    let candidate=(mask & !(7u16<<start))|(local<<start);
                    let cells=std::array::from_fn(|i|((candidate>>i)&1) as u8);
                    let p=original.proposal(cells);let a=approvals_for(&original,p.digest());
                    let mut s=original.clone();
                    let distance=(candidate^reference).count_ones();
                    let outcome=s.admit(&p,a);
                    if distance<initial_distance{
                        counts[0]+=1;assert!(outcome.is_ok());
                        assert_eq!(s.cells,cells);assert_eq!(s.tick,tick+1);
                        assert_eq!(s.identity,original.identity);assert_eq!(s.other,original.other);
                        assert_eq!(s.score(),9-distance as usize);
                        assert_ne!(s.tip,original.tip);
                        let snapshot=s.clone();assert_eq!(s.admit(&p,a),Err(Denial::Stale));assert_eq!(s,snapshot);
                    }else{
                        counts[if distance==initial_distance{1}else{2}]+=1;
                        assert_eq!(outcome,Err(Denial::NoGain));assert_eq!(s,original);
                    }
                }
                let mut s=original.clone();let a=approvals_for(&s,s.observation_digest());
                assert!(s.observe(a).is_ok());assert_eq!(s.cells,original.cells);
                assert_eq!(s.identity,original.identity);assert_eq!(s.other,original.other);
                assert_eq!(s.tick,tick+1);assert_ne!(s.tip,original.tip);
                observations+=1;
            }
        }
        assert_eq!(counts,[12672,11520,12672]);assert_eq!(observations,4608);
    }
    #[test] fn exhaustive_convergence(){
        let mut gains=0usize;let mut observations=0usize;
        for mask in 0u16..512{
            for tick in 0u64..9{
                let mut s=State::new(hash(b"self"),hash(b"other")).unwrap();
                s.cells=std::array::from_fn(|i|((mask>>i)&1) as u8);s.tick=tick;
                let original=s.clone();let bound=9-s.score();let mut local_gains=0;
                for step in 0..18{
                    let old=s.clone();let start=(s.tick as usize/3%3)*3;
                    let mut cells=s.cells;cells[start..start+3].copy_from_slice(&TARGET[start..start+3]);
                    if cells!=s.cells{
                        let p=s.proposal(cells);let a=approvals_for(&s,p.digest());
                        s.admit(&p,a).unwrap();local_gains+=1;gains+=1;
                        assert!(s.score()>old.score());
                    }else{
                        let a=approvals_for(&s,s.observation_digest());
                        s.observe(a).unwrap();observations+=1;assert_eq!(s.cells,old.cells);
                    }
                    assert_eq!(s.identity,original.identity);assert_eq!(s.other,original.other);
                    assert_eq!(s.tick,tick+step+1);assert_ne!(s.tip,old.tip);
                    assert!(local_gains<=bound);assert!(s.score()>=old.score());
                    if step>=8{assert_eq!(s.cells,TARGET);}
                }
            }
        }
        assert_eq!(gains,12096);assert_eq!(observations,70848);
    }
    #[test] fn optimum_homeostasis(){
        let mut s=State::new(hash(b"self"),hash(b"other")).unwrap();
        s.cells=TARGET;
        let original=s.clone();
        let mut denials=0usize;
        for tick in 0..360u64{
            let start=(tick as usize/3%3)*3;
            for local in 0..8u8{
                let mut cells=s.cells;
                for i in 0..3{cells[start+i]=(local>>i)&1;}
                let p=s.proposal(cells);let a=approvals_for(&s,p.digest());let old=s.clone();
                assert_eq!(s.admit(&p,a),Err(Denial::NoGain));assert_eq!(s,old);denials+=1;
            }
            let old=s.clone();let a=approvals_for(&s,s.observation_digest());
            s.observe(a).unwrap();assert_eq!(s.cells,TARGET);assert_eq!(s.score(),9);
            assert_eq!(s.identity,original.identity);assert_eq!(s.other,original.other);
            assert_eq!(s.tick,tick+1);assert_ne!(s.tip,old.tip);
            let snapshot=s.clone();assert_eq!(s.observe(a),Err(Denial::Approval));assert_eq!(s,snapshot);
        }
        assert_eq!(denials,2880);assert_eq!(s.tick,360);
        s.tick=u64::MAX;
        let a=approvals_for(&s,s.observation_digest());let old=s.clone();
        assert_eq!(s.observe(a),Err(Denial::Overflow));assert_eq!(s,old);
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


/// Deterministic qualification accounting. Evidence digests are not independently
/// authenticated execution receipts; this registry grants no operational authority.
pub mod qualification_ranges {
    use super::*;
    pub const RANGES:usize=1080;
    pub const CASES:usize=3072;
    pub const TOTAL:usize=RANGES*CASES;
    pub fn bounds(range:usize)->Option<(usize,usize)>{
        if range>=RANGES{return None}
        Some((range*CASES,(range+1)*CASES))
    }
    /// Ordered streaming commitment; no execution authority or external attestation.
    pub struct Transcript { range:usize, next:usize, end:usize, tip:Hash }
    impl Transcript {
        pub fn new(range:usize,fixture:Hash)->Result<Self,Denial>{
            let (next,end)=bounds(range).ok_or(Denial::Bounds)?;
            let mut b=b"RSI-018/transcript/v1".to_vec();b.extend(fixture);b.extend((range as u64).to_be_bytes());
            Ok(Self{range,next,end,tip:hash(&b)})
        }
        pub fn observe(&mut self,ordinal:usize,denied:bool)->Result<(),Denial>{
            if self.next>=self.end || !denied{return Err(Denial::Bounds)}
            if ordinal!=self.next{return Err(Denial::Stale)}
            let mut b=b"RSI-018/outcome/v1".to_vec();b.extend(self.tip);b.extend((ordinal as u64).to_be_bytes());b.push(u8::from(denied));
            self.tip=hash(&b);self.next+=1;Ok(())
        }
        pub fn finish(&self)->Result<(usize,Hash),Denial>{
            if self.next!=self.end{return Err(Denial::Bounds)}
            Ok((self.range,self.tip))
        }
    }
    pub struct Registry { manifest:Hash, tip:Hash, completed:usize }
    impl Registry {
        pub fn new(fixture:Hash)->Self{
            let mut b=b"RSI-016/manifest/v1".to_vec();b.extend(fixture);
            b.extend((RANGES as u64).to_be_bytes());b.extend((CASES as u64).to_be_bytes());
            let manifest=hash(&b);Self{manifest,tip:manifest,completed:0}
        }
        pub fn tip(&self)->Hash{self.tip}
        pub fn covered(&self)->usize{self.completed*CASES}
        pub fn record(&mut self,range:usize,count:usize,predecessor:Hash,evidence:Hash)->Result<Hash,Denial>{
            if range>=RANGES||count!=CASES||evidence==[0;32]{return Err(Denial::Bounds)}
            if range!=self.completed||predecessor!=self.tip{return Err(Denial::Stale)}
            let mut b=b"RSI-016/range/v1".to_vec();b.extend(self.manifest);b.extend(predecessor);
            b.extend((range as u64).to_be_bytes());b.extend((count as u64).to_be_bytes());b.extend(evidence);
            self.tip=hash(&b);self.completed+=1;Ok(self.tip)
        }
    }
    /// A distinct externally provisioned attestation key is required.
    /// Signature verification authenticates the attestor's claim, not execution itself.
    pub struct SignedRegistry {
        inner:Registry,
        witness:ed25519_dalek::VerifyingKey,
    }
    #[derive(Clone)]
    pub struct ExecutionReceipt {
        pub range:u64,
        pub denied:u64,
        pub accepted:u64,
        pub predecessor:Hash,
        pub outcomes:Hash,
        pub run:Hash,
    }
    impl SignedRegistry {
        pub fn new(fixture:Hash,witness:ed25519_dalek::VerifyingKey)->Result<Self,Denial>{
            if witness.is_weak(){return Err(Denial::Approval)}
            let mut b=b"RSI-017/enrollment/v1".to_vec();b.extend(fixture);b.extend(witness.to_bytes());
            Ok(Self{inner:Registry::new(hash(&b)),witness})
        }
        pub fn tip(&self)->Hash{self.inner.tip()}
        pub fn covered(&self)->usize{self.inner.covered()}
        pub fn message(&self,r:&ExecutionReceipt)->Vec<u8>{
            let mut b=b"RSI-017/receipt/v1".to_vec();
            b.extend(self.inner.manifest);
            b.extend(r.range.to_be_bytes());b.extend(r.denied.to_be_bytes());b.extend(r.accepted.to_be_bytes());
            b.extend(r.predecessor);b.extend(r.outcomes);b.extend(r.run);b
        }
        pub fn admit(&mut self,r:&ExecutionReceipt,sig:[u8;64])->Result<Hash,Denial>{
            if r.range>=RANGES as u64 || r.denied!=CASES as u64 || r.accepted!=0 || r.outcomes==[0;32] || r.run==[0;32]{return Err(Denial::Bounds)}
            let mut m=self.message(r);
            self.witness.verify_strict(&m,&ed25519_dalek::Signature::from_bytes(&sig)).map_err(|_|Denial::Approval)?;
            m.extend(sig);
            self.inner.record(r.range as usize,CASES,r.predecessor,hash(&m))
        }
    }
    pub const BRACE_WIDTH:usize=144;
    /// Read-only receipt accounting snapshot. Manifest identifies the enrolled
    /// campaign, not a person. Counts describe admitted claims, not independent
    /// execution proof. No clock, observation counter or proposal queue is inferred.
    pub fn brace_observation(reg:&SignedRegistry)->[u8;BRACE_WIDTH]{
        let mut b=[0u8;BRACE_WIDTH];
        b[..32].copy_from_slice(&reg.inner.manifest);
        b[32..64].copy_from_slice(&reg.tip());
        let ranges=reg.inner.completed as u64;
        let cases=reg.covered() as u64;
        // Logical tick and past lives denote receipt ordinal/count.
        // Present reads and future writes are deliberately untracked (zero).
        for (i,v) in [ranges,ranges,0,0,ranges,cases].iter().enumerate(){
            b[64+i*8..72+i*8].copy_from_slice(&v.to_be_bytes());
        }
        let mut domain=b"RSI-027/observation/v1".to_vec();
        domain.extend_from_slice(&b[..112]);b[112..].copy_from_slice(&hash(&domain));b
    }
    /// Verify exact reflection of the supplied authenticated registry.
    /// The digest is not a signature. Trust depends on the registry and its pin.
    pub fn verify_brace_observation(reg:&SignedRegistry,bytes:&[u8])->Result<[u8;BRACE_WIDTH],Denial>{
        let snapshot:[u8;BRACE_WIDTH]=bytes.try_into().map_err(|_|Denial::Bounds)?;
        let mut domain=b"RSI-027/observation/v1".to_vec();
        domain.extend_from_slice(&snapshot[..112]);
        if snapshot[112..]!=hash(&domain){return Err(Denial::Approval)}
        if snapshot!=brace_observation(reg){return Err(Denial::Stale)}
        Ok(snapshot)
    }
    pub const RECEIPT_WIDTH:usize=184;
    /// Canonical record: three u64 values, three digests, one signature.
    pub fn encode_receipt(r:&ExecutionReceipt,sig:[u8;64])->[u8;RECEIPT_WIDTH]{
        let mut b=[0u8;RECEIPT_WIDTH];
        b[0..8].copy_from_slice(&r.range.to_be_bytes());
        b[8..16].copy_from_slice(&r.denied.to_be_bytes());
        b[16..24].copy_from_slice(&r.accepted.to_be_bytes());
        b[24..56].copy_from_slice(&r.predecessor);
        b[56..88].copy_from_slice(&r.outcomes);
        b[88..120].copy_from_slice(&r.run);
        b[120..184].copy_from_slice(&sig);b
    }
    /// Reconstruct only against an externally retained, authenticated highwater.
    /// This function does not provide durable storage or authenticate that pin.
    pub fn replay_receipts(fixture:Hash,witness:ed25519_dalek::VerifyingKey,bytes:&[u8],pin:Hash)->Result<SignedRegistry,Denial>{
        if bytes.len()%RECEIPT_WIDTH!=0||bytes.len()/RECEIPT_WIDTH>RANGES{return Err(Denial::Bounds)}
        let mut reg=SignedRegistry::new(fixture,witness)?;
        for b in bytes.chunks_exact(RECEIPT_WIDTH){
            let r=ExecutionReceipt{
                range:u64::from_be_bytes(b[0..8].try_into().unwrap()),
                denied:u64::from_be_bytes(b[8..16].try_into().unwrap()),
                accepted:u64::from_be_bytes(b[16..24].try_into().unwrap()),
                predecessor:b[24..56].try_into().unwrap(),
                outcomes:b[56..88].try_into().unwrap(),
                run:b[88..120].try_into().unwrap(),
            };
            reg.admit(&r,b[120..184].try_into().unwrap())?;
        }
        if reg.tip()!=pin{return Err(Denial::Stale)}
        Ok(reg)
    }
    /// Existing journal and externally retained predecessor required.
    /// After rename, errors may indicate uncertain commit; reconcile before retry.
    pub fn append_receipt(root:&std::path::Path,fixture:Hash,witness:ed25519_dalek::VerifyingKey,pin:Hash,r:&ExecutionReceipt,sig:[u8;64])->std::io::Result<Hash>{
        use std::{fs,io::{self,Read,Write}};
        use fs2::FileExt;
        let invalid=||io::Error::new(io::ErrorKind::InvalidData,"receipt admission denied");
        let lock=fs::OpenOptions::new().read(true).write(true).create(true).open(root.join("qualification.lock"))?;
        lock.lock_exclusive()?;
        let original=root.join("qualification.bin");let pending=root.join("qualification.pending");
        match fs::symlink_metadata(&pending){
            Ok(_)=>return Err(invalid()),
            Err(e) if e.kind()==io::ErrorKind::NotFound=>{},
            Err(e)=>return Err(e),
        }
        let mut bytes=Vec::new();
        fs::File::open(&original)?.take((RANGES*RECEIPT_WIDTH+1) as u64).read_to_end(&mut bytes)?;
        let mut reg=replay_receipts(fixture,witness,&bytes,pin).map_err(|_|invalid())?;
        let next=reg.admit(r,sig).map_err(|_|invalid())?;
        bytes.extend(encode_receipt(r,sig));
        #[cfg(test)] receipt_test_boundary(root,0);
        let mut file=fs::OpenOptions::new().write(true).create_new(true).open(&pending)?;
        #[cfg(test)] receipt_test_boundary(root,1);
        file.write_all(&bytes)?;file.sync_all()?;drop(file);
        #[cfg(test)] receipt_test_boundary(root,2);
        fs::rename(&pending,&original)?;
        #[cfg(test)] receipt_test_boundary(root,3);
        fs::File::open(root)?.sync_all()?;
        #[cfg(test)] receipt_test_boundary(root,4);
        let mut retained=Vec::new();
        fs::File::open(&original)?.take((RANGES*RECEIPT_WIDTH+1) as u64).read_to_end(&mut retained)?;
        if retained!=bytes{return Err(invalid())}
        replay_receipts(fixture,witness,&retained,next).map_err(|_|invalid())?;
        #[cfg(test)] receipt_test_boundary(root,5);
        Ok(next)
    }
    // Compiled only into unit-test binaries; no production interruption control.
    #[cfg(test)]
    fn receipt_test_boundary(root:&std::path::Path,stage:usize){
        if std::env::var_os("RSI023_ROOT").map(std::path::PathBuf::from).as_deref()!=Some(root){return}
        if std::env::var("RSI023_MODE").ok().as_deref()!=Some(format!("prod-{}",stage).as_str()){return}
        std::fs::write(root.join("ready"),b"ready").unwrap();
        loop{std::thread::sleep(std::time::Duration::from_millis(20));}
    }
    #[derive(Debug,PartialEq,Eq)]
    pub enum ReceiptRecovery { Original, Recovered, Completed }
    /// Trusted directory and externally authenticated predecessor and successor pins required.
    pub fn recover_receipts(root:&std::path::Path,fixture:Hash,witness:ed25519_dalek::VerifyingKey,before:Hash,after:Hash)->std::io::Result<ReceiptRecovery>{
        use std::{fs,io::{self,Read}};
        use fs2::FileExt;
        let invalid=||io::Error::new(io::ErrorKind::InvalidData,"receipt recovery denied");
        let read=|p:&std::path::Path|->io::Result<Vec<u8>>{
            let mut b=Vec::new();fs::File::open(p)?.take((RANGES*RECEIPT_WIDTH+1) as u64).read_to_end(&mut b)?;Ok(b)
        };
        let lock=fs::OpenOptions::new().read(true).write(true).create(true).open(root.join("qualification.lock"))?;
        lock.lock_exclusive()?;
        if before==after{return Err(invalid())}
        let original=root.join("qualification.bin");let pending=root.join("qualification.pending");
        let bytes=read(&original)?;
        let staged=match fs::symlink_metadata(&pending){
            Ok(m) if m.file_type().is_file()=>Some(read(&pending)?),
            Ok(_)=>return Err(invalid()),
            Err(e) if e.kind()==io::ErrorKind::NotFound=>None,
            Err(e)=>return Err(e),
        };
        if replay_receipts(fixture,witness,&bytes,before).is_ok(){
            let candidate=match staged{None=>return Ok(ReceiptRecovery::Original),Some(b)=>b};
            if candidate.len()!=bytes.len()+RECEIPT_WIDTH || !candidate.starts_with(&bytes){return Err(invalid())}
            replay_receipts(fixture,witness,&candidate,after).map_err(|_|invalid())?;
            fs::File::open(&pending)?.sync_all()?;
            fs::rename(&pending,&original)?;fs::File::open(root)?.sync_all()?;
            if read(&original)?!=candidate{return Err(invalid())}
            return Ok(ReceiptRecovery::Recovered)
        }
        if staged.is_some() || bytes.len()<RECEIPT_WIDTH{return Err(invalid())}
        replay_receipts(fixture,witness,&bytes,after).map_err(|_|invalid())?;
        replay_receipts(fixture,witness,&bytes[..bytes.len()-RECEIPT_WIDTH],before).map_err(|_|invalid())?;
        fs::File::open(root)?.sync_all()?;
        Ok(ReceiptRecovery::Completed)
    }
    #[cfg(test)]
    mod tests {
        use super::*;
        // Synthetic writer stages, actual process termination and production recovery.
        fn process_receipt_fixture()->(Hash,ed25519_dalek::VerifyingKey,Hash,Hash,Vec<u8>){
            use ed25519_dalek::{Signer,SigningKey};
            let key=SigningKey::from_bytes(&[23;32]);let fixture=hash(b"RSI-023 fixture");
            let mut reg=SignedRegistry::new(fixture,key.verifying_key()).unwrap();let before=reg.tip();
            let r=ExecutionReceipt{range:0,denied:CASES as u64,accepted:0,predecessor:before,outcomes:hash(b"outcomes"),run:hash(b"run")};
            let sig=key.sign(&reg.message(&r)).to_bytes();let after=reg.admit(&r,sig).unwrap();
            (fixture,key.verifying_key(),before,after,encode_receipt(&r,sig).to_vec())
        }
        #[test] fn receipt_process_child(){
            use std::{fs,io::Write};
            use fs2::FileExt;
            let root=match std::env::var_os("RSI023_ROOT"){Some(x)=>std::path::PathBuf::from(x),None=>return};
            let mode=std::env::var("RSI023_MODE").unwrap();
            let (fixture,key,before,after,bytes)=process_receipt_fixture();
            let p=root.join("qualification.bin");let q=root.join("qualification.pending");
            if mode=="recover"{
                let result=match recover_receipts(&root,fixture,key,before,after){
                    Ok(ReceiptRecovery::Original)=>"original",Ok(ReceiptRecovery::Recovered)=>"recovered",
                    Ok(ReceiptRecovery::Completed)=>"completed",Err(_)=>"hold",
                };
                fs::write(root.join("result"),result).unwrap();return;
            }
            if mode.starts_with("prod-"){
                let r=ExecutionReceipt{range:0,denied:CASES as u64,accepted:0,predecessor:before,outcomes:hash(b"outcomes"),run:hash(b"run")};
                let sig:[u8;64]=bytes[120..184].try_into().unwrap();
                append_receipt(&root,fixture,key,before,&r,sig).unwrap();
                panic!("production interruption boundary not reached");
            }
            let stage:usize=mode.parse().unwrap();
            let lock=fs::OpenOptions::new().read(true).write(true).create(true).open(root.join("qualification.lock")).unwrap();
            lock.lock_exclusive().unwrap();
            if stage>=1{
                let mut file=fs::OpenOptions::new().write(true).create_new(true).open(&q).unwrap();
                file.write_all(if stage==1{&bytes[..92]}else{&bytes}).unwrap();file.sync_all().unwrap();
            }
            if stage>=3{fs::rename(&q,&p).unwrap();}
            if stage>=4{fs::File::open(&root).unwrap().sync_all().unwrap();}
            if stage>=5{assert_eq!(fs::read(&p).unwrap(),bytes);}
            fs::write(root.join("ready"),b"ready").unwrap();
            loop{std::thread::sleep(std::time::Duration::from_millis(20));}
        }
        #[test] fn receipt_process_interruption(){
            use std::{fs,process::{Command,Stdio},time::{Instant,Duration}};
            let (_,_,_,_,bytes)=process_receipt_fixture();
            for stage in 0..6{
                let root=std::env::temp_dir().join(format!("rsi023-{}-{}-{}",std::process::id(),stage,std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
                fs::create_dir(&root).unwrap();let p=root.join("qualification.bin");let q=root.join("qualification.pending");fs::write(&p,[]).unwrap();
                let spawn=|mode:&str|Command::new(std::env::current_exe().unwrap()).args(["--exact","rsi::qualification_ranges::tests::receipt_process_child","--nocapture"]).env("RSI023_ROOT",&root).env("RSI023_MODE",mode).stdout(Stdio::null()).spawn().unwrap();
                let mut child=spawn(&stage.to_string());let deadline=Instant::now()+Duration::from_secs(30);
                while !root.join("ready").exists() && Instant::now()<deadline{
                    if child.try_wait().unwrap().is_some(){break}
                    std::thread::sleep(Duration::from_millis(5));
                }
                let ready=root.join("ready").exists();let killed=child.kill().is_ok();let status=child.wait().unwrap();
                assert!(ready && killed && !status.success());
                let mut recovery=spawn("recover");let deadline=Instant::now()+Duration::from_secs(30);
                let success=loop{
                    if let Some(status)=recovery.try_wait().unwrap(){break status.success()}
                    if Instant::now()>=deadline{let _=recovery.kill();let _=recovery.wait();break false}
                    std::thread::sleep(Duration::from_millis(5));
                };
                assert!(success);
                let expected=["original","hold","recovered","completed","completed","completed"][stage];
                assert_eq!(fs::read_to_string(root.join("result")).unwrap(),expected);
                if stage<2{assert!(fs::read(&p).unwrap().is_empty());}else{assert_eq!(fs::read(&p).unwrap(),bytes);}
                if stage==1{assert_eq!(fs::read(&q).unwrap(),bytes[..92]);}else{assert!(!q.exists());}
                fs::remove_dir_all(root).unwrap();
            }
        }
        #[test] fn concurrent_receipt_child(){
            use std::{fs,time::{Instant,Duration}};
            use ed25519_dalek::{Signer,SigningKey};
            let root=match std::env::var_os("RSI025_ROOT"){Some(x)=>std::path::PathBuf::from(x),None=>return};
            let role=std::env::var("RSI025_ROLE").unwrap();
            let (fixture,key,before,after,_)=process_receipt_fixture();
            let signing=SigningKey::from_bytes(&[23;32]);
            let r=ExecutionReceipt{range:0,denied:CASES as u64,accepted:0,predecessor:before,outcomes:if role=="competitor"{hash(b"competing outcomes")}else{hash(b"outcomes")},run:hash(b"run")};
            let reg=SignedRegistry::new(fixture,key).unwrap();
            let sig=signing.sign(&reg.message(&r)).to_bytes();
            fs::write(root.join(format!("ready-{}",role)),b"ready").unwrap();
            let deadline=Instant::now()+Duration::from_secs(30);
            while !root.join("go").exists(){assert!(Instant::now()<deadline);std::thread::sleep(Duration::from_millis(5));}
            let result=if role=="recovery"{
                match recover_receipts(&root,fixture,signing.verifying_key(),before,after){
                    Ok(ReceiptRecovery::Original)=>"original",Ok(ReceiptRecovery::Completed)=>"completed",
                    Ok(ReceiptRecovery::Recovered)=>"recovered",Err(_)=>"hold",
                }
            }else{
                if append_receipt(&root,fixture,signing.verifying_key(),before,&r,sig).is_ok(){"accepted"}else{"denied"}
            };
            fs::write(root.join(format!("result-{}",role)),result).unwrap();
        }
        #[test] fn concurrent_receipt_admission(){
            use std::{fs,process::{Command,Stdio},time::{Instant,Duration}};
            use ed25519_dalek::{Signer,SigningKey};
            let (fixture,key,before,after,original)=process_receipt_fixture();
            let signing=SigningKey::from_bytes(&[23;32]);
            let mut reg=SignedRegistry::new(fixture,key).unwrap();
            let other=ExecutionReceipt{range:0,denied:CASES as u64,accepted:0,predecessor:before,outcomes:hash(b"competing outcomes"),run:hash(b"run")};
            let sig=signing.sign(&reg.message(&other)).to_bytes();let other_tip=reg.admit(&other,sig).unwrap();let alternative=encode_receipt(&other,sig);
            for round in 0..16{
                let root=std::env::temp_dir().join(format!("rsi025-{}-{}-{}",std::process::id(),round,std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
                fs::create_dir(&root).unwrap();let p=root.join("qualification.bin");fs::write(&p,[]).unwrap();
                let roles=["writer","recovery","competitor"];let mut children=Vec::new();
                for role in roles{
                    children.push(Command::new(std::env::current_exe().unwrap()).args(["--exact","rsi::qualification_ranges::tests::concurrent_receipt_child","--nocapture"]).env("RSI025_ROOT",&root).env("RSI025_ROLE",role).stdout(Stdio::null()).spawn().unwrap());
                }
                let deadline=Instant::now()+Duration::from_secs(30);
                while !roles.iter().all(|r|root.join(format!("ready-{}",r)).exists()) && Instant::now()<deadline{std::thread::sleep(Duration::from_millis(5));}
                let ready=roles.iter().all(|r|root.join(format!("ready-{}",r)).exists());fs::write(root.join("go"),b"go").unwrap();
                let deadline=Instant::now()+Duration::from_secs(30);let mut ok=ready;
                for child in &mut children{
                    loop{
                        if let Some(status)=child.try_wait().unwrap(){ok &= status.success();break}
                        if Instant::now()>=deadline{let _=child.kill();let _=child.wait();ok=false;break}
                        std::thread::sleep(Duration::from_millis(5));
                    }
                }
                assert!(ok);
                let writer=fs::read_to_string(root.join("result-writer")).unwrap();let competitor=fs::read_to_string(root.join("result-competitor")).unwrap();
                let recovery=fs::read_to_string(root.join("result-recovery")).unwrap();
                let retained=fs::read(&p).unwrap();
                let pin=if writer=="accepted"{assert_eq!(competitor,"denied");assert_eq!(retained,original);assert!(recovery=="original"||recovery=="completed");after}else{
                    assert_eq!(writer,"denied");assert_eq!(competitor,"accepted");assert_eq!(retained,alternative);assert!(recovery=="original"||recovery=="hold");other_tip
                };
                assert_eq!(replay_receipts(fixture,signing.verifying_key(),&retained,pin).unwrap().covered(),CASES);
                assert!(!root.join("qualification.pending").exists());fs::remove_dir_all(root).unwrap();
            }
        }
        #[test] fn triple_rehashed_reflection_first_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. First range: first == 0.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=0usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,400065);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-031 triple range 0 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_second_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Second range: first == 1.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=1usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,399171);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-032 triple range 1 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_third_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Third range: first == 2.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=2usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,398278);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-033 triple range 2 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_fourth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Fourth range: first == 3.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=3usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,397386);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-034 triple range 3 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_fifth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Fifth range: first == 4.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=4usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,396495);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-035 triple range 4 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_sixth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Sixth range: first == 5.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=5usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,395605);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-036 triple range 5 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_seventh_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Seventh range: first == 6.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=6usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,394716);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-037 triple range 6 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_eighth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Eighth range: first == 7.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=7usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,393828);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-038 triple range 7 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_ninth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Ninth range: first == 8.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=8usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,392941);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-039 triple range 8 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_tenth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Tenth range: first == 9.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=9usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,392055);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-040 triple range 9 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_eleventh_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Eleventh range: first == 10.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=10usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,391170);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-041 triple range 10 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_twelfth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Twelfth range: first == 11.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=11usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,390286);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-042 triple range 11 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_thirteenth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Thirteenth range: first == 12.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=12usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,389403);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-043 triple range 12 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_fourteenth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Fourteenth range: first == 13.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=13usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,388521);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-044 triple range 13 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_fifteenth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Fifteenth range: first == 14.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=14usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,387640);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-045 triple range 14 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_sixteenth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Sixteenth range: first == 15.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=15usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,386760);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-046 triple range 15 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_seventeenth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Seventeenth range: first == 16.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=16usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,385881);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-047 triple range 16 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_eighteenth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Eighteenth range: first == 17.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=17usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,385003);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-048 triple range 17 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_nineteenth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Nineteenth range: first == 18.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=18usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,384126);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-049 triple range 18 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_twentieth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Twentieth range: first == 19.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=19usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,383250);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-050 triple range 19 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_twenty_first_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Twenty-first range: first == 20.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=20usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,382375);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-051 triple range 20 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_twenty_second_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Twenty-second range: first == 21.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=21usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,381501);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-052 triple range 21 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_twenty_third_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Twenty-third range: first == 22.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=22usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,380628);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-053 triple range 22 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_twenty_fourth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Twenty-fourth range: first == 23.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=23usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,379756);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-054 triple range 23 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_twenty_fifth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Twenty-fifth range: first == 24.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=24usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,378885);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-055 triple range 24 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_twenty_sixth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Twenty-sixth range: first == 25.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=25usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,378015);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-056 triple range 25 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_twenty_seventh_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Twenty-seventh range: first == 26.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=26usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,377146);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-057 triple range 26 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_twenty_eighth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Twenty-eighth range: first == 27.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=27usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,376278);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-058 triple range 27 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_twenty_ninth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Twenty-ninth range: first == 28.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=28usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,375411);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-059 triple range 28 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_thirtieth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Thirtieth range: first == 29.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=29usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,374545);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-060 triple range 29 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_thirty_first_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Thirty-first range: first == 30.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=30usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,373680);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-061 triple range 30 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_thirty_second_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Thirty-second range: first == 31.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=31usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,372816);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-062 triple range 31 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_thirty_third_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Thirty-third range: first == 32.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=32usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,371953);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-063 triple range 32 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_thirty_fourth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Thirty-fourth range: first == 33.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=33usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,371091);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-064 triple range 33 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_thirty_fifth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Thirty-fifth range: first == 34.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=34usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,370230);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-065 triple range 34 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_thirty_sixth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Thirty-sixth range: first == 35.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=35usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,369370);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-066 triple range 35 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_thirty_seventh_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Thirty-seventh range: first == 36.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=36usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,368511);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-067 triple range 36 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_thirty_eighth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Thirty-eighth range: first == 37.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=37usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,367653);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-068 triple range 37 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_thirty_ninth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Thirty-ninth range: first == 38.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=38usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,366796);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-069 triple range 38 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_fortieth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Fortieth range: first == 39.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=39usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,365940);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-070 triple range 39 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_forty_first_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Forty-first range: first == 40.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=40usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,365085);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-071 triple range 40 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_forty_second_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Forty-second range: first == 41.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=41usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,364231);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-072 triple range 41 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_forty_third_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Forty-third range: first == 42.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=42usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,363378);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-073 triple range 42 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_forty_fourth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Forty-fourth range: first == 43.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=43usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,362526);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-074 triple range 43 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_forty_fifth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Forty-fifth range: first == 44.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=44usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,361675);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-075 triple range 44 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_forty_sixth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Forty-sixth range: first == 45.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=45usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,360825);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-076 triple range 45 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_forty_seventh_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Forty-seventh range: first == 46.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=46usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,359976);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-077 triple range 46 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_forty_eighth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Forty-eighth range: first == 47.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=47usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,359128);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-078 triple range 47 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_forty_ninth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Forty-ninth range: first == 48.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=48usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,358281);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-079 triple range 48 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_fiftieth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Fiftieth range: first == 49.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=49usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,357435);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-080 triple range 49 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_fifty_first_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Fifty-first range: first == 50.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=50usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,356590);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-081 triple range 50 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_fifty_second_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Fifty-second range: first == 51.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=51usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,355746);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-082 triple range 51 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_fifty_third_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Fifty-third range: first == 52.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=52usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,354903);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-083 triple range 52 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_fifty_fourth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Fifty-fourth range: first == 53.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=53usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,354061);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-084 triple range 53 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_fifty_fifth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Fifty-fifth range: first == 54.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=54usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,353220);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-085 triple range 54 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_fifty_sixth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Fifty-sixth range: first == 55.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=55usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,352380);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-086 triple range 55 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_fifty_seventh_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Fifty-seventh range: first == 56.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=56usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,351541);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-087 triple range 56 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_fifty_eighth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Fifty-eighth range: first == 57.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=57usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,350703);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-088 triple range 57 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_fifty_ninth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Fifty-ninth range: first == 58.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=58usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,349866);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-089 triple range 58 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_sixtieth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Sixtieth range: first == 59.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=59usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,349030);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-090 triple range 59 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_sixty_first_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Sixty-first range: first == 60.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=60usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,348195);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-091 triple range 60 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_sixty_second_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Sixty-second range: first == 61.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=61usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,347361);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-092 triple range 61 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_sixty_third_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Sixty-third range: first == 62.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=62usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,346528);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-093 triple range 62 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_sixty_fourth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Sixty-fourth range: first == 63.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=63usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,345696);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-094 triple range 63 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_sixty_fifth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Sixty-fifth range: first == 64.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=64usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,344865);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-095 triple range 64 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_sixty_sixth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Sixty-sixth range: first == 65.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=65usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,344035);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-096 triple range 65 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_sixty_seventh_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Sixty-seventh range: first == 66.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=66usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,343206);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-097 triple range 66 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_sixty_eighth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Sixty-eighth range: first == 67.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=67usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,342378);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-098 triple range 67 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_sixty_ninth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Sixty-ninth range: first == 68.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=68usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,341551);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-099 triple range 68 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_seventieth_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Seventieth range: first == 69.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=69usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,340725);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-100 triple range 69 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_seventy_first_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Seventy-first range: first == 70.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=70usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,339900);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-101 triple range 70 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_seventy_second_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Seventy-second range: first == 71.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=71usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,339076);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-102 triple range 71 denials: {}",denied);
        }
        #[test] fn triple_rehashed_reflection_seventy_third_range(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            // Partition by smallest bit ordinal. Seventy-third range: first == 72.
            // Subsequent ranges have C(895-first,2) cases.
            let mut total=0usize;
            for first in 0..894usize{
                let n=895-first;total+=n*(n-1)/2;
            }
            assert_eq!(total,119486080);
            let mut denied=0usize;
            let first=72usize;
            for second in first+1..895usize{
                for third in second+1..896usize{
                    let mut forged=original;
                    for bit in [first,second,third]{forged[bit/8]^=1u8<<(bit%8);}
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((triple denial failed: bits {} {} {}))]]}}}}",first,second,third);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {} {}))]]}}}}",first,second,third);
                    denied+=1;
                }
            }
            assert_eq!(denied,338253);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-103 triple range 72 denials: {}",denied);
        }
        #[test] fn paired_rehashed_reflection(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            let mut denied=0usize;
            for first in 0..896usize{
                for second in first+1..896{
                    let mut forged=original;
                    forged[first/8]^=1u8<<(first%8);
                    forged[second/8]^=1u8<<(second%8);
                    let mut domain=b"RSI-027/observation/v1".to_vec();
                    domain.extend_from_slice(&forged[..112]);
                    forged[112..].copy_from_slice(&hash(&domain));
                    assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale),"{{{{[[((reflection denial failed: bits {} {}))]]}}}}",first,second);
                    assert_eq!(brace_observation(&reg),original,"{{{{[[((original reflection changed: bits {} {}))]]}}}}",first,second);
                    denied+=1;
                }
            }
            assert_eq!(denied,400960);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            println!("RSI-030 paired rehashed reflection denials: {}",denied);
        }
        #[test] fn exhaustive_rehashed_reflection(){
            let (fixture,key,_,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            let mut denied=0usize;
            for bit in 0..112*8{
                let mut forged=original;
                forged[bit/8]^=1u8<<(bit%8);
                let mut domain=b"RSI-027/observation/v1".to_vec();
                domain.extend_from_slice(&forged[..112]);
                forged[112..].copy_from_slice(&hash(&domain));
                assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale));
                assert_eq!(brace_observation(&reg),original);
                denied+=1;
            }
            assert_eq!(denied,896);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
        }
        #[test] fn brace_reflection_authentication(){
            let (fixture,key,before,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            for bit in 0..BRACE_WIDTH*8{
                let mut bad=original;bad[bit/8]^=1u8<<(bit%8);
                assert!(verify_brace_observation(&reg,&bad).is_err());
            }
            for offset in [0usize,32,64,72,80,88,96,104]{
                let mut forged=original;forged[offset]^=1;
                let mut domain=b"RSI-027/observation/v1".to_vec();domain.extend_from_slice(&forged[..112]);
                forged[112..].copy_from_slice(&hash(&domain));
                assert_eq!(verify_brace_observation(&reg,&forged),Err(Denial::Stale));
            }
            for len in 0..BRACE_WIDTH{
                assert_eq!(verify_brace_observation(&reg,&original[..len]),Err(Denial::Bounds));
            }
            let mut extra=original.to_vec();extra.push(0);
            assert_eq!(verify_brace_observation(&reg,&extra),Err(Denial::Bounds));
            let empty=SignedRegistry::new(fixture,reg.witness).unwrap();
            assert_eq!(empty.tip(),before);
            assert_eq!(verify_brace_observation(&empty,&original),Err(Denial::Stale));
            assert_eq!(verify_brace_observation(&reg,&original).unwrap(),original);
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
        }
        #[test] fn brace_observation_conservation(){
            let (fixture,key,before,after,bytes)=process_receipt_fixture();
            let reg=replay_receipts(fixture,key,&bytes,after).unwrap();
            let original=brace_observation(&reg);
            for _ in 0..360{
                let observed=brace_observation(&reg);
                assert_eq!(observed,original);
                assert_eq!(&observed[..32],&reg.inner.manifest);
                assert_eq!(&observed[32..64],&after);
                assert_eq!(&observed[64..72],&1u64.to_be_bytes());
                assert_eq!(&observed[72..80],&1u64.to_be_bytes());
                assert_eq!(&observed[80..96],&[0u8;16]);
                assert_eq!(&observed[96..104],&1u64.to_be_bytes());
                assert_eq!(&observed[104..112],&(CASES as u64).to_be_bytes());
                let mut domain=b"RSI-027/observation/v1".to_vec();domain.extend_from_slice(&observed[..112]);
                assert_eq!(&observed[112..],&hash(&domain));
            }
            assert_eq!(reg.tip(),after);assert_eq!(reg.covered(),CASES);
            let empty=SignedRegistry::new(fixture,reg.witness).unwrap();
            assert_eq!(empty.tip(),before);assert_ne!(brace_observation(&empty),original);
        }
        #[test] fn ordered_receipt_admission(){
            use std::{fs,process::{Command,Stdio},time::{Instant,Duration}};
            use ed25519_dalek::{Signer,SigningKey};
            let (fixture,key,before,after,original)=process_receipt_fixture();
            let signing=SigningKey::from_bytes(&[23;32]);
            let mut reg=SignedRegistry::new(fixture,key).unwrap();
            let other=ExecutionReceipt{range:0,denied:CASES as u64,accepted:0,predecessor:before,outcomes:hash(b"competing outcomes"),run:hash(b"run")};
            let sig=signing.sign(&reg.message(&other)).to_bytes();let other_tip=reg.admit(&other,sig).unwrap();let alternative=encode_receipt(&other,sig);
            let orders=[["writer","recovery","competitor"],["writer","competitor","recovery"],["recovery","writer","competitor"],["recovery","competitor","writer"],["competitor","writer","recovery"],["competitor","recovery","writer"]];
            for round in 0..96{
                let root=std::env::temp_dir().join(format!("rsi026-{}-{}-{}",std::process::id(),round,std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
                fs::create_dir(&root).unwrap();let p=root.join("qualification.bin");fs::write(&p,[]).unwrap();
                let order=orders[round/16];
                fs::write(root.join("go"),b"go").unwrap();
                for role in order{
                    let mut child=Command::new(std::env::current_exe().unwrap()).args(["--exact","rsi::qualification_ranges::tests::concurrent_receipt_child","--nocapture"]).env("RSI025_ROOT",&root).env("RSI025_ROLE",role).stdout(Stdio::null()).spawn().unwrap();
                    let deadline=Instant::now()+Duration::from_secs(30);
                    let ok=loop{
                        if let Some(status)=child.try_wait().unwrap(){break status.success()}
                        if Instant::now()>=deadline{let _=child.kill();let _=child.wait();break false}
                        std::thread::sleep(Duration::from_millis(5));
                    };
                    assert!(ok);
                    assert!(root.join(format!("ready-{}",role)).exists());
                }
                let writer=fs::read_to_string(root.join("result-writer")).unwrap();let competitor=fs::read_to_string(root.join("result-competitor")).unwrap();
                let recovery=fs::read_to_string(root.join("result-recovery")).unwrap();
                let winner=order.iter().find(|r|**r!="recovery").unwrap();
                assert_eq!(writer,if *winner=="writer"{"accepted"}else{"denied"});
                assert_eq!(competitor,if *winner=="competitor"{"accepted"}else{"denied"});
                assert_eq!(recovery,if order[0]=="recovery"{"original"}else if *winner=="writer"{"completed"}else{"hold"});
                let retained=fs::read(&p).unwrap();
                let pin=if writer=="accepted"{assert_eq!(competitor,"denied");assert_eq!(retained,original);assert!(recovery=="original"||recovery=="completed");after}else{
                    assert_eq!(writer,"denied");assert_eq!(competitor,"accepted");assert_eq!(retained,alternative);assert!(recovery=="original"||recovery=="hold");other_tip
                };
                assert_eq!(replay_receipts(fixture,signing.verifying_key(),&retained,pin).unwrap().covered(),CASES);
                assert!(!root.join("qualification.pending").exists());fs::remove_dir_all(root).unwrap();
            }
        }
        #[test] fn production_receipt_interruption(){
            use std::{fs,process::{Command,Stdio},time::{Instant,Duration}};
            let (_,_,_,_,bytes)=process_receipt_fixture();
            for stage in 0..6{
                let root=std::env::temp_dir().join(format!("rsi024-{}-{}-{}",std::process::id(),stage,std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
                fs::create_dir(&root).unwrap();let p=root.join("qualification.bin");let q=root.join("qualification.pending");fs::write(&p,[]).unwrap();
                let spawn=|mode:&str|Command::new(std::env::current_exe().unwrap()).args(["--exact","rsi::qualification_ranges::tests::receipt_process_child","--nocapture"]).env("RSI023_ROOT",&root).env("RSI023_MODE",mode).stdout(Stdio::null()).spawn().unwrap();
                let mut child=spawn(&format!("prod-{}",stage));let deadline=Instant::now()+Duration::from_secs(30);
                while !root.join("ready").exists() && Instant::now()<deadline{
                    if child.try_wait().unwrap().is_some(){break}
                    std::thread::sleep(Duration::from_millis(5));
                }
                let ready=root.join("ready").exists();let killed=child.kill().is_ok();let status=child.wait().unwrap();
                assert!(ready && killed && !status.success());
                let mut recovery=spawn("recover");let deadline=Instant::now()+Duration::from_secs(30);
                let success=loop{
                    if let Some(status)=recovery.try_wait().unwrap(){break status.success()}
                    if Instant::now()>=deadline{let _=recovery.kill();let _=recovery.wait();break false}
                    std::thread::sleep(Duration::from_millis(5));
                };
                assert!(success);
                let expected=["original","hold","recovered","completed","completed","completed"][stage];
                assert_eq!(fs::read_to_string(root.join("result")).unwrap(),expected);
                if stage<2{assert!(fs::read(&p).unwrap().is_empty());}else{assert_eq!(fs::read(&p).unwrap(),bytes);}
                if stage==1{assert!(fs::read(&q).unwrap().is_empty());}else{assert!(!q.exists());}
                fs::remove_dir_all(root).unwrap();
            }
        }
        #[test] fn authenticated_pending_receipt_recovery(){
            use ed25519_dalek::{Signer,SigningKey};
            use std::fs;
            let key=SigningKey::from_bytes(&[22;32]);let fixture=hash(b"RSI-022 fixture");
            let mut reg=SignedRegistry::new(fixture,key.verifying_key()).unwrap();
            let mut bytes=Vec::new();
            for range in 0..2u64{
                let r=ExecutionReceipt{range,denied:CASES as u64,accepted:0,predecessor:reg.tip(),outcomes:hash(&range.to_be_bytes()),run:hash(b"synthetic run")};
                let sig=key.sign(&reg.message(&r)).to_bytes();reg.admit(&r,sig).unwrap();bytes.extend(encode_receipt(&r,sig));
            }
            let before=reg.tip();let original=bytes.clone();
            let r=ExecutionReceipt{range:2,denied:CASES as u64,accepted:0,predecessor:before,outcomes:hash(b"next"),run:hash(b"run")};
            let sig=key.sign(&reg.message(&r)).to_bytes();let after=reg.admit(&r,sig).unwrap();bytes.extend(encode_receipt(&r,sig));
            let root=std::env::temp_dir().join(format!("rsi022-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
            fs::create_dir(&root).unwrap();let p=root.join("qualification.bin");let q=root.join("qualification.pending");
            fs::write(&p,&original).unwrap();
            let recover=||recover_receipts(&root,fixture,key.verifying_key(),before,after);
            assert_eq!(recover().unwrap(),ReceiptRecovery::Original);
            for length in 0..bytes.len(){
                fs::write(&q,&bytes[..length]).unwrap();assert!(recover().is_err());
                assert_eq!(fs::read(&p).unwrap(),original);assert_eq!(fs::read(&q).unwrap(),bytes[..length]);
            }
            let mut bad=bytes.clone();bad[0]^=1;fs::write(&q,&bad).unwrap();
            assert!(recover().is_err());assert_eq!(fs::read(&p).unwrap(),original);
            fs::write(&q,&bytes).unwrap();
            assert!(recover_receipts(&root,fixture,key.verifying_key(),before,[0;32]).is_err());
            assert_eq!(fs::read(&q).unwrap(),bytes);assert_eq!(fs::read(&p).unwrap(),original);
            assert_eq!(recover().unwrap(),ReceiptRecovery::Recovered);assert!(!q.exists());assert_eq!(fs::read(&p).unwrap(),bytes);
            assert_eq!(recover().unwrap(),ReceiptRecovery::Completed);
            assert!(append_receipt(&root,fixture,key.verifying_key(),after,&r,sig).is_err());
            fs::write(&q,&bytes).unwrap();assert!(recover().is_err());assert_eq!(fs::read(&p).unwrap(),bytes);assert_eq!(fs::read(&q).unwrap(),bytes);
            fs::remove_dir_all(root).unwrap();
        }
        #[test] fn atomic_receipt_admission(){
            use ed25519_dalek::{Signer,SigningKey};
            use std::fs;
            let key=SigningKey::from_bytes(&[21;32]);let fixture=hash(b"RSI-021 fixture");
            let root=std::env::temp_dir().join(format!("rsi021-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
            fs::create_dir(&root).unwrap();let original=root.join("qualification.bin");
            fs::write(&original,[]).unwrap();
            let mut reg=SignedRegistry::new(fixture,key.verifying_key()).unwrap();
            let genesis=reg.tip();let mut bytes=Vec::new();
            for range in 0..3u64{
                let pin=reg.tip();
                let r=ExecutionReceipt{range,denied:CASES as u64,accepted:0,predecessor:pin,outcomes:hash(&range.to_be_bytes()),run:hash(b"synthetic run")};
                let sig=key.sign(&reg.message(&r)).to_bytes();
                let next=reg.admit(&r,sig).unwrap();
                assert_eq!(append_receipt(&root,fixture,key.verifying_key(),pin,&r,sig).unwrap(),next);
                bytes.extend(encode_receipt(&r,sig));assert_eq!(fs::read(&original).unwrap(),bytes);
                assert!(append_receipt(&root,fixture,key.verifying_key(),next,&r,sig).is_err());
                assert_eq!(fs::read(&original).unwrap(),bytes);
            }
            let r=ExecutionReceipt{range:3,denied:CASES as u64,accepted:0,predecessor:reg.tip(),outcomes:hash(b"next"),run:hash(b"run")};
            let sig=key.sign(&reg.message(&r)).to_bytes();let pin=reg.tip();
            let mut bad=sig;bad[0]^=1;
            assert!(append_receipt(&root,fixture,key.verifying_key(),pin,&r,bad).is_err());
            assert!(append_receipt(&root,fixture,key.verifying_key(),genesis,&r,sig).is_err());
            fs::write(root.join("qualification.pending"),b"partial").unwrap();
            assert!(append_receipt(&root,fixture,key.verifying_key(),pin,&r,sig).is_err());
            assert_eq!(fs::read(root.join("qualification.pending")).unwrap(),b"partial");
            assert_eq!(fs::read(&original).unwrap(),bytes);
            assert_eq!(replay_receipts(fixture,key.verifying_key(),&bytes,pin).unwrap().covered(),3*CASES);
            fs::remove_dir_all(root).unwrap();
        }
        #[test] fn persistent_receipt_reconstruction(){
            use ed25519_dalek::{Signer,SigningKey};
            let key=SigningKey::from_bytes(&[20;32]);let fixture=hash(b"RSI-020 fixture");
            let mut reg=SignedRegistry::new(fixture,key.verifying_key()).unwrap();
            let genesis=reg.tip();let mut bytes=Vec::new();
            let mut last=None;
            for range in 0..3u64{
                let r=ExecutionReceipt{range,denied:CASES as u64,accepted:0,predecessor:reg.tip(),outcomes:hash(&range.to_be_bytes()),run:hash(b"synthetic run")};
                let sig=key.sign(&reg.message(&r)).to_bytes();
                reg.admit(&r,sig).unwrap();bytes.extend(encode_receipt(&r,sig));last=Some((r,sig));
            }
            let pin=reg.tip();let root=std::env::temp_dir().join(format!("rsi020-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
            let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(&root).unwrap();
            use std::io::Write;
            file.write_all(&bytes).unwrap();file.sync_all().unwrap();drop(file);drop(reg);
            let retained=std::fs::read(&root).unwrap();assert_eq!(retained,bytes);
            let mut restored=replay_receipts(fixture,key.verifying_key(),&retained,pin).unwrap();
            assert_eq!(restored.covered(),3*CASES);assert_eq!(restored.tip(),pin);
            let (r,sig)=last.unwrap();assert_eq!(restored.admit(&r,sig),Err(Denial::Stale));
            assert_eq!(restored.tip(),pin);
            for length in 0..bytes.len(){
                assert!(replay_receipts(fixture,key.verifying_key(),&bytes[..length],pin).is_err());
            }
            for bit in 0..RECEIPT_WIDTH*8{
                let mut bad=bytes.clone();bad[bit/8]^=1u8<<(bit%8);
                assert!(replay_receipts(fixture,key.verifying_key(),&bad,pin).is_err());
            }
            assert!(replay_receipts(fixture,key.verifying_key(),&bytes,genesis).is_err());
            let mut duplicated=bytes.clone();duplicated.extend_from_slice(&bytes[0..RECEIPT_WIDTH]);
            assert!(replay_receipts(fixture,key.verifying_key(),&duplicated,pin).is_err());
            assert_eq!(std::fs::read(&root).unwrap(),bytes);std::fs::remove_file(root).unwrap();
        }
        #[test] fn signed_receipt_accounting(){
            use ed25519_dalek::{Signer,SigningKey};
            let key=SigningKey::from_bytes(&[17;32]);let fixture=hash(b"fixture");
            let mut reg=SignedRegistry::new(fixture,key.verifying_key()).unwrap();
            let r=ExecutionReceipt{range:0,denied:CASES as u64,accepted:0,predecessor:reg.tip(),outcomes:hash(b"synthetic outcomes"),run:hash(b"synthetic run")};
            let m=reg.message(&r);let sig=key.sign(&m).to_bytes();let old=reg.tip();
            for bit in 0..512{
                let mut bad=sig;bad[bit/8]^=1u8<<(bit%8);
                assert_eq!(reg.admit(&r,bad),Err(Denial::Approval));assert_eq!(reg.tip(),old);assert_eq!(reg.covered(),0);
            }
            let mut altered=r.clone();altered.outcomes=hash(b"other outcomes");
            assert_eq!(reg.admit(&altered,sig),Err(Denial::Approval));
            altered=r.clone();altered.accepted=1;
            assert_eq!(reg.admit(&altered,key.sign(&reg.message(&altered)).to_bytes()),Err(Denial::Bounds));
            let mut other=SignedRegistry::new(hash(b"other fixture"),key.verifying_key()).unwrap();
            assert_eq!(other.admit(&r,sig),Err(Denial::Approval));
            let wrong=SigningKey::from_bytes(&[18;32]);
            assert_eq!(reg.admit(&r,wrong.sign(&m).to_bytes()),Err(Denial::Approval));
            reg.admit(&r,sig).unwrap();let tip=reg.tip();assert_eq!(reg.covered(),CASES);
            assert_eq!(reg.admit(&r,sig),Err(Denial::Stale));assert_eq!(reg.tip(),tip);
            assert_eq!(reg.covered(),CASES);
        }
        #[test] fn partition_and_accounting(){
            let mut r=Registry::new(hash(b"synthetic fixture"));
            let mut end=0;
            for i in 0..RANGES{
                let (a,b)=bounds(i).unwrap();assert_eq!(a,end);assert_eq!(b-a,CASES);end=b;
                let old=r.tip();let covered=r.covered();
                let evidence=hash(&(i as u64).to_be_bytes());
                assert_eq!(r.record(i,CASES-1,old,evidence),Err(Denial::Bounds));
                assert_eq!(r.record(i,CASES,old,[0;32]),Err(Denial::Bounds));
                assert_eq!(r.record(i+1,CASES,old,evidence).is_ok(),false);
                assert_eq!(r.tip(),old);assert_eq!(r.covered(),covered);
                r.record(i,CASES,old,evidence).unwrap();
                let tip=r.tip();assert_eq!(r.covered(),(i+1)*CASES);
                assert_eq!(r.record(i,CASES,old,evidence),Err(Denial::Stale));assert_eq!(r.tip(),tip);
            }
            assert_eq!(end,TOTAL);assert_eq!(r.covered(),3317760);
            assert_eq!(bounds(RANGES),None);
            assert!(r.record(RANGES,CASES,r.tip(),hash(b"extra")).is_err());
        }
    }
}
pub mod journal {
    use super::{*,signed::{Engine,SignedApproval}};
    use ed25519_dalek::VerifyingKey;
    use fs2::FileExt;
    use std::{fs::{self,File,OpenOptions},io::{self,Write},path::Path};
    pub const WIDTH:usize=308;
    pub const CAPACITY:usize=1024;
    fn invalid()->io::Error {io::Error::new(io::ErrorKind::InvalidData,"RSI journal evidence mismatch")}
    fn tier(v:u8)->io::Result<Tier>{match v{0=>Ok(Tier::I),1=>Ok(Tier::Id),2=>Ok(Tier::Sid),_=>Err(invalid())}}
    #[derive(Clone)]
    pub struct Enrollment {pub identity:Hash,pub other:Hash,pub instance:Hash,pub keys:[VerifyingKey;3]}
    impl Enrollment {
        fn engine(&self)->io::Result<Engine>{Engine::new(self.identity,self.other,self.instance,self.keys).map_err(|_|invalid())}
    }
    /// Construct a record against a reconstructed engine, not a live persistent state.
    pub fn record(e:&mut Engine,kind:u8,cells:[u8;9],mut a:[SignedApproval;2])->io::Result<[u8;WIDTH]>{
        a.sort_by_key(|x|x.tier as u8);
        let p=e.state().proposal(cells);
        if kind>1 || (kind==0 && cells!=e.state().cells){return Err(invalid())}
        let mut b=Vec::with_capacity(WIDTH);
        b.push(kind);b.extend(e.enrollment());b.extend(p.identity);b.extend(p.other);
        b.extend(p.tick.to_be_bytes());b.extend(p.predecessor);b.extend(cells);
        for x in &a {b.push(x.tier as u8);b.extend(x.signature);}
        let tip=if kind==0{e.observe(a)}else{e.admit(&p,a)}.map_err(|_|invalid())?;
        b.extend(tip);
        b.try_into().map_err(|_|invalid())
    }
    fn apply(e:&mut Engine,b:&[u8])->io::Result<()>{
        if b.len()!=WIDTH || b[146]>=b[211]{return Err(invalid())}
        let cells=b[137..146].try_into().map_err(|_|invalid())?;
        let a=[SignedApproval{tier:tier(b[146])?,signature:b[147..211].try_into().map_err(|_|invalid())?},
               SignedApproval{tier:tier(b[211])?,signature:b[212..276].try_into().map_err(|_|invalid())?}];
        let exact=record(e,b[0],cells,a)?;
        if exact.as_slice()!=b{return Err(invalid())} Ok(())
    }
    pub fn replay(enrollment:&Enrollment,bytes:&[u8],expected:Hash)->io::Result<Engine>{
        if bytes.len()%WIDTH!=0 || bytes.len()/WIDTH>CAPACITY{return Err(invalid())}
        let mut e=enrollment.engine()?;
        for b in bytes.chunks_exact(WIDTH){apply(&mut e,b)?;}
        if e.state().tip()!=expected{return Err(invalid())} Ok(e)
    }
    fn read_bounded(p:&Path)->io::Result<Vec<u8>>{
        use std::io::Read;
        let m=fs::symlink_metadata(p)?;
        if !m.is_file() || m.len()> (WIDTH*CAPACITY) as u64{return Err(invalid())}
        let mut b=Vec::new();File::open(p)?.take((WIDTH*CAPACITY+1) as u64).read_to_end(&mut b)?;
        if b.len()>WIDTH*CAPACITY{return Err(invalid())}Ok(b)
    }
    #[derive(Debug,PartialEq,Eq)]
    pub enum Recovery { Original, Recovered, Completed }
    /// Caller supplies independently authenticated predecessor and intended successor.
    /// Recovery never infers authority from pending bytes alone.
    pub fn recover(root:&Path,enrollment:&Enrollment,predecessor:Hash,successor:Hash)->io::Result<Recovery>{
        if predecessor==successor{return Err(invalid())}
        let lock=OpenOptions::new().create(true).read(true).write(true).open(root.join("rsi.lock"))?;
        lock.lock_exclusive()?;
        let p=root.join("rsi.bin");let q=root.join("rsi.pending");
        let old=read_bounded(&p)?;
        match fs::symlink_metadata(&q){
            Err(e) if e.kind()==io::ErrorKind::NotFound=>{
                if replay(enrollment,&old,predecessor).is_ok(){return Ok(Recovery::Original)}
                replay(enrollment,&old,successor)?;
                if old.len()<WIDTH{return Err(invalid())}
                replay(enrollment,&old[..old.len()-WIDTH],predecessor)?;
                File::open(&p)?.sync_all()?;File::open(root)?.sync_all()?;
                Ok(Recovery::Completed)
            }
            Err(e)=>Err(e),
            Ok(_)=>{
                replay(enrollment,&old,predecessor)?;
                let next=read_bounded(&q)?;
                if next.len()!=old.len()+WIDTH || !next.starts_with(&old){return Err(invalid())}
                replay(enrollment,&next,successor)?;
                File::open(&q)?.sync_all()?;fs::rename(&q,&p)?;File::open(root)?.sync_all()?;
                if read_bounded(&p)?!=next{return Err(invalid())}Ok(Recovery::Recovered)
            }
        }
    }
    /// Trusted directory, cooperating writers, externally retained expected tip.
    /// A successful local commit is not independent checkpoint publication.
    pub fn append(root:&Path,enrollment:&Enrollment,expected:Hash,kind:u8,cells:[u8;9],a:[SignedApproval;2])->io::Result<Hash>{
        let lock=OpenOptions::new().create(true).read(true).write(true).open(root.join("rsi.lock"))?;
        lock.lock_exclusive()?;
        let p=root.join("rsi.bin");let q=root.join("rsi.pending");
        match fs::symlink_metadata(&q){Err(e) if e.kind()==io::ErrorKind::NotFound=>{},_=>return Err(invalid())}
        let mut bytes=read_bounded(&p)?;
        let mut e=replay(enrollment,&bytes,expected)?;
        if bytes.len()/WIDTH>=CAPACITY{return Err(invalid())}
        bytes.extend(record(&mut e,kind,cells,a)?);
        let mut out=OpenOptions::new().write(true).create_new(true).open(&q)?;
        out.write_all(&bytes)?;out.sync_all()?;drop(out);
        fs::rename(&q,&p)?;File::open(root)?.sync_all()?;
        if read_bounded(&p)?!=bytes{return Err(invalid())}Ok(e.state().tip())
    }
    /// Read-only archive succession evidence; does not allocate storage or grant admission.
    pub fn succession_message(en:&Enrollment,archive:&[u8],tip:Hash,next:Hash)->io::Result<Vec<u8>>{
        if archive.len()!=WIDTH*CAPACITY || next==en.instance{return Err(invalid())}
        let e=replay(en,archive,tip)?;
        let mut m=b"RSI-012/archive-succession/v1".to_vec();
        m.extend(e.enrollment());m.extend(en.identity);m.extend(en.other);
        m.extend(en.instance);m.extend(next);m.extend(hash(archive));m.extend(tip);
        m.extend(e.state().tick().to_be_bytes());m.extend(e.state().cells);
        Ok(m)
    }
    /// All three enrolled regulators must approve the exact archive and next vessel.
    /// Returned commitment is evidence only; durable one-use consumption is external.
    pub fn verify_succession(en:&Enrollment,archive:&[u8],tip:Hash,next:Hash,signatures:[[u8;64];3])->io::Result<Hash>{
        let m=succession_message(en,archive,tip,next)?;
        verify_succession_signatures(en,m,signatures)
    }
    // Private helper: only the public verifier constructs the authenticated message.
    fn verify_succession_signatures(en:&Enrollment,mut m:Vec<u8>,signatures:[[u8;64];3])->io::Result<Hash>{
        for (k,s) in en.keys.iter().zip(signatures.iter()){
            k.verify_strict(&m,&ed25519_dalek::Signature::from_bytes(s)).map_err(|_|invalid())?;
        }
        for s in signatures{m.extend(s);}
        Ok(hash(&m))
    }
    #[cfg(test)]
    mod tests {
        use super::*;
        use ed25519_dalek::{Signer,SigningKey};
        fn fixture()->(Enrollment,[SigningKey;3]){
            let k=[1,2,3].map(|v|SigningKey::from_bytes(&[v;32]));
            (Enrollment{identity:hash(b"self"),other:hash(b"other"),instance:[8;32],keys:k.each_ref().map(|x|x.verifying_key())},k)
        }
        fn pair(e:&Engine,k:&[SigningKey;3],d:Hash)->[SignedApproval;2]{
            [Tier::Id,Tier::Sid].map(|tier|SignedApproval{tier,signature:k[tier as usize].sign(&signed::message(e.enrollment(),tier,d)).to_bytes()})
        }
        #[test] fn codec_and_mutation(){
            let (en,k)=fixture();let mut e=en.engine().unwrap();let cells=[1,0,0,0,0,0,0,0,0];
            let a=pair(&e,&k,e.state().proposal(cells).digest());
            let b=record(&mut e,1,cells,a).unwrap();let tip=e.state().tip();
            assert_eq!(b.len(),WIDTH);assert_eq!(replay(&en,&b,tip).unwrap().state(),e.state());
            for bit in 0..WIDTH*8 {let mut bad=b;bad[bit/8]^=1<<(bit%8);assert!(replay(&en,&bad,tip).is_err());}
            for n in 1..WIDTH {assert!(replay(&en,&b[..n],tip).is_err());}
        }
        #[test] fn recovery_boundaries(){
            let(en,k)=fixture();let mut e=en.engine().unwrap();let before=e.state().tip();
            let a=pair(&e,&k,e.state().observation_digest());let bytes=record(&mut e,0,[0;9],a).unwrap();let after=e.state().tip();
            let root=std::env::temp_dir().join(format!("rsi005-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
            fs::create_dir(&root).unwrap();let p=root.join("rsi.bin");let q=root.join("rsi.pending");fs::write(&p,[]).unwrap();
            assert_eq!(recover(&root,&en,before,after).unwrap(),Recovery::Original);
            for n in 0..WIDTH {fs::write(&q,&bytes[..n]).unwrap();assert!(recover(&root,&en,before,after).is_err());assert!(fs::read(&p).unwrap().is_empty());assert_eq!(fs::read(&q).unwrap(),bytes[..n]);}
            fs::write(&q,bytes).unwrap();assert!(recover(&root,&en,before,[0;32]).is_err());
            assert_eq!(recover(&root,&en,before,after).unwrap(),Recovery::Recovered);
            assert_eq!(fs::read(&p).unwrap(),bytes);assert!(!q.exists());
            assert_eq!(recover(&root,&en,before,after).unwrap(),Recovery::Completed);
            assert!(append(&root,&en,after,0,[0;9],a).is_err());
            fs::write(&q,bytes).unwrap();assert!(recover(&root,&en,before,after).is_err());
            assert_eq!(fs::read(&p).unwrap(),bytes);fs::remove_dir_all(root).unwrap();
        }

        // Test-only deterministic keys and synthetic interruption fixtures.
        fn process_fixture()->(Enrollment,Hash,Hash,[u8;WIDTH],[SignedApproval;2]){
            let(en,k)=fixture();let mut e=en.engine().unwrap();let before=e.state().tip();
            let a=pair(&e,&k,e.state().observation_digest());
            let bytes=record(&mut e,0,[0;9],a).unwrap();
            (en,before,e.state().tip(),bytes,a)
        }
        fn process_root(label:&str)->std::path::PathBuf{
            let p=std::env::temp_dir().join(format!("rsi006-{}-{}-{}",label,std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
            fs::create_dir(&p).unwrap();fs::write(p.join("rsi.bin"),[]).unwrap();p
        }
        fn child(root:&Path,mode:&str)->std::process::Command{
            let mut c=std::process::Command::new(std::env::current_exe().unwrap());
            c.args(["--exact","rsi::journal::tests::process_child","--nocapture"])
                .env("RSI006_ROOT",root).env("RSI006_MODE",mode)
                .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::inherit());c
        }
        #[test] fn process_child(){
            let Ok(root)=std::env::var("RSI006_ROOT") else{return};
            let root=Path::new(&root);let mode=std::env::var("RSI006_MODE").unwrap();
            let(en,before,after,bytes,a)=process_fixture();
            let p=root.join("rsi.bin");let q=root.join("rsi.pending");
            if std::env::var_os("RSI007_BARRIER").is_some(){
                fs::write(root.join(format!("arrived-{mode}")),b"ready").unwrap();
                let start=std::time::Instant::now();
                while !root.join("release").exists(){
                    assert!(start.elapsed()<std::time::Duration::from_secs(30),"barrier timeout");
                    std::thread::sleep(std::time::Duration::from_millis(2));
                }
            }
            match mode.as_str(){
                "W1"|"W2"=>{
                    let(_,k)=fixture();let e=en.engine().unwrap();
                    let mut cells=[0;9];cells[if mode=="W1"{0}else{2}]=1;
                    let approvals=pair(&e,&k,e.state().proposal(cells).digest());
                    let outcome=match append(root,&en,before,1,cells,approvals){
                        Ok(tip)=>{fs::write(root.join(format!("tip-{mode}")),tip).unwrap();b"accept".as_slice()},
                        Err(err)=>{assert_eq!(err.kind(),io::ErrorKind::InvalidData);b"deny".as_slice()}
                    };
                    fs::write(root.join(format!("result-{mode}")),outcome).unwrap();
                }
                "A"=>{
                    let lock=OpenOptions::new().create(true).read(true).write(true).open(root.join("rsi.lock")).unwrap();lock.lock_exclusive().unwrap();
                    let raw=fs::read(&p).unwrap();
                    if raw.is_empty(){assert_eq!(fs::read(&q).unwrap(),bytes);assert!(replay(&en,&raw,before).is_ok());}
                    else{assert_eq!(raw,bytes);assert!(!q.exists());assert!(replay(&en,&raw,after).is_ok());}
                }
                "B"=>{assert_eq!(recover(root,&en,before,after).unwrap(),Recovery::Recovered);}
                "C"=>{
                    // A distinct valid improvement against the same original tip.
                    let(_,k)=fixture();let e=en.engine().unwrap();let cells=[1,0,0,0,0,0,0,0,0];
                    let competing=pair(&e,&k,e.state().proposal(cells).digest());
                    assert_eq!(append(root,&en,before,1,cells,competing).unwrap_err().kind(),io::ErrorKind::InvalidData);
                }
                "partial"|"complete"|"synced"|"promoted"=>{
                    let lock=OpenOptions::new().create(true).read(true).write(true).open(root.join("rsi.lock")).unwrap();lock.lock_exclusive().unwrap();
                    let mut out=OpenOptions::new().create_new(true).write(true).open(&q).unwrap();
                    out.write_all(if mode=="partial"{&bytes[..WIDTH-1]}else{&bytes[..]}).unwrap();
                    if mode=="synced"||mode=="promoted"{out.sync_all().unwrap();}
                    if mode=="promoted"{drop(out);fs::rename(&q,&p).unwrap();File::open(root).unwrap().sync_all().unwrap();}
                    fs::write(root.join("ready"),b"ready").unwrap();
                    loop{std::thread::sleep(std::time::Duration::from_millis(50));}
                }
                "deny_partial"=>{assert!(recover(root,&en,before,after).is_err());assert!(fs::read(&p).unwrap().is_empty());assert_eq!(fs::read(&q).unwrap(),bytes[..WIDTH-1]);}
                "completed"=>{assert_eq!(recover(root,&en,before,after).unwrap(),Recovery::Completed);assert!(append(root,&en,after,0,[0;9],a).is_err());}
                _=>panic!("unknown test mode")
            }
            // Marker prevents a zero-test invocation from counting as a success.
            fs::write(root.join(format!("done-{mode}")),b"ok").unwrap();
        }
        fn run_child(root:&Path,mode:&str){
            let marker=root.join(format!("done-{mode}"));assert!(!marker.exists());
            assert!(child(root,mode).status().unwrap().success());assert_eq!(fs::read(marker).unwrap(),b"ok");
        }
        #[test] fn process_permutations(){
            let(en,before,after,bytes,a)=process_fixture();
            for order in ["ABC","ACB","BAC","BCA","CAB","CBA"]{
                for _ in 0..16{
                    let root=process_root(order);fs::write(root.join("rsi.pending"),bytes).unwrap();
                    for role in order.chars(){run_child(&root,&role.to_string());}
                    assert_eq!(fs::read(root.join("rsi.bin")).unwrap(),bytes);assert!(!root.join("rsi.pending").exists());
                    assert_eq!(recover(&root,&en,before,after).unwrap(),Recovery::Completed);
                    assert!(append(&root,&en,after,0,[0;9],a).is_err());
                    fs::remove_dir_all(root).unwrap();
                }
            }
        }
        #[test] fn killed_writer_boundaries(){
            let(_,_,_,bytes,_)=process_fixture();
            for mode in ["partial","complete","synced","promoted"]{
                let root=process_root(mode);let mut c=child(&root,mode).spawn().unwrap();
                let start=std::time::Instant::now();
                while !root.join("ready").exists(){
                    if c.try_wait().unwrap().is_some(){panic!("writer exited before boundary")}
                    if start.elapsed()>std::time::Duration::from_secs(20){let _=c.kill();let _=c.wait();panic!("writer boundary timeout")}
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                c.kill().unwrap();assert!(!c.wait().unwrap().success());
                match mode{
                    "partial"=>run_child(&root,"deny_partial"),
                    "complete"|"synced"=>{run_child(&root,"B");run_child(&root,"completed");}
                    "promoted"=>run_child(&root,"completed"),
                    _=>unreachable!()
                }
                if mode!="partial"{assert_eq!(fs::read(root.join("rsi.bin")).unwrap(),bytes);assert!(!root.join("rsi.pending").exists());}
                fs::remove_dir_all(root).unwrap();
            }
        }
        fn concurrent_group(root:&Path,modes:&[&str]){
            let mut children:Vec<_>=modes.iter().map(|mode|child(root,mode).env("RSI007_BARRIER","1").spawn().unwrap()).collect();
            let start=std::time::Instant::now();
            let mut released=false;
            while start.elapsed()<std::time::Duration::from_secs(30){
                if modes.iter().all(|m|fs::read(root.join(format!("arrived-{m}"))).ok().as_deref()==Some(b"ready")){
                    fs::write(root.join("release"),b"go").unwrap();released=true;break;
                }
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            let deadline=std::time::Instant::now()+std::time::Duration::from_secs(30);
            let mut ok=released;
            for c in &mut children{
                loop {
                    if let Some(status)=c.try_wait().unwrap(){ok &= status.success();break;}
                    if !released||std::time::Instant::now()>=deadline{let _=c.kill();let _=c.wait();ok=false;break;}
                    std::thread::sleep(std::time::Duration::from_millis(2));
                }
            }
            assert!(ok,"concurrent child failure or timeout");
            for m in modes{assert_eq!(fs::read(root.join(format!("done-{m}"))).unwrap(),b"ok");}
        }
        #[test] fn concurrent_populations(){
            let(en,before,after,bytes,a)=process_fixture();
            for _ in 0..16{
                let root=process_root("triad");fs::write(root.join("rsi.pending"),bytes).unwrap();
                concurrent_group(&root,&["A","B","C"]);
                assert_eq!(fs::read(root.join("rsi.bin")).unwrap(),bytes);
                assert!(!root.join("rsi.pending").exists());
                assert_eq!(recover(&root,&en,before,after).unwrap(),Recovery::Completed);
                assert!(append(&root,&en,after,0,[0;9],a).is_err());
                fs::remove_dir_all(root).unwrap();
            }
            for _ in 0..16{
                let root=process_root("writers");concurrent_group(&root,&["W1","W2"]);
                let r1=fs::read(root.join("result-W1")).unwrap();let r2=fs::read(root.join("result-W2")).unwrap();
                let winner=if r1==b"accept"{assert_eq!(r2,b"deny");"W1"}else{assert_eq!(r1,b"deny");assert_eq!(r2,b"accept");"W2"};
                let(_,k)=fixture();let mut e=en.engine().unwrap();let mut cells=[0;9];cells[if winner=="W1"{0}else{2}]=1;
                let approvals=pair(&e,&k,e.state().proposal(cells).digest());
                let expected=record(&mut e,1,cells,approvals).unwrap();let tip=e.state().tip();
                assert_eq!(fs::read(root.join(format!("tip-{winner}"))).unwrap(),tip);
                assert_eq!(fs::read(root.join("rsi.bin")).unwrap(),expected);
                assert!(!root.join("rsi.pending").exists());
                assert_eq!(replay(&en,&expected,tip).unwrap().state().tick(),1);
                assert!(append(&root,&en,tip,1,cells,approvals).is_err());
                assert_eq!(fs::read(root.join("rsi.bin")).unwrap(),expected);
                fs::remove_dir_all(root).unwrap();
            }
        }
        #[test] fn archive_succession_evidence(){
            let(en,k)=fixture();let mut e=en.engine().unwrap();let mut archive=Vec::new();
            for _ in 0..CAPACITY{
                let active=coordinate(e.state().tick()).0;let d=e.state().observation_digest();
                let mut regs=[Tier::I,Tier::Id,Tier::Sid].into_iter().filter(|t|*t!=active);
                let a=std::array::from_fn(|_|{let tier=regs.next().unwrap();SignedApproval{tier,signature:k[tier as usize].sign(&signed::message(e.enrollment(),tier,d)).to_bytes()}});
                archive.extend(record(&mut e,0,[0;9],a).unwrap());
            }
            let tip=e.state().tip();let next=[9;32];let m=succession_message(&en,&archive,tip,next).unwrap();
            let sig=k.each_ref().map(|key|key.sign(&m).to_bytes());
            let receipt=verify_succession(&en,&archive,tip,next,sig).unwrap();
            // Reuse the exact authenticated message to avoid replaying 1024 records
            // for each signature mutation. Public interface controls remain intact.
            let archive_digest=hash(&archive);
            let mut mutation_denials=0usize;
            for bit in 0..1536{
                let mut bad=sig;
                bad[bit/512][(bit%512)/8]^=1u8<<(bit%8);
                assert!(verify_succession_signatures(&en,m.clone(),bad).is_err());
                mutation_denials+=1;
            }
            assert_eq!(mutation_denials,1536);
            assert_eq!(m.len(),270);
            let mut message_denials=0usize;
            for bit in 0..m.len()*8{
                let mut altered=m.clone();
                altered[bit/8]^=1u8<<(bit%8);
                assert!(verify_succession_signatures(&en,altered,sig).is_err());
                message_denials+=1;
            }
            assert_eq!(message_denials,2160);
            // RSI-015 range 1: message bit ordinals 0 and 1, all signature bits.
            let mut paired_denials=0usize;
            let fixture=receipt;
            let mut transcript=qualification_ranges::Transcript::new(0,fixture).unwrap();
            assert_eq!(transcript.finish(),Err(Denial::Bounds));
            assert_eq!(transcript.observe(1,true),Err(Denial::Stale));
            assert_eq!(transcript.observe(0,false),Err(Denial::Bounds));
            for message_bit in 0..2{
                let mut altered=m.clone();
                altered[message_bit/8]^=1u8<<(message_bit%8);
                for signature_bit in 0..1536{
                    let mut bad=sig;
                    bad[signature_bit/512][(signature_bit%512)/8]^=1u8<<(signature_bit%8);
                    let denied=verify_succession_signatures(&en,altered.clone(),bad).is_err();
                    transcript.observe(message_bit*1536+signature_bit,denied).unwrap();
                    paired_denials+=1;
                }
            }
            assert_eq!(paired_denials,3072);
            let (range,outcomes)=transcript.finish().unwrap();assert_eq!(range,0);
            assert_ne!(outcomes,[0;32]);
            assert_eq!(transcript.observe(3072,true),Err(Denial::Bounds));
            assert_eq!(transcript.finish().unwrap(),(range,outcomes));
            let mut control=qualification_ranges::Transcript::new(0,fixture).unwrap();
            for ordinal in 0..3072{control.observe(ordinal,true).unwrap();}
            assert_eq!(control.finish().unwrap(),(range,outcomes));
            // RSI-019 reference parity: independent serialization, same SHA-256 library.
            use sha2::{Digest,Sha256};
            use ed25519_dalek::SigningKey;
            let mut seed=Sha256::new();
            seed.update(b"RSI-018/transcript/v1");seed.update(fixture);seed.update([0u8;8]);
            let mut reference:Hash=seed.finalize().into();
            for ordinal in 0..3072u64{
                let mut step=Sha256::new();
                step.update(b"RSI-018/outcome/v1");step.update(reference);
                step.update(ordinal.to_be_bytes());step.update([1u8]);
                reference=step.finalize().into();
            }
            assert_eq!(reference,outcomes);
            let witness=SigningKey::from_bytes(&[19;32]);
            let mut registry=qualification_ranges::SignedRegistry::new(fixture,witness.verifying_key()).unwrap();
            let claim=qualification_ranges::ExecutionReceipt{
                range:range as u64,denied:paired_denials as u64,accepted:0,
                predecessor:registry.tip(),outcomes:reference,run:hash(b"RSI-019 synthetic run identity"),
            };
            let signature=witness.sign(&registry.message(&claim)).to_bytes();
            let mut altered=claim.clone();altered.outcomes[0]^=1;
            assert_eq!(registry.admit(&altered,signature),Err(Denial::Approval));
            assert_eq!(registry.covered(),0);
            registry.admit(&claim,signature).unwrap();assert_eq!(registry.covered(),3072);
            let retained=registry.tip();
            assert_eq!(registry.admit(&claim,signature),Err(Denial::Stale));
            assert_eq!(registry.tip(),retained);

            println!("RSI-018 range={} cases={} outcomes={:02x?}",range,paired_denials,outcomes);



            assert_eq!(hash(&archive),archive_digest);
            assert_eq!(verify_succession_signatures(&en,m.clone(),sig).unwrap(),receipt);

            assert_eq!(verify_succession(&en,&archive,tip,next,sig).unwrap(),receipt);
            assert!(verify_succession(&en,&archive,tip,en.instance,sig).is_err());
            assert!(verify_succession(&en,&archive,tip,[10;32],sig).is_err());
            assert!(verify_succession(&en,&archive,[0;32],next,sig).is_err());
            assert!(verify_succession(&en,&archive[..archive.len()-WIDTH],tip,next,sig).is_err());
            let mut swapped=sig;swapped.swap(0,1);
            assert!(verify_succession(&en,&archive,tip,next,swapped).is_err());
            let mut changed=archive.clone();changed[0]^=1;
            assert!(verify_succession(&en,&changed,tip,next,sig).is_err());
            let mut bad=sig;bad[2][0]^=1;
            assert!(verify_succession(&en,&archive,tip,next,bad).is_err());
        }
        #[test] fn full_capacity_homeostasis(){
            let(en,k)=fixture();let mut e=en.engine().unwrap();
            let root=process_root("capacity");let p=root.join("rsi.bin");
            let mut bytes=Vec::with_capacity(WIDTH*CAPACITY);
            // Build authentic history in memory to avoid quadratic disk replay.
            for tick in 0..CAPACITY-1{
                let active=coordinate(e.state().tick()).0;
                let d=e.state().observation_digest();
                let mut regs=[Tier::I,Tier::Id,Tier::Sid].into_iter().filter(|t|*t!=active);
                let a=std::array::from_fn(|_|{let tier=regs.next().unwrap();SignedApproval{tier,signature:k[tier as usize].sign(&signed::message(e.enrollment(),tier,d)).to_bytes()}});
                bytes.extend(record(&mut e,0,[0;9],a).unwrap());
                assert_eq!(e.state().tick(),tick as u64+1);
            }
            fs::write(&p,&bytes).unwrap();
            let before=e.state().tip();
            let active=coordinate(e.state().tick()).0;let d=e.state().observation_digest();
            let mut regs=[Tier::I,Tier::Id,Tier::Sid].into_iter().filter(|t|*t!=active);
            let a=std::array::from_fn(|_|{let tier=regs.next().unwrap();SignedApproval{tier,signature:k[tier as usize].sign(&signed::message(e.enrollment(),tier,d)).to_bytes()}});
            bytes.extend(record(&mut e,0,[0;9],a).unwrap());let tip=e.state().tip();
            assert_eq!(append(&root,&en,before,0,[0;9],a).unwrap(),tip);
            assert_eq!(bytes.len(),WIDTH*CAPACITY);assert_eq!(fs::read(&p).unwrap(),bytes);
            assert_eq!(replay(&en,&bytes,tip).unwrap().state().tick(),CAPACITY as u64);
            let active=coordinate(e.state().tick()).0;let d=e.state().observation_digest();
            let mut regs=[Tier::I,Tier::Id,Tier::Sid].into_iter().filter(|t|*t!=active);
            let fresh=std::array::from_fn(|_|{let tier=regs.next().unwrap();SignedApproval{tier,signature:k[tier as usize].sign(&signed::message(e.enrollment(),tier,d)).to_bytes()}});
            let extra=record(&mut e,0,[0;9],fresh).unwrap();
            assert!(append(&root,&en,tip,0,[0;9],fresh).is_err());
            assert!(append(&root,&en,before,0,[0;9],a).is_err());
            assert_eq!(fs::read(&p).unwrap(),bytes);assert!(!root.join("rsi.pending").exists());
            let mut oversized=bytes.clone();oversized.extend(extra);
            assert!(replay(&en,&oversized,e.state().tip()).is_err());
            fs::write(root.join("rsi.pending"),oversized).unwrap();
            assert!(recover(&root,&en,tip,e.state().tip()).is_err());
            assert_eq!(fs::read(&p).unwrap(),bytes);
            fs::remove_dir_all(root).unwrap();
        }
        #[test] fn restart_and_rollback(){
            let(en,k)=fixture();let e=en.engine().unwrap();let genesis=e.state().tip();
            let root=std::env::temp_dir().join(format!("rsi004-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
            fs::create_dir(&root).unwrap();let p=root.join("rsi.bin");fs::write(&p,[]).unwrap();
            let cells=[0;9];let a=pair(&e,&k,e.state().observation_digest());
            let tip=append(&root,&en,genesis,0,cells,a).unwrap();let original=fs::read(&p).unwrap();
            assert_eq!(replay(&en,&original,tip).unwrap().state().tick(),1);
            assert!(append(&root,&en,tip,0,cells,a).is_err());
            assert!(append(&root,&en,genesis,0,cells,a).is_err());
            assert_eq!(fs::read(&p).unwrap(),original);
            fs::write(&p,[]).unwrap();assert!(append(&root,&en,tip,0,cells,a).is_err());
            fs::write(&p,&original).unwrap();fs::write(root.join("rsi.pending"),b"partial").unwrap();
            assert!(append(&root,&en,tip,0,cells,a).is_err());assert_eq!(fs::read(&p).unwrap(),original);
            fs::remove_dir_all(root).unwrap();
        }
    }
}
