// ALCHEMICAL-206R: cooperative durable generation intent; read-only reconciliation. .dlw
pub use alchemical_204r::{Head,Envelope,Generation,ReceiptAnchor,observe_receipts,verify_generations,verify_signed_history,generation_genesis,generation_trust,generation_message,verify_link};
use alchemical_201r::{SealedCorrespondence,WitnessPolicy,Anchor,Custodian,InventoryAnchor,ArchiveAnchor};
use serde::{Serialize,Deserialize};
use sha2::{Sha256,Digest};
use std::{fs::{self,OpenOptions},io::{Read,Write},path::Path,os::unix::fs::{MetadataExt,OpenOptionsExt}};
pub const INTENT_LIMIT:usize=16384;
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Intent{pub before:Head,pub after:Head,pub receipts_before:ReceiptAnchor,pub receipt:SealedCorrespondence,pub envelope:Envelope}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
pub enum Class{Reserved,ReceiptOnly,Complete,EnvelopeOnly,Divergent}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
pub struct Observation{pub intent_pin:String,pub classification:Class,pub receipt:String,pub envelope:String,pub authority:String,pub retry_authorized:bool,pub mutation_authorized:bool}
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
fn wire<T:Serialize>(v:&T)->Result<Vec<u8>,&'static str>{let mut b=serde_json::to_vec(v).map_err(|_|"WIRE")?;b.push(10);Ok(b)}
pub fn intent_pin(i:&Intent)->String{hash(serde_json::json!(["ALCHEMICAL-205R:intent:v1",i]).to_string().as_bytes())}
fn validate(i:&Intent,key:[u8;32])->Result<(),&'static str>{
 if i.receipt.schema!="ALCHEMICAL-200R:v1"||alchemical_201r::seal(&i.receipt.observation)!=i.receipt.seal||i.receipt.observation.authority!="HOLD"||i.receipt.observation.mutation_authorized{return Err("RECEIPT_INVALID")}
 if i.receipts_before.registry!=i.before.registry||i.receipts_before.count!=i.before.count||i.receipt.observation.markers.registry!=i.before.registry||i.receipt.observation.archive.registry!=i.before.registry{return Err("INTENT_IDENTITY")}
 let g=Generation{count:i.receipt.observation.count,seal:i.receipt.seal.clone()};
 if verify_link(&i.before,&i.envelope,&g,key)?!=i.after{return Err("INTENT_SUCCESSOR")}
 if wire(i)?.len()>INTENT_LIMIT{return Err("INTENT_LIMIT")}Ok(())
}
fn capture(path:&Path,limit:usize)->Result<Option<Vec<u8>>,&'static str>{
 let f=match OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(path){Ok(f)=>f,Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok(None),Err(_)=>return Err("READ_HOLD")};
 let m=f.metadata().map_err(|_|"IDENTITY_HOLD")?;if !m.is_file()||m.nlink()!=1{return Err("IDENTITY_HOLD")}
 let mut b=Vec::new();(&f).take((limit+1)as u64).read_to_end(&mut b).map_err(|_|"READ_HOLD")?;
 let n=fs::symlink_metadata(path).map_err(|_|"IDENTITY_HOLD")?;
 if !n.is_file()||n.nlink()!=1||(m.dev(),m.ino(),m.len(),m.mtime(),m.mtime_nsec(),m.ctime(),m.ctime_nsec())!=(n.dev(),n.ino(),n.len(),n.mtime(),n.mtime_nsec(),n.ctime(),n.ctime_nsec())||n.len()!=b.len()as u64{return Err("UNSTABLE_EVIDENCE")}
 if b.len()>limit{return Err("EVIDENCE_LIMIT")}Ok(Some(b))
}
fn create(root:&Path,name:&str,bytes:&[u8])->Result<(),&'static str>{
 let dir=OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW).open(root).map_err(|_|"ROOT_HOLD")?;
 let path=root.join(name);let mut f=OpenOptions::new().write(true).create_new(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(&path).map_err(|e|if e.kind()==std::io::ErrorKind::AlreadyExists{"INTENT_REPLAY"}else{"CREATE_HOLD"})?;
 f.write_all(bytes).map_err(|_|"WRITE_HOLD")?;f.sync_all().map_err(|_|"SYNC_HOLD")?;dir.sync_all().map_err(|_|"SYNC_HOLD")?;
 if capture(&path,bytes.len())?.as_deref()!=Some(bytes){return Err("READBACK_MISMATCH")}Ok(())
}
fn status(v:&Option<Vec<u8>>,expected:&[u8])->String{match v{None=>"MISSING",Some(b) if b==expected=>"EXACT",_=>"UNEXPECTED"}.into()}
pub fn reconcile(intents:&Path,i:&Intent,pin:&str,key:[u8;32],receipts:&Path,envelopes:&Path)->Result<Observation,&'static str>{
 validate(i,key)?;if intent_pin(i)!=pin{return Err("INTENT_PIN_MISMATCH")}
 let ip=intents.join(format!("{:08}.intent.json",i.envelope.sequence));
 let rp=receipts.join(format!("{}.receipt.json",i.receipt.seal));
 let ep=envelopes.join(format!("{:08}.generation.json",i.envelope.sequence));
 let iw=wire(i)?;let rw=wire(&i.receipt)?;let ew=wire(&i.envelope)?;
 let pass=||->Result<_,&'static str>{Ok((capture(&ip,INTENT_LIMIT)?,capture(&rp,8192)?,capture(&ep,4096)?))};
 let a=pass()?;if a!=pass()?||a!=pass()?{return Err("UNSTABLE_EVIDENCE")}
 if a.0.as_deref()!=Some(iw.as_slice()){return Err("INTENT_EVIDENCE_MISMATCH")}
 let r=status(&a.1,&rw);let e=status(&a.2,&ew);
 let classification=match(r.as_str(),e.as_str()){("MISSING","MISSING")=>Class::Reserved,("EXACT","MISSING")=>Class::ReceiptOnly,("EXACT","EXACT")=>Class::Complete,("MISSING","EXACT")=>Class::EnvelopeOnly,_=>Class::Divergent};
 Ok(Observation{intent_pin:pin.into(),classification,receipt:r,envelope:e,authority:"HOLD".into(),retry_authorized:false,mutation_authorized:false})
}
// Caller must use the same private stable directories for all cooperating writers.
fn transact_inner(intents:&Path,i:&Intent,pin:&str,key:[u8;32],receipts:&Path,envelopes:&Path,p:&WitnessPolicy,terminal:&Anchor,custody:&Path,archive:&Path,c:&Custodian,m:&InventoryAnchor,a:&ArchiveAnchor,checkpoint:&mut dyn FnMut(&str))->Result<(ReceiptAnchor,Head),&'static str>{
 validate(i,key)?;if intent_pin(i)!=pin{return Err("INTENT_PIN_MISMATCH")}
 alchemical_201r::verify(&i.receipt,&i.receipt.seal,p,terminal,custody,archive,c,m,a)?;
 verify_signed_history(envelopes,&i.before,key,receipts,&i.receipts_before,p,terminal,custody,archive,c,m,a)?;
 let dir=OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW).open(intents).map_err(|_|"ROOT_HOLD")?;
 let lp=intents.join("transaction.lock");let mut lock=OpenOptions::new().write(true).create_new(true).mode(0o600).open(&lp).map_err(|_|"LOCK_HOLD")?;
 lock.write_all(pin.as_bytes()).map_err(|_|"LOCK_HOLD")?;lock.sync_all().map_err(|_|"SYNC_HOLD")?;dir.sync_all().map_err(|_|"SYNC_HOLD")?;
 verify_signed_history(envelopes,&i.before,key,receipts,&i.receipts_before,p,terminal,custody,archive,c,m,a)?;
 create(intents,&format!("{:08}.intent.json",i.envelope.sequence),&wire(i)?)?;
 checkpoint("INTENT_SYNCED");
 let ra=alchemical_204r::persist_generation(receipts,&i.receipts_before,&i.receipt,&i.receipt.seal,p,terminal,custody,archive,c,m,a)?;
 checkpoint("RECEIPT_SYNCED");
 let head=alchemical_204r::append_signed(envelopes,&i.before,&i.envelope,key,receipts,&ra,p,terminal,custody,archive,c,m,a)?;
 checkpoint("ENVELOPE_SYNCED");
 if head!=i.after||reconcile(intents,i,pin,key,receipts,envelopes)?.classification!=Class::Complete{return Err("TRANSACTION_HOLD")}
 verify_signed_history(envelopes,&head,key,receipts,&ra,p,terminal,custody,archive,c,m,a)?;
 checkpoint("HISTORY_VERIFIED");
 let lm=lock.metadata().map_err(|_|"LOCK_HOLD")?;let pm=fs::symlink_metadata(&lp).map_err(|_|"LOCK_HOLD")?;
 if !pm.is_file()||pm.nlink()!=1||lm.dev()!=pm.dev()||lm.ino()!=pm.ino()||capture(&lp,64)?.as_deref()!=Some(pin.as_bytes()){return Err("LOCK_HOLD")}
 fs::remove_file(lp).map_err(|_|"RELEASE_HOLD")?;dir.sync_all().map_err(|_|"RELEASE_SYNC_UNCERTAIN")?;
 Ok((ra,head))
}

