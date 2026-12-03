// ALCHEMICAL-216R: portable unified consumption-checkpoint reservation. .dlw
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
fn transact_inner(root:&Path,consumed:&Path,archive:&Path,r:&Reservation,pin:&str,wk:[u8;32],ck:[u8;32],permits:&[Permit],anchors:&[ConsumptionAnchor],checkpoint:&mut dyn FnMut(&str))->Result<(ConsumptionAnchor,CheckpointHead),&'static str>{
 let (ps,aa,next)=validate(r,pin,wk,ck,permits,anchors)?;
 verify_consumption(consumed,wk,&r.before)?;verify_checkpoint_history(archive,&r.checkpoint_before,permits,anchors,wk,ck)?;
 let dir=OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW).open(root).map_err(|_|"ROOT_HOLD")?;
 let lp=root.join("reservation.lock");let mut lock=OpenOptions::new().write(true).create_new(true).mode(0o600).open(&lp).map_err(|_|"LOCK_HOLD")?;
 lock.write_all(pin.as_bytes()).map_err(|_|"LOCK_HOLD")?;lock.sync_all().map_err(|_|"SYNC_HOLD")?;dir.sync_all().map_err(|_|"SYNC_HOLD")?;
 verify_consumption(consumed,wk,&r.before)?;verify_checkpoint_history(archive,&r.checkpoint_before,permits,anchors,wk,ck)?;
 let path=root.join(name(r));let mut f=OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path).map_err(|_|"RESERVATION_EXISTS")?;
 let bytes=wire(r)?;f.write_all(&bytes).map_err(|_|"WRITE_HOLD")?;f.sync_all().map_err(|_|"SYNC_HOLD")?;dir.sync_all().map_err(|_|"SYNC_HOLD")?;
 if capture(&path,RESERVATION_LIMIT)?.as_deref()!=Some(bytes.as_slice()){return Err("RESERVATION_EVIDENCE")}
 checkpoint("RESERVATION_SYNCED");
 let p=&r.permit;let observed=consume_anchored(consumed,&r.before,p,wk,&p.intent,&p.snapshot,p.generation,&p.checkpoint,&p.challenge)?;
 if observed!=r.checkpoint.inventory{return Err("CONSUMPTION_SUCCESSOR")}
 checkpoint("CONSUMPTION_SYNCED");
 let h=append_checkpoint(archive,&r.checkpoint_before,&r.checkpoint,&ps,&aa,wk,ck)?;
 checkpoint("CHECKPOINT_SYNCED");
 if h!=next||reconcile_custody(root,consumed,archive,r,pin,wk,ck,permits,anchors)?.class!=CustodyClass::Complete{return Err("CUSTODY_HOLD")}
 verify_consumption(consumed,wk,&observed)?;verify_checkpoint_history(archive,&h,&ps,&aa,wk,ck)?;
 checkpoint("CUSTODY_VERIFIED");
 let lm=lock.metadata().map_err(|_|"LOCK_HOLD")?;let pm=fs::symlink_metadata(&lp).map_err(|_|"LOCK_HOLD")?;
 if !pm.is_file()||pm.nlink()!=1||lm.dev()!=pm.dev()||lm.ino()!=pm.ino()||capture(&lp,64)?.as_deref()!=Some(pin.as_bytes()){return Err("LOCK_HOLD")}
 fs::remove_file(lp).map_err(|_|"RELEASE_HOLD")?;dir.sync_all().map_err(|_|"RELEASE_SYNC_UNCERTAIN")?;Ok((observed,h))
}

pub fn transact_custody(root:&Path,consumed:&Path,archive:&Path,r:&Reservation,pin:&str,wk:[u8;32],ck:[u8;32],permits:&[Permit],anchors:&[ConsumptionAnchor])->Result<(ConsumptionAnchor,CheckpointHead),&'static str>{
 transact_inner(root,consumed,archive,r,pin,wk,ck,permits,anchors,&mut |_|{})
}


