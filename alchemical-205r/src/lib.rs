// ALCHEMICAL-205R: cooperative durable generation intent; read-only reconciliation. .dlw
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
pub fn transact(intents:&Path,i:&Intent,pin:&str,key:[u8;32],receipts:&Path,envelopes:&Path,p:&WitnessPolicy,terminal:&Anchor,custody:&Path,archive:&Path,c:&Custodian,m:&InventoryAnchor,a:&ArchiveAnchor)->Result<(ReceiptAnchor,Head),&'static str>{
 validate(i,key)?;if intent_pin(i)!=pin{return Err("INTENT_PIN_MISMATCH")}
 alchemical_201r::verify(&i.receipt,&i.receipt.seal,p,terminal,custody,archive,c,m,a)?;
 verify_signed_history(envelopes,&i.before,key,receipts,&i.receipts_before,p,terminal,custody,archive,c,m,a)?;
 let dir=OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW).open(intents).map_err(|_|"ROOT_HOLD")?;
 let lp=intents.join("transaction.lock");let mut lock=OpenOptions::new().write(true).create_new(true).mode(0o600).open(&lp).map_err(|_|"LOCK_HOLD")?;
 lock.write_all(pin.as_bytes()).map_err(|_|"LOCK_HOLD")?;lock.sync_all().map_err(|_|"SYNC_HOLD")?;dir.sync_all().map_err(|_|"SYNC_HOLD")?;
 verify_signed_history(envelopes,&i.before,key,receipts,&i.receipts_before,p,terminal,custody,archive,c,m,a)?;
 create(intents,&format!("{:08}.intent.json",i.envelope.sequence),&wire(i)?)?;
 let ra=alchemical_204r::persist_generation(receipts,&i.receipts_before,&i.receipt,&i.receipt.seal,p,terminal,custody,archive,c,m,a)?;
 let head=alchemical_204r::append_signed(envelopes,&i.before,&i.envelope,key,receipts,&ra,p,terminal,custody,archive,c,m,a)?;
 if head!=i.after||reconcile(intents,i,pin,key,receipts,envelopes)?.classification!=Class::Complete{return Err("TRANSACTION_HOLD")}
 verify_signed_history(envelopes,&head,key,receipts,&ra,p,terminal,custody,archive,c,m,a)?;
 let lm=lock.metadata().map_err(|_|"LOCK_HOLD")?;let pm=fs::symlink_metadata(&lp).map_err(|_|"LOCK_HOLD")?;
 if !pm.is_file()||pm.nlink()!=1||lm.dev()!=pm.dev()||lm.ino()!=pm.ino()||capture(&lp,64)?.as_deref()!=Some(pin.as_bytes()){return Err("LOCK_HOLD")}
 fs::remove_file(lp).map_err(|_|"RELEASE_HOLD")?;dir.sync_all().map_err(|_|"RELEASE_SYNC_UNCERTAIN")?;
 Ok((ra,head))
}