pub fn transact(intents:&Path,i:&Intent,pin:&str,key:[u8;32],receipts:&Path,envelopes:&Path,p:&WitnessPolicy,terminal:&Anchor,custody:&Path,archive:&Path,c:&Custodian,m:&InventoryAnchor,a:&ArchiveAnchor)->Result<(ReceiptAnchor,Head),&'static str>{
 transact_inner(intents,i,pin,key,receipts,envelopes,p,terminal,custody,archive,c,m,a,&mut |_|{})
}
#[cfg(test)]
mod interruption {
 use super::*;
 use ed25519_dalek::{Signer,SigningKey};
 use std::{process::Command,time::{Instant,Duration},os::unix::process::ExitStatusExt};
 fn fixture(base:&Path)->(Intent,WitnessPolicy,Anchor,Custodian,InventoryAnchor,ArchiveAnchor,[u8;32]){
 let registry="a".repeat(64);let keys=[21,22,23].map(|x|SigningKey::from_bytes(&[x;32]).verifying_key().to_bytes());
 let p=WitnessPolicy::new(&registry,keys,&alchemical_201r::trust_pin(&registry,keys)).unwrap();
 let a=alchemical_201r::genesis(&p).unwrap();let k=SigningKey::from_bytes(&[31;32]).verifying_key().to_bytes();let c=Custodian::new(k,&alchemical_201r::custodian_pin(k)).unwrap();
 let custody=base.join("custody");let archive=base.join("archive");
 let m=alchemical_201r::observe_inventory(&custody,&registry).unwrap();let z=alchemical_201r::observe_archive(&archive,&c,&registry).unwrap();
 let receipt=alchemical_201r::issue(&p,&a,&custody,&archive,&c,&m,&z).unwrap();
 let sk=SigningKey::from_bytes(&[41;32]);let key=sk.verifying_key().to_bytes();let before=generation_genesis(&registry,&generation_trust(key)).unwrap();
 let mut envelope=Envelope{registry:registry.clone(),trust:before.trust.clone(),sequence:1,previous:before.head.clone(),receipt:Generation{count:receipt.observation.count,seal:receipt.seal.clone()},signature:String::new()};
 envelope.signature=hex::encode(sk.sign(&generation_message(&envelope)).to_bytes());
 let after=verify_link(&before,&envelope,&envelope.receipt,key).unwrap();
 let receipts_before=observe_receipts(&base.join("receipts"),&registry).unwrap();
 (Intent{before,after,receipts_before,receipt,envelope},p,a,c,m,z,key)
 }
 #[test]fn child(){
 let Ok(base)=std::env::var("NEON206_ROOT")else{return};let base=Path::new(&base);let stop=std::env::var("NEON206_STOP").unwrap();
 let (i,p,a,c,m,z,key)=fixture(base);let pin=intent_pin(&i);
 transact_inner(&base.join("intents"),&i,&pin,key,&base.join("receipts"),&base.join("envelopes"),&p,&a,&base.join("custody"),&base.join("archive"),&c,&m,&z,&mut |s|{if s==stop{fs::write(base.join("ready"),s).unwrap();loop{std::thread::park()}}}).unwrap();
 panic!("checkpoint not reached");
 }
 #[test]fn terminate(){
 let root=std::env::temp_dir().join(format!("neon206-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir(&root).unwrap();
 for (stage,class) in [("INTENT_SYNCED",Class::Reserved),("RECEIPT_SYNCED",Class::ReceiptOnly),("ENVELOPE_SYNCED",Class::Complete),("HISTORY_VERIFIED",Class::Complete)]{
 let base=root.join(stage);fs::create_dir(&base).unwrap();for d in ["custody","archive","intents","receipts","envelopes"]{fs::create_dir(base.join(d)).unwrap()}fs::write(base.join("custody/registry.jsonl"),b"").unwrap();
 let (i,p,a,c,m,z,key)=fixture(&base);let pin=intent_pin(&i);
 let mut child=Command::new(std::env::current_exe().unwrap()).args(["--exact","interruption::child","--nocapture"]).env("NEON206_ROOT",&base).env("NEON206_STOP",stage).spawn().unwrap();
 let deadline=Instant::now()+Duration::from_secs(30);
 loop{if fs::read(base.join("ready")).ok().as_deref()==Some(stage.as_bytes()){break}if child.try_wait().unwrap().is_some(){panic!("child exited before checkpoint")}if Instant::now()>=deadline{let _=child.kill();let _=child.wait();panic!("checkpoint timeout")}std::thread::sleep(Duration::from_millis(5));}
 child.kill().unwrap();assert_eq!(child.wait().unwrap().signal(),Some(9));
 let intents=base.join("intents");let receipts=base.join("receipts");let envelopes=base.join("envelopes");
 let lock=intents.join("transaction.lock");let ip=intents.join("00000001.intent.json");let bytes=fs::read(&ip).unwrap();
 let obs=reconcile(&intents,&i,&pin,key,&receipts,&envelopes).unwrap();assert_eq!(obs.classification,class);assert!(!obs.retry_authorized);assert!(!obs.mutation_authorized);assert_eq!(fs::read(&lock).unwrap(),pin.as_bytes());
 assert!(transact(&intents,&i,&pin,key,&receipts,&envelopes,&p,&a,&base.join("custody"),&base.join("archive"),&c,&m,&z).is_err());
 assert_eq!(fs::read(&ip).unwrap(),bytes);assert_eq!(fs::read(&lock).unwrap(),pin.as_bytes());assert_eq!(reconcile(&intents,&i,&pin,key,&receipts,&envelopes).unwrap(),obs);
 }
 fs::remove_dir_all(root).unwrap();
 }
}