pub const PORTABLE_RECEIPT_LIMIT:usize=8192;
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvidenceReceipt{pub schema:String,pub reservation:String,pub historical_snapshot:String,pub checkpoint:String,pub lock:String,pub observation:CustodyObservation,pub seal:String}
pub type HistoricalSnapshot=std::collections::BTreeMap<String,Vec<u8>>;
pub fn snapshot_commitment(s:&HistoricalSnapshot)->Result<String,&'static str>{
 if s.len()>3*CONSUMPTION_CAPACITY+1{return Err("SNAPSHOT_CAPACITY")}
 let mut entries=std::collections::BTreeMap::new();
 for (name,bytes) in s{
 let (d,f)=name.split_once('/').ok_or("SNAPSHOT_PATH")?;
 if f.is_empty()||f.contains('/')||f=="."||f==".."||!["reservations","consumed","checkpoints"].contains(&d){return Err("SNAPSHOT_PATH")}
 let limit=if d=="reservations"{RESERVATION_LIMIT}else{4096};if bytes.len()>limit{return Err("SNAPSHOT_LIMIT")}
 entries.insert(name,hash(bytes));
 }Ok(hash(serde_json::json!(["ALCHEMICAL-216R:snapshot:v1",entries]).to_string().as_bytes()))
}
fn receipt_seal(e:&EvidenceReceipt)->String{hash(serde_json::json!(["ALCHEMICAL-216R:evidence:v1",e.schema,e.reservation,e.historical_snapshot,e.checkpoint,e.lock,e.observation]).to_string().as_bytes())}
pub fn receipt_wire(e:&EvidenceReceipt)->Result<Vec<u8>,&'static str>{let b=wire(e)?;if b.len()>PORTABLE_RECEIPT_LIMIT{return Err("RECEIPT_LIMIT")}Ok(b)}
pub fn issue_evidence(base:&Path,r:&Reservation,pin:&str,wk:[u8;32],ck:[u8;32],permits:&[Permit],anchors:&[ConsumptionAnchor],before:&HistoricalSnapshot,external_snapshot:&str,checkpoint:&str)->Result<EvidenceReceipt,&'static str>{
 if snapshot_commitment(before)?!=external_snapshot{return Err("SNAPSHOT_PIN")}
 let expected=match checkpoint{"RESERVATION_SYNCED"=>CustodyClass::Reserved,"CONSUMPTION_SYNCED"=>CustodyClass::ConsumedOnly,"CHECKPOINT_SYNCED"|"CUSTODY_VERIFIED"=>CustodyClass::Complete,_=>return Err("CHECKPOINT_LABEL")};
 let root=base.join("reservations");let consumed=base.join("consumed");let archive=base.join("checkpoints");
 // Exact predecessor paths are reconstructed from caller-held permits and anchors.
 let n=r.checkpoint.sequence;
 if n==0||n>CONSUMPTION_CAPACITY||before.len()!=3*(n-1)+1||permits.len()!=n-1{return Err("SNAPSHOT_COUNT")}
 let mut expected_paths=std::collections::BTreeSet::new();
 for i in 0..n{expected_paths.insert(format!("checkpoints/{i:08}.checkpoint.json"));if i>0{expected_paths.insert(format!("reservations/{i:08}.reservation.json"));}}
 for p in permits{expected_paths.insert(format!("consumed/{}.consumed.json",consumption_slot(&r.before.trust,&p.challenge)));}
 if !before.keys().eq(expected_paths.iter()){return Err("SNAPSHOT_INVENTORY")}
 let acquire=||->Result<_,&'static str>{
 for (name,bytes) in before{if capture(&base.join(name),if name.starts_with("reservations/"){RESERVATION_LIMIT}else{4096})?.as_deref()!=Some(bytes.as_slice()){return Err("ANCESTRY_MISMATCH")}}
 let lock=capture(&root.join("reservation.lock"),64)?.ok_or("LOCK_MISSING")?;
 if lock!=pin.as_bytes(){return Err("LOCK_MISMATCH")}
 let obs=reconcile_custody(&root,&consumed,&archive,r,pin,wk,ck,permits,anchors)?;
 if obs.class!=expected{return Err("CHECKPOINT_CLASS")}
 let mut paths=expected_paths.clone();paths.insert(format!("reservations/{}",name(r)));paths.insert("reservations/reservation.lock".into());
 if expected!=CustodyClass::Reserved{paths.insert(format!("consumed/{}.consumed.json",consumption_slot(&r.before.trust,&r.permit.challenge)));}
 if expected==CustodyClass::Complete{paths.insert(format!("checkpoints/{n:08}.checkpoint.json"));}
 let mut observed=std::collections::BTreeSet::new();
 for d in ["reservations","consumed","checkpoints"]{
 let dir=base.join(d);if !fs::symlink_metadata(&dir).map_err(|_|"ROOT_HOLD")?.is_dir(){return Err("ROOT_HOLD")}
 for item in fs::read_dir(dir).map_err(|_|"READ_HOLD")?{let item=item.map_err(|_|"READ_HOLD")?;let f=item.file_name();observed.insert(format!("{d}/{}",f.to_str().ok_or("PATH")?));if observed.len()>paths.len(){return Err("UNEXPECTED_ARTIFACT")}}
 }
 if observed!=paths{return Err("UNEXPECTED_ARTIFACT")}
 Ok((hash(&lock),obs))
 };
 let a=acquire()?;if a!=acquire()?||a!=acquire()?{return Err("UNSTABLE_EVIDENCE")}
 let mut e=EvidenceReceipt{schema:"ALCHEMICAL-216R:v1".into(),reservation:pin.into(),historical_snapshot:external_snapshot.into(),checkpoint:checkpoint.into(),lock:a.0,observation:a.1,seal:String::new()};
 e.seal=receipt_seal(&e);receipt_wire(&e)?;Ok(e)
}
pub fn verify_evidence(bytes:&[u8],external_seal:&str,base:&Path,r:&Reservation,pin:&str,wk:[u8;32],ck:[u8;32],permits:&[Permit],anchors:&[ConsumptionAnchor],before:&HistoricalSnapshot,external_snapshot:&str,checkpoint:&str)->Result<EvidenceReceipt,&'static str>{
 if bytes.len()>PORTABLE_RECEIPT_LIMIT{return Err("RECEIPT_LIMIT")}
 let e:EvidenceReceipt=serde_json::from_slice(bytes).map_err(|_|"RECEIPT_WIRE")?;
 if receipt_wire(&e)?!=bytes||e.schema!="ALCHEMICAL-216R:v1"||e.seal!=external_seal||receipt_seal(&e)!=external_seal{return Err("RECEIPT_SEAL")}
 if issue_evidence(base,r,pin,wk,ck,permits,anchors,before,external_snapshot,checkpoint)?!=e{return Err("RECEIPT_MISMATCH")}Ok(e)
}

