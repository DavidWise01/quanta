// ALCHEMICAL-214R: unified consumption-checkpoint reservation. .dlw
pub use alchemical_213r::*;
use serde::{Serialize,Deserialize};
use sha2::{Digest,Sha256};
use std::{fs::{self,OpenOptions},io::{Read,Write},path::Path,os::unix::fs::{MetadataExt,OpenOptionsExt}};
pub const RESERVATION_LIMIT:usize=16384;
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reservation{pub before:ConsumptionAnchor,pub checkpoint_before:CheckpointHead,pub permit:Permit,pub checkpoint:Checkpoint}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
pub enum CustodyClass{Reserved,ConsumedOnly,Complete,CheckpointOnly,Divergent}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
pub struct CustodyObservation{pub pin:String,pub class:CustodyClass,pub authority:String,pub retry_authorized:bool,pub mutation_authorized:bool}
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
fn wire<T:Serialize>(v:&T)->Result<Vec<u8>,&'static str>{let mut b=serde_json::to_vec(v).map_err(|_|"WIRE")?;b.push(10);Ok(b)}
pub fn reservation_pin(r:&Reservation)->String{hash(serde_json::json!(["ALCHEMICAL-214R:reservation:v1",r]).to_string().as_bytes())}
fn validate(r:&Reservation,pin:&str,wk:[u8;32],ck:[u8;32],permits:&[Permit],anchors:&[ConsumptionAnchor])->Result<(Vec<Permit>,Vec<ConsumptionAnchor>,CheckpointHead),&'static str>{
 if wk==ck{return Err("KEY_SEPARATION")}
 if reservation_pin(r)!=pin||wire(r)?.len()>RESERVATION_LIMIT{return Err("RESERVATION_PIN")}
 if anchors.last()!=Some(&r.before)||r.checkpoint_before.count!=anchors.len()||r.checkpoint_before.witness!=r.before.trust{return Err("STARTING_COMMITMENT")}
 verify_prefixes(permits,anchors,wk,&r.before.trust)?;
 let mut ps=permits.to_vec();ps.push(r.permit.clone());let mut aa=anchors.to_vec();aa.push(r.checkpoint.inventory.clone());
 verify_prefixes(&ps,&aa,wk,&r.before.trust)?;
 let next=verify_checkpoint(&r.checkpoint_before,&r.checkpoint,&r.checkpoint.inventory,ck)?;
 Ok((ps,aa,next))
}
fn capture(path:&Path,limit:usize)->Result<Option<Vec<u8>>,&'static str>{
 let f=match OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(path){Ok(f)=>f,Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok(None),Err(_)=>return Err("READ_HOLD")};
 let m=f.metadata().map_err(|_|"IDENTITY_HOLD")?;if !m.is_file()||m.nlink()!=1{return Err("IDENTITY_HOLD")}
 let mut b=Vec::new();(&f).take((limit+1)as u64).read_to_end(&mut b).map_err(|_|"READ_HOLD")?;
 let n=fs::symlink_metadata(path).map_err(|_|"IDENTITY_HOLD")?;
 if !n.is_file()||n.nlink()!=1||(m.dev(),m.ino(),m.len(),m.mtime(),m.mtime_nsec(),m.ctime(),m.ctime_nsec())!=(n.dev(),n.ino(),n.len(),n.mtime(),n.mtime_nsec(),n.ctime(),n.ctime_nsec())||n.len()!=b.len()as u64{return Err("UNSTABLE_EVIDENCE")}
 if b.len()>limit{return Err("EVIDENCE_LIMIT")}Ok(Some(b))
}
fn name(r:&Reservation)->String{format!("{:08}.reservation.json",r.checkpoint.sequence)}
pub fn reconcile_custody(root:&Path,consumed:&Path,archive:&Path,r:&Reservation,pin:&str,wk:[u8;32],ck:[u8;32],permits:&[Permit],anchors:&[ConsumptionAnchor])->Result<CustodyObservation,&'static str>{
 let _=validate(r,pin,wk,ck,permits,anchors)?;
 let ip=root.join(name(r));let mp=consumed.join(format!("{}.consumed.json",consumption_slot(&r.before.trust,&r.permit.challenge)));let cp=archive.join(format!("{:08}.checkpoint.json",r.checkpoint.sequence));
 let pass=||->Result<_,&'static str>{Ok((capture(&ip,RESERVATION_LIMIT)?,capture(&mp,CONSUMPTION_LIMIT)?,capture(&cp,CHECKPOINT_LIMIT)?))};
 let a=pass()?;if a!=pass()?||a!=pass()?{return Err("UNSTABLE_EVIDENCE")}
 if a.0.as_deref()!=Some(wire(r)?.as_slice()){return Err("RESERVATION_EVIDENCE")}
 let mb=canonical_permit(&r.permit)?;let cb=checkpoint_wire(&r.checkpoint)?;
 let class=match(a.1.as_deref(),a.2.as_deref()){(None,None)=>CustodyClass::Reserved,(Some(m),None) if m==mb=>CustodyClass::ConsumedOnly,(None,Some(c)) if c==cb=>CustodyClass::CheckpointOnly,(Some(m),Some(c)) if m==mb&&c==cb=>CustodyClass::Complete,_=>CustodyClass::Divergent};
 Ok(CustodyObservation{pin:pin.into(),class,authority:"HOLD".into(),retry_authorized:false,mutation_authorized:false})
}
pub fn transact_custody(root:&Path,consumed:&Path,archive:&Path,r:&Reservation,pin:&str,wk:[u8;32],ck:[u8;32],permits:&[Permit],anchors:&[ConsumptionAnchor])->Result<(ConsumptionAnchor,CheckpointHead),&'static str>{
 let (ps,aa,next)=validate(r,pin,wk,ck,permits,anchors)?;
 verify_consumption(consumed,wk,&r.before)?;verify_checkpoint_history(archive,&r.checkpoint_before,permits,anchors,wk,ck)?;
 let dir=OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW).open(root).map_err(|_|"ROOT_HOLD")?;
 let lp=root.join("reservation.lock");let mut lock=OpenOptions::new().write(true).create_new(true).mode(0o600).open(&lp).map_err(|_|"LOCK_HOLD")?;
 lock.write_all(pin.as_bytes()).map_err(|_|"LOCK_HOLD")?;lock.sync_all().map_err(|_|"SYNC_HOLD")?;dir.sync_all().map_err(|_|"SYNC_HOLD")?;
 verify_consumption(consumed,wk,&r.before)?;verify_checkpoint_history(archive,&r.checkpoint_before,permits,anchors,wk,ck)?;
 let path=root.join(name(r));let mut f=OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path).map_err(|_|"RESERVATION_EXISTS")?;
 let bytes=wire(r)?;f.write_all(&bytes).map_err(|_|"WRITE_HOLD")?;f.sync_all().map_err(|_|"SYNC_HOLD")?;dir.sync_all().map_err(|_|"SYNC_HOLD")?;
 if capture(&path,RESERVATION_LIMIT)?.as_deref()!=Some(bytes.as_slice()){return Err("RESERVATION_EVIDENCE")}
 let p=&r.permit;let observed=consume_anchored(consumed,&r.before,p,wk,&p.intent,&p.snapshot,p.generation,&p.checkpoint,&p.challenge)?;
 if observed!=r.checkpoint.inventory{return Err("CONSUMPTION_SUCCESSOR")}
 let h=append_checkpoint(archive,&r.checkpoint_before,&r.checkpoint,&ps,&aa,wk,ck)?;
 if h!=next||reconcile_custody(root,consumed,archive,r,pin,wk,ck,permits,anchors)?.class!=CustodyClass::Complete{return Err("CUSTODY_HOLD")}
 verify_consumption(consumed,wk,&observed)?;verify_checkpoint_history(archive,&h,&ps,&aa,wk,ck)?;
 let lm=lock.metadata().map_err(|_|"LOCK_HOLD")?;let pm=fs::symlink_metadata(&lp).map_err(|_|"LOCK_HOLD")?;
 if !pm.is_file()||pm.nlink()!=1||lm.dev()!=pm.dev()||lm.ino()!=pm.ino()||capture(&lp,64)?.as_deref()!=Some(pin.as_bytes()){return Err("LOCK_HOLD")}
 fs::remove_file(lp).map_err(|_|"RELEASE_HOLD")?;dir.sync_all().map_err(|_|"RELEASE_SYNC_UNCERTAIN")?;Ok((observed,h))
}
