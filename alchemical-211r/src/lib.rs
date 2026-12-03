// ALCHEMICAL-210R: cooperative durable generation intent; read-only reconciliation. .dlw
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


#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Permit{pub intent:String,pub snapshot:String,pub generation:usize,pub checkpoint:String,pub challenge:String,pub trust:String,pub signature:String}
pub fn witness_pin(key:[u8;32])->String{hash(serde_json::json!(["ALCHEMICAL-209R:witness:v1",hex::encode(key)]).to_string().as_bytes())}
pub fn permit_message(p:&Permit)->Vec<u8>{serde_json::json!(["ALCHEMICAL-209R:permit:v1",p.intent,p.snapshot,p.generation,p.checkpoint,p.challenge,p.trust,"HOLD",false]).to_string().into_bytes()}
pub fn verify_permit(p:&Permit,key:[u8;32],trust:&str,intent:&str,snapshot:&str,generation:usize,checkpoint:&str,challenge:&str)->Result<(),&'static str>{
 use ed25519_dalek::{VerifyingKey,Signature};
 let digest=|s:&str|s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b));
 if witness_pin(key)!=trust||p.trust!=trust{return Err("WITNESS_TRUST")}
 if !digest(intent)||!digest(snapshot)||!digest(challenge)||generation==0||generation>8192||!["INTENT_SYNCED","RECEIPT_SYNCED","ENVELOPE_SYNCED","HISTORY_VERIFIED"].contains(&checkpoint){return Err("PERMIT_SHAPE")}
 if p.intent!=intent||p.snapshot!=snapshot||p.generation!=generation||p.checkpoint!=checkpoint||p.challenge!=challenge{return Err("PERMIT_CONTEXT")}
 let k=VerifyingKey::from_bytes(&key).map_err(|_|"WITNESS_KEY")?;if k.is_weak(){return Err("WITNESS_KEY")}
 let mut s=[0u8;64];hex::decode_to_slice(&p.signature,&mut s).map_err(|_|"PERMIT_WIRE")?;
 if hex::encode(s)!=p.signature{return Err("PERMIT_WIRE")}
 k.verify_strict(&permit_message(p),&Signature::from_bytes(&s)).map_err(|_|"PERMIT_SIGNATURE")
}


pub const CONSUMPTION_LIMIT:usize=4096;
// The slot depends on the trusted key and challenge, not on mutable context.
pub fn consumption_slot(trust:&str,challenge:&str)->String{
 hash(serde_json::json!(["ALCHEMICAL-210R:consumption:v1",trust,challenge]).to_string().as_bytes())
}
fn consume_permit(root:&Path,p:&Permit,key:[u8;32],trust:&str,intent:&str,snapshot:&str,generation:usize,checkpoint:&str,challenge:&str)->Result<String,&'static str>{
 verify_permit(p,key,trust,intent,snapshot,generation,checkpoint,challenge)?;
 let slot=consumption_slot(trust,challenge);
 let name=format!("{slot}.consumed.json");let bytes=wire(p)?;
 if bytes.len()>CONSUMPTION_LIMIT{return Err("CONSUMPTION_LIMIT")}
 create(root,&name,&bytes).map_err(|e|if e=="INTENT_REPLAY"{"PERMIT_REPLAY"}else{e})?;
 if capture(&root.join(&name),CONSUMPTION_LIMIT)?.as_deref()!=Some(bytes.as_slice()){return Err("CONSUMPTION_READBACK")}
 Ok(slot)
}