#[cfg(test)]
mod interruption {
 use super::*;
 use ed25519_dalek::{Signer,SigningKey};
 use std::{collections::BTreeMap,process::{Command,Child},time::{Instant,Duration},os::unix::process::ExitStatusExt};
 fn fixture(base:&Path,target:usize)->(Reservation,Vec<Permit>,Vec<ConsumptionAnchor>,[u8;32],[u8;32]){
  let w=SigningKey::from_bytes(&[51;32]);let wk=w.verifying_key().to_bytes();let trust=witness_pin(wk);
 let c=SigningKey::from_bytes(&[61;32]);let ck=c.verifying_key().to_bytes();let ct=checkpoint_trust(ck);
 let root=base.join("reservations");let consumed=base.join("consumed");let archive=base.join("checkpoints");for d in [&root,&consumed,&archive]{fs::create_dir(d).unwrap()}
 let initial=observe_consumption(&consumed,wk,&trust).unwrap();let mut aa=vec![initial.clone()];let mut ps=Vec::new();let mut h=checkpoint_genesis(&trust,&ct).unwrap();
 let mut g=Checkpoint{sequence:0,previous:h.head.clone(),inventory:initial,custodian:ct.clone(),signature:String::new()};g.signature=hex::encode(c.sign(&checkpoint_message(&g)).to_bytes());h=append_checkpoint(&archive,&h,&g,&ps,&aa,wk,ck).unwrap();
 let mut entries=BTreeMap::new();
 for n in 1..=target{
 let mut p=Permit{intent:format!("{:064x}",n),snapshot:format!("{:064x}",n+100),generation:(n-1)/4+1,checkpoint:["INTENT_SYNCED","RECEIPT_SYNCED","ENVELOPE_SYNCED","HISTORY_VERIFIED"][(n-1)%4].into(),challenge:format!("{:064x}",n+200),trust:trust.clone(),signature:String::new()};
 p.signature=hex::encode(w.sign(&permit_message(&p)).to_bytes());let slot=consumption_slot(&trust,&p.challenge);let mb=canonical_permit(&p).unwrap();entries.insert(slot.clone(),hex::encode(Sha256::digest(&mb)));
 let successor=ConsumptionAnchor{trust:trust.clone(),count:n,head:hex::encode(Sha256::digest(serde_json::json!(["ALCHEMICAL-211R:inventory:v1",&trust,&entries]).to_string().as_bytes()))};
 let mut cp=Checkpoint{sequence:n,previous:h.head.clone(),inventory:successor.clone(),custodian:ct.clone(),signature:String::new()};cp.signature=hex::encode(c.sign(&checkpoint_message(&cp)).to_bytes());
 let r=Reservation{before:aa.last().unwrap().clone(),checkpoint_before:h.clone(),permit:p.clone(),checkpoint:cp};let pin=reservation_pin(&r);
 if n==target{return (r,ps,aa,wk,ck)}
 let (a,next)=transact_custody(&root,&consumed,&archive,&r,&pin,wk,ck,&ps,&aa).unwrap();assert_eq!(a,successor);
 ps.push(p);aa.push(a);h=next;
 }
 unreachable!("invalid target")

 }
 fn snapshot(base:&Path)->BTreeMap<String,Vec<u8>>{
 let mut files=BTreeMap::new();
 for d in ["reservations","consumed","checkpoints"]{
 for item in fs::read_dir(base.join(d)).unwrap(){let item=item.unwrap();assert!(item.file_type().unwrap().is_file());let path=item.path();let limit=if d=="reservations"{RESERVATION_LIMIT}else{4096};files.insert(format!("{d}/{}",item.file_name().to_str().unwrap()),capture(&path,limit).unwrap().unwrap());}
 }files
 }
 fn wait_for(child:&mut Child,path:&Path,expected:&[u8]){
 let deadline=Instant::now()+Duration::from_secs(120);
 loop{if fs::read(path).ok().as_deref()==Some(expected){return}
 if child.try_wait().unwrap().is_some(){panic!("child exited before checkpoint")}
 if Instant::now()>=deadline{let _=child.kill();let _=child.wait();panic!("checkpoint timeout")}
 std::thread::sleep(Duration::from_millis(5));}
 }
 #[test]fn child(){
 let Ok(base)=std::env::var("NEON216_ROOT")else{return};let base=Path::new(&base);
 let stage=std::env::var("NEON216_STAGE").unwrap();
 let (r,ps,aa,wk,ck):(Reservation,Vec<Permit>,Vec<ConsumptionAnchor>,[u8;32],[u8;32])=serde_json::from_slice(&fs::read(base.join("prepared.json")).unwrap()).unwrap();
 let pin=reservation_pin(&r);
 transact_inner(&base.join("reservations"),&base.join("consumed"),&base.join("checkpoints"),&r,&pin,wk,ck,&ps,&aa,&mut |s|{if s==stage{fs::write(base.join("ready"),s).unwrap();loop{std::thread::park()}}}).unwrap();
 panic!("checkpoint not reached")
 }
 #[test]fn receipt_child(){
 let Ok(dir)=std::env::var("NEON216_VERIFY_ROOT")else{return};let dir=Path::new(&dir);
 let (r,ps,aa,wk,ck):(Reservation,Vec<Permit>,Vec<ConsumptionAnchor>,[u8;32],[u8;32])=serde_json::from_slice(&fs::read(dir.join("prepared.json")).unwrap()).unwrap();
 let before:HistoricalSnapshot=serde_json::from_slice(&fs::read(dir.join("baseline.json")).unwrap()).unwrap();
 let seal=std::env::var("NEON216_SEAL").unwrap();let snap=std::env::var("NEON216_SNAPSHOT").unwrap();let stage=std::env::var("NEON216_STAGE").unwrap();
 let bytes=fs::read(dir.join("receipt.json")).unwrap();
 verify_evidence(&bytes,&seal,dir,&r,&reservation_pin(&r),wk,ck,&ps,&aa,&before,&snap,&stage).unwrap();
 }
 #[test]fn forty_eight_interruptions(){
 let base=std::env::temp_dir().join(format!("neon216-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir(&base).unwrap();
 for n in 1..=12{
 for (stage,class) in [("RESERVATION_SYNCED",CustodyClass::Reserved),("CONSUMPTION_SYNCED",CustodyClass::ConsumedOnly),("CHECKPOINT_SYNCED",CustodyClass::Complete),("CUSTODY_VERIFIED",CustodyClass::Complete)]{
 let dir=base.join(format!("{n}-{stage}"));fs::create_dir(&dir).unwrap();
 let (r,ps,aa,wk,ck)=fixture(&dir,n);let pin=reservation_pin(&r);
 let prepared=serde_json::to_vec(&(&r,&ps,&aa,wk,ck)).unwrap();fs::write(dir.join("prepared.json"),&prepared).unwrap();
 let before=snapshot(&dir);assert_eq!(before.len(),3*(n-1)+1);
 assert_eq!(snapshot(&dir),before);let commitment=hash(&serde_json::to_vec(&before).unwrap());
 let mut child=Command::new(std::env::current_exe().unwrap()).args(["--exact","interruption::child","--nocapture"]).env("NEON216_ROOT",&dir).env("NEON216_STAGE",stage).spawn().unwrap();
 wait_for(&mut child,&dir.join("ready"),stage.as_bytes());child.kill().unwrap();assert_eq!(child.wait().unwrap().signal(),Some(9));
 let after=snapshot(&dir);for (name,bytes) in &before{assert_eq!(after.get(name),Some(bytes),"historical artifact {name} changed")}
 assert_eq!(hash(&serde_json::to_vec(&before).unwrap()),commitment);assert_eq!(fs::read(dir.join("prepared.json")).unwrap(),prepared);
 let root=dir.join("reservations");let consumed=dir.join("consumed");let archive=dir.join("checkpoints");
 let obs=reconcile_custody(&root,&consumed,&archive,&r,&pin,wk,ck,&ps,&aa).unwrap();assert_eq!(obs.class,class);assert!(!obs.retry_authorized);assert!(!obs.mutation_authorized);
 assert_eq!(fs::read(root.join("reservation.lock")).unwrap(),pin.as_bytes());
 assert!(transact_custody(&root,&consumed,&archive,&r,&pin,wk,ck,&ps,&aa).is_err());
 assert_eq!(snapshot(&dir),after);assert_eq!(reconcile_custody(&root,&consumed,&archive,&r,&pin,wk,ck,&ps,&aa).unwrap(),obs);
 let external=snapshot_commitment(&before).unwrap();let e=issue_evidence(&dir,&r,&pin,wk,ck,&ps,&aa,&before,&external,stage).unwrap();let bytes=receipt_wire(&e).unwrap();
 assert_eq!(verify_evidence(&bytes,&e.seal,&dir,&r,&pin,wk,ck,&ps,&aa,&before,&external,stage),Ok(e.clone()));
 assert_eq!(verify_evidence(&bytes,&"0".repeat(64),&dir,&r,&pin,wk,ck,&ps,&aa,&before,&external,stage),Err("RECEIPT_SEAL"));
 let mut altered=e.clone();altered.observation.retry_authorized=true;altered.seal=receipt_seal(&altered);assert_eq!(verify_evidence(&receipt_wire(&altered).unwrap(),&altered.seal,&dir,&r,&pin,wk,ck,&ps,&aa,&before,&external,stage),Err("RECEIPT_MISMATCH"));
 assert_eq!(issue_evidence(&dir,&r,&pin,wk,ck,&ps,&aa,&before,&"0".repeat(64),stage),Err("SNAPSHOT_PIN"));
 fs::write(dir.join("receipt.json"),&bytes).unwrap();fs::write(dir.join("baseline.json"),serde_json::to_vec(&before).unwrap()).unwrap();
 let result=Command::new(std::env::current_exe().unwrap()).args(["--exact","interruption::receipt_child","--nocapture"]).env("NEON216_VERIFY_ROOT",&dir).env("NEON216_SEAL",&e.seal).env("NEON216_SNAPSHOT",&external).env("NEON216_STAGE",stage).status().unwrap();assert!(result.success());
 assert_eq!(snapshot(&dir),after);
 println!("position {n} checkpoint {stage}: {:?}; portable receipt {}",obs.class,e.seal);
 }}
 fs::remove_dir_all(base).unwrap();
 }
}