pub const CONSUMPTION_CAPACITY:usize=8192;
type ConsumptionEntries=std::collections::BTreeMap<String,String>;
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConsumptionAnchor{pub trust:String,pub count:usize,pub head:String}
fn consumption_anchor(trust:&str,e:&ConsumptionEntries)->ConsumptionAnchor{
 ConsumptionAnchor{trust:trust.into(),count:e.len(),head:hash(serde_json::json!(["ALCHEMICAL-211R:inventory:v1",trust,e]).to_string().as_bytes())}
}
fn scan_consumption(root:&Path,key:[u8;32],trust:&str)->Result<ConsumptionEntries,&'static str>{
 if witness_pin(key)!=trust{return Err("WITNESS_TRUST")}
 let m=fs::symlink_metadata(root).map_err(|_|"ROOT_HOLD")?;if !m.is_dir(){return Err("ROOT_HOLD")}
 let mut e=ConsumptionEntries::new();
 for (idx,item) in fs::read_dir(root).map_err(|_|"INVENTORY_READ")?.enumerate(){
 if idx>CONSUMPTION_CAPACITY{return Err("INVENTORY_CAPACITY")}
 let item=item.map_err(|_|"INVENTORY_READ")?;let name=item.file_name();let name=name.to_str().ok_or("INVENTORY_ENTRY")?;
 if name=="consumption.lock"{continue}
 if e.len()>=CONSUMPTION_CAPACITY{return Err("INVENTORY_CAPACITY")}
 let slot=name.strip_suffix(".consumed.json").ok_or("INVENTORY_ENTRY")?;
 let b=capture(&item.path(),CONSUMPTION_LIMIT)?.ok_or("INVENTORY_MISSING")?;
 let p:Permit=serde_json::from_slice(&b).map_err(|_|"PERMIT_WIRE")?;
 if wire(&p)?!=b{return Err("PERMIT_NONCANONICAL")}
 verify_permit(&p,key,trust,&p.intent,&p.snapshot,p.generation,&p.checkpoint,&p.challenge)?;
 if consumption_slot(trust,&p.challenge)!=slot{return Err("SLOT_MISMATCH")}
 e.insert(slot.into(),hash(&b));
 }
 let n=fs::symlink_metadata(root).map_err(|_|"ROOT_HOLD")?;
 if (m.dev(),m.ino(),m.mtime(),m.mtime_nsec(),m.ctime(),m.ctime_nsec())!=(n.dev(),n.ino(),n.mtime(),n.mtime_nsec(),n.ctime(),n.ctime_nsec()){return Err("INVENTORY_UNSTABLE")}
 Ok(e)
}
fn stable_consumption(root:&Path,key:[u8;32],trust:&str)->Result<ConsumptionEntries,&'static str>{
 let a=scan_consumption(root,key,trust)?;if a!=scan_consumption(root,key,trust)?||a!=scan_consumption(root,key,trust)?{return Err("INVENTORY_UNSTABLE")}Ok(a)
}
pub fn observe_consumption(root:&Path,key:[u8;32],trust:&str)->Result<ConsumptionAnchor,&'static str>{Ok(consumption_anchor(trust,&stable_consumption(root,key,trust)?))}
pub fn verify_consumption(root:&Path,key:[u8;32],external:&ConsumptionAnchor)->Result<(),&'static str>{
 if observe_consumption(root,key,&external.trust)?!=*external{return Err("INVENTORY_ANCHOR_MISMATCH")}Ok(())
}
pub fn consume_anchored(root:&Path,external:&ConsumptionAnchor,p:&Permit,key:[u8;32],intent:&str,snapshot:&str,generation:usize,checkpoint:&str,challenge:&str)->Result<ConsumptionAnchor,&'static str>{
 let trust=&external.trust;
 verify_permit(p,key,trust,intent,snapshot,generation,checkpoint,challenge)?;
 let start=stable_consumption(root,key,trust)?;
 if consumption_anchor(trust,&start)!=*external{return Err("INVENTORY_ANCHOR_MISMATCH")}
 let slot=consumption_slot(trust,challenge);
 if start.contains_key(&slot){return Err("PERMIT_REPLAY")}
 if start.len()>=CONSUMPTION_CAPACITY{return Err("INVENTORY_CAPACITY")}
 let dir=OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW).open(root).map_err(|_|"ROOT_HOLD")?;
 let lp=root.join("consumption.lock");let mut lock=OpenOptions::new().write(true).create_new(true).mode(0o600).open(&lp).map_err(|_|"LOCK_HOLD")?;
 lock.write_all(slot.as_bytes()).map_err(|_|"LOCK_HOLD")?;lock.sync_all().map_err(|_|"SYNC_HOLD")?;dir.sync_all().map_err(|_|"SYNC_HOLD")?;
 if stable_consumption(root,key,trust)?!=start{return Err("INVENTORY_ANCHOR_MISMATCH")}
 consume_permit(root,p,key,trust,intent,snapshot,generation,checkpoint,challenge)?;
 let mut expected=start;expected.insert(slot.clone(),hash(&wire(p)?));
 if stable_consumption(root,key,trust)?!=expected{return Err("INVENTORY_SUCCESSOR_MISMATCH")}
 let lm=lock.metadata().map_err(|_|"LOCK_HOLD")?;let pm=fs::symlink_metadata(&lp).map_err(|_|"LOCK_HOLD")?;
 if !pm.is_file()||pm.nlink()!=1||lm.dev()!=pm.dev()||lm.ino()!=pm.ino()||capture(&lp,64)?.as_deref()!=Some(slot.as_bytes()){return Err("LOCK_HOLD")}
 fs::remove_file(lp).map_err(|_|"RELEASE_HOLD")?;dir.sync_all().map_err(|_|"RELEASE_SYNC_UNCERTAIN")?;
 Ok(consumption_anchor(trust,&expected))
}

#[cfg(test)]
mod interruption {
 use super::*;
 use alchemical_201r::{trust_pin,genesis,custodian_pin,observe_inventory,observe_archive,prepare,message,ROLES,consume_conserved,Acknowledgment,acknowledgment_message,issue,verify_correspondence};
 use alchemical_187r::{Transition,genesis_anchor,scheduler_trust,epoch_message,encode_transition,observe_epoch_recovery,recovery_seal,WITNESSES};
 use ed25519_dalek::{Signer,SigningKey};
 use std::{process::Command,time::{Instant,Duration},os::unix::process::ExitStatusExt,collections::BTreeMap};
 fn fixture(base:&Path,target:usize)->(Intent,WitnessPolicy,Anchor,Custodian,InventoryAnchor,ArchiveAnchor,[u8;32]){
  let sk=[11,12,13].map(|x|SigningKey::from_bytes(&[x;32]));let keys=sk.each_ref().map(|k|k.verifying_key().to_bytes());
 let identity="a".repeat(64);let trust=scheduler_trust(&identity,keys);let g=genesis_anchor(&identity,keys,&trust).unwrap();
 let mut t=Transition{scheduler:identity.clone(),trust:trust.clone(),previous:g.head.clone(),from:0,to:90,signatures:Default::default()};
 t.signatures=std::array::from_fn(|j|hex::encode(sk[j].sign(&epoch_message(&t,WITNESSES[j])).to_bytes()));
 alchemical_187r::restore_scheduler(&identity,keys,&trust,b"",&g).unwrap();
 let pin=alchemical_187r::intent_pin(&alchemical_187r::plan_epoch(&t).unwrap());
 let registry="b".repeat(64);let wk=[21,22,23].map(|x|SigningKey::from_bytes(&[x;32]));let wkeys=wk.each_ref().map(|k|k.verifying_key().to_bytes());
 let p=WitnessPolicy::new(&registry,wkeys,&trust_pin(&registry,wkeys)).unwrap();
 let signer=SigningKey::from_bytes(&[31;32]);let key=signer.verifying_key().to_bytes();let ct=custodian_pin(key);let c=Custodian::new(key,&ct).unwrap();
 let root=base.join("evidence");let custody=base.join("custody");let archive=base.join("archive");
 for d in [&root,&custody,&archive]{fs::create_dir(d).unwrap();}
 let jp=custody.join("registry.jsonl");fs::write(&jp,b"").unwrap();
 let receipts=base.join("receipts");fs::create_dir(&receipts).unwrap();let mut ra=observe_receipts(&receipts,&registry).unwrap();
 let envelopes=base.join("envelopes");fs::create_dir(&envelopes).unwrap();let signer2=SigningKey::from_bytes(&[41;32]);let k2=signer2.verifying_key().to_bytes();let mut gh=generation_genesis(&registry,&generation_trust(k2)).unwrap();
 let intents=base.join("intents");fs::create_dir(&intents).unwrap();
 let mut a=genesis(&p).unwrap();let mut m=observe_inventory(&custody,&registry).unwrap();let mut z=observe_archive(&archive,&c,&registry).unwrap();
 let row=encode_transition(&t).unwrap();let mut publications=Vec::new();
 for (i,n) in [0,row.len()/2,row.len()].into_iter().take(target).enumerate(){
 fs::write(root.join("epoch.jsonl"),&row[..n]).unwrap();
 let receipt=observe_epoch_recovery(&root,&identity,keys,&trust,b"",&g,&t,&pin).unwrap();
 let original=fs::read(&jp).unwrap();let mut r=prepare(&p,&original,&a,&format!("{:064x}",i+1),&receipt,&recovery_seal(&receipt),&root,&identity,keys,&trust,b"",&g,&t,&pin).unwrap();
 r.signatures=std::array::from_fn(|j|hex::encode(wk[j].sign(&message(&r,ROLES[j])).to_bytes()));
 let next=consume_conserved(&p,&a,&r,&custody,&m,&root,&identity,keys,&trust,b"",&g,&t,&pin,&c,&archive,&z,&mut |publication|{publications.push(publication.clone());Ok(Acknowledgment{publication:publication.clone(),trust:ct.clone(),signature:hex::encode(signer.sign(&acknowledgment_message(publication,&ct)).to_bytes())})}).unwrap();
 (a,m,z)=next;
 let receipt=issue(&p,&a,&custody,&archive,&c,&m,&z).unwrap();
 let mut e=Envelope{registry:registry.clone(),trust:gh.trust.clone(),sequence:gh.count+1,previous:gh.head.clone(),receipt:Generation{count:receipt.observation.count,seal:receipt.seal.clone()},signature:String::new()};e.signature=hex::encode(signer2.sign(&generation_message(&e)).to_bytes());
 let after=verify_link(&gh,&e,&e.receipt,k2).unwrap();let intent=Intent{before:gh.clone(),after,receipts_before:ra.clone(),receipt,envelope:e};let ip=super::intent_pin(&intent);
 if i+1==target{return (intent,p,a,c,m,z,k2)}
 (ra,gh)=transact(&intents,&intent,&ip,k2,&receipts,&envelopes,&p,&a,&custody,&archive,&c,&m,&z).unwrap();
 assert_eq!(super::reconcile(&intents,&intent,&ip,k2,&receipts,&envelopes).unwrap().classification,Class::Complete);
 assert_eq!(verify_signed_history(&envelopes,&gh,k2,&receipts,&ra,&p,&a,&custody,&archive,&c,&m,&z),Ok(()));
 assert_eq!(verify_correspondence(&p,&a,&custody,&archive,&c,&m,&z).unwrap().count,i+1);
 assert!(fs::read(&jp).unwrap().starts_with(&original));
 }

 unreachable!("target outside fixture range")
 }
 fn snapshot(base:&Path)->BTreeMap<String,Vec<u8>>{
 let mut out=BTreeMap::new();
 for d in ["custody","archive","receipts","envelopes","intents","evidence"]{
 for entry in fs::read_dir(base.join(d)).unwrap(){let entry=entry.unwrap();if entry.file_type().unwrap().is_file(){out.insert(format!("{d}/{}",entry.file_name().to_string_lossy()),fs::read(entry.path()).unwrap());}}
 }out
 }
 #[test]fn child(){
 let Ok(base)=std::env::var("NEON211_ROOT")else{return};let base=Path::new(&base);let stop=std::env::var("NEON211_STOP").unwrap();let target:usize=std::env::var("NEON211_TARGET").unwrap().parse().unwrap();
 let challenge=std::env::var("NEON211_CHALLENGE").unwrap();let witness:[u8;32]=hex::decode(std::env::var("NEON211_PUBLIC").unwrap()).unwrap().try_into().unwrap();let trust=std::env::var("NEON211_TRUST").unwrap();
 let (i,p,a,c,m,z,key)=fixture(base,target);let pin=super::intent_pin(&i);
 fs::write(base.join("prepared.json"),serde_json::to_vec(&i).unwrap()).unwrap();
 fs::write(base.join("prepared"),b"READY").unwrap();
 let deadline=Instant::now()+Duration::from_secs(60);
 loop{if let Some(bytes)=capture(&base.join("permit"),4096).unwrap(){let permit:Permit=serde_json::from_slice(&bytes).unwrap();assert_eq!(wire(&permit).unwrap(),bytes);let before=snapshot(base);let commitment=hash(&serde_json::to_vec(&before).unwrap());let external:ConsumptionAnchor=serde_json::from_slice(&fs::read(base.join("external.json")).unwrap()).unwrap();assert_eq!(external.trust,trust);let next=consume_anchored(&base.join("consumed"),&external,&permit,witness,&pin,&commitment,target,&stop,&challenge).unwrap();fs::write(base.join("successor.json"),serde_json::to_vec(&next).unwrap()).unwrap();break}assert!(Instant::now()<deadline,"parent permit timeout");std::thread::sleep(Duration::from_millis(5));}
 transact_inner(&base.join("intents"),&i,&pin,key,&base.join("receipts"),&base.join("envelopes"),&p,&a,&base.join("custody"),&base.join("archive"),&c,&m,&z,&mut |s|{if s==stop{fs::write(base.join("ready"),s).unwrap();loop{std::thread::park()}}}).unwrap();panic!("checkpoint not reached");
 }
 #[test]fn replay_child(){
 let Ok(base)=std::env::var("NEON211_REPLAY_ROOT")else{return};let base=Path::new(&base);
 let key:[u8;32]=hex::decode(std::env::var("NEON211_PUBLIC").unwrap()).unwrap().try_into().unwrap();let trust=std::env::var("NEON211_TRUST").unwrap();
 let bytes=fs::read(base.join("permit")).unwrap();let p:Permit=serde_json::from_slice(&bytes).unwrap();
 assert_eq!(consume_permit(&base.join("consumed"),&p,key,&trust,&p.intent,&p.snapshot,p.generation,&p.checkpoint,&p.challenge),Err("PERMIT_REPLAY"));
 }
 #[test]fn terminate(){
 let root=std::env::temp_dir().join(format!("neon211-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir(&root).unwrap();
 let key=SigningKey::from_bytes(&[41;32]).verifying_key().to_bytes();
 let witness=SigningKey::from_bytes(&[51;32]);let public=witness.verifying_key().to_bytes();let trust=witness_pin(public);
 for target in 1..=3{
 for (stage,class) in [("INTENT_SYNCED",Class::Reserved),("RECEIPT_SYNCED",Class::ReceiptOnly),("ENVELOPE_SYNCED",Class::Complete),("HISTORY_VERIFIED",Class::Complete)]{
 let base=root.join(format!("{target}-{stage}"));fs::create_dir(&base).unwrap();fs::create_dir(base.join("consumed")).unwrap();
 let challenge=hash(format!("209R:{target}:{stage}:{}",base.display()).as_bytes());
 let mut child=Command::new(std::env::current_exe().unwrap()).args(["--exact","interruption::child","--nocapture"]).env("NEON211_ROOT",&base).env("NEON211_STOP",stage).env("NEON211_TARGET",target.to_string()).env("NEON211_CHALLENGE",&challenge).env("NEON211_PUBLIC",hex::encode(public)).env("NEON211_TRUST",&trust).spawn().unwrap();
 let deadline=Instant::now()+Duration::from_secs(60);
 loop{if fs::read(base.join("prepared")).ok().as_deref()==Some(b"READY"){break}if child.try_wait().unwrap().is_some(){panic!("child exited before preparation")}if Instant::now()>=deadline{let _=child.kill();let _=child.wait();panic!("preparation timeout")}std::thread::sleep(Duration::from_millis(5));}
 let prepared=fs::read(base.join("prepared.json")).unwrap();
 let i:Intent=serde_json::from_slice(&prepared).unwrap();let pin=super::intent_pin(&i);validate(&i,key).unwrap();
 assert_eq!(i.envelope.sequence,target);assert_eq!(i.receipt.observation.count,target);
 let prior=snapshot(&base);assert_eq!(snapshot(&base),prior);assert_eq!(snapshot(&base),prior);
 let parent_commitment=hash(&serde_json::to_vec(&prior).unwrap());
 let mut permit=Permit{intent:pin.clone(),snapshot:parent_commitment.clone(),generation:target,checkpoint:stage.into(),challenge:challenge.clone(),trust:trust.clone(),signature:String::new()};
 permit.signature=hex::encode(witness.sign(&permit_message(&permit)).to_bytes());
 assert_eq!(verify_permit(&permit,public,&trust,&pin,&parent_commitment,target,stage,&challenge),Ok(()));
 let other=if stage=="INTENT_SYNCED"{"RECEIPT_SYNCED"}else{"INTENT_SYNCED"};
 assert_eq!(verify_permit(&permit,public,&trust,&pin,&parent_commitment,target,other,&challenge),Err("PERMIT_CONTEXT"));
 assert_eq!(verify_permit(&permit,public,&trust,&pin,&parent_commitment,target+1,stage,&challenge),Err("PERMIT_CONTEXT"));
 assert_eq!(verify_permit(&permit,public,&trust,&pin,&"0".repeat(64),target,stage,&challenge),Err("PERMIT_CONTEXT"));
 assert_eq!(verify_permit(&permit,public,&trust,&pin,&parent_commitment,target,stage,&"0".repeat(64)),Err("PERMIT_CONTEXT"));
 let mut bad=permit.clone();bad.signature="0".repeat(128);
 assert_eq!(verify_permit(&bad,public,&trust,&pin,&parent_commitment,target,stage,&challenge),Err("PERMIT_SIGNATURE"));
 let empty=observe_consumption(&base.join("consumed"),public,&trust).unwrap();fs::write(base.join("external.json"),serde_json::to_vec(&empty).unwrap()).unwrap();
 let permit_bytes=wire(&permit).unwrap();create(&base,"permit.tmp",&permit_bytes).unwrap();fs::rename(base.join("permit.tmp"),base.join("permit")).unwrap();
 let deadline=Instant::now()+Duration::from_secs(60);
 loop{if fs::read(base.join("ready")).ok().as_deref()==Some(stage.as_bytes()){break}if child.try_wait().unwrap().is_some(){panic!("child exited before checkpoint")}if Instant::now()>=deadline{let _=child.kill();let _=child.wait();panic!("checkpoint timeout")}std::thread::sleep(Duration::from_millis(5));}
 child.kill().unwrap();assert_eq!(child.wait().unwrap().signal(),Some(9));
 let consumed=base.join("consumed");let slot=consumption_slot(&trust,&challenge);let marker=consumed.join(format!("{slot}.consumed.json"));
 let external:ConsumptionAnchor=serde_json::from_slice(&fs::read(base.join("successor.json")).unwrap()).unwrap();
 let mut expected=ConsumptionEntries::new();expected.insert(slot.clone(),hash(&permit_bytes));assert_eq!(external,consumption_anchor(&trust,&expected));assert_eq!(verify_consumption(&consumed,public,&external),Ok(()));
 assert_eq!(consume_anchored(&consumed,&empty,&permit,public,&pin,&parent_commitment,target,stage,&challenge),Err("INVENTORY_ANCHOR_MISMATCH"));
 assert_eq!(consume_anchored(&consumed,&external,&permit,public,&pin,&parent_commitment,target,stage,&challenge),Err("PERMIT_REPLAY"));
 assert_eq!(fs::read(&marker).unwrap(),permit_bytes);
 assert_eq!(consume_permit(&consumed,&permit,public,&trust,&pin,&parent_commitment,target,stage,&challenge),Err("PERMIT_REPLAY"));
 let mut substituted=permit.clone();substituted.checkpoint=other.into();substituted.signature=hex::encode(witness.sign(&permit_message(&substituted)).to_bytes());
 assert_eq!(consume_permit(&consumed,&substituted,public,&trust,&pin,&parent_commitment,target,other,&challenge),Err("PERMIT_REPLAY"));
 let result=Command::new(std::env::current_exe().unwrap()).args(["--exact","interruption::replay_child","--nocapture"]).env("NEON211_REPLAY_ROOT",&base).env("NEON211_PUBLIC",hex::encode(public)).env("NEON211_TRUST",&trust).status().unwrap();
 assert!(result.success());assert_eq!(fs::read(&marker).unwrap(),permit_bytes);
 fs::remove_file(&marker).unwrap();
 assert_eq!(consume_anchored(&consumed,&external,&permit,public,&pin,&parent_commitment,target,stage,&challenge),Err("INVENTORY_ANCHOR_MISMATCH"));assert!(!marker.exists());
 fs::write(&marker,&permit_bytes).unwrap();
 let changed=wire(&substituted).unwrap();fs::write(&marker,&changed).unwrap();
 assert_eq!(verify_consumption(&consumed,public,&external),Err("INVENTORY_ANCHOR_MISMATCH"));
 fs::write(&marker,&permit_bytes).unwrap();assert_eq!(verify_consumption(&consumed,public,&external),Ok(()));
 assert_eq!(fs::read(base.join("permit")).unwrap(),permit_bytes);
 assert_eq!(fs::read(base.join("prepared.json")).unwrap(),prepared);
 assert_eq!(hash(&serde_json::to_vec(&prior).unwrap()),parent_commitment);
 let after=snapshot(&base);for (name,bytes) in &prior{assert_eq!(after.get(name),Some(bytes),"{name} changed")}
 let intents=base.join("intents");let receipts=base.join("receipts");let envelopes=base.join("envelopes");
 let obs=super::reconcile(&intents,&i,&pin,key,&receipts,&envelopes).unwrap();assert_eq!(obs.classification,class);assert!(!obs.retry_authorized);assert!(!obs.mutation_authorized);
 assert_eq!(fs::read(intents.join("transaction.lock")).unwrap(),pin.as_bytes());
 assert_eq!(snapshot(&base),after);assert_eq!(super::reconcile(&intents,&i,&pin,key,&receipts,&envelopes).unwrap(),obs);
 println!("generation {target} checkpoint {stage}: {:?}; {} preexisting artifacts conserved",obs.classification,prior.len());
 }}
 fs::remove_dir_all(root).unwrap();
 }
}
