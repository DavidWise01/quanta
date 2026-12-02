// ALCHEMICAL-198R: cooperative persistent consumption, no recovery authority. .dlw
#![cfg(target_os="linux")]
pub use alchemical_190r::*;
use alchemical_187r::{EpochAnchor,Transition};
use std::{fs::{self,File,OpenOptions},io::{Read,Write,Seek,SeekFrom},path::Path,os::unix::fs::{OpenOptionsExt,MetadataExt}};
use serde::{Serialize,Deserialize};
use sha2::{Sha256,Digest};
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
fn digest(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Marker{pub registry:String,pub nonce:String,pub challenge:String,pub before:Anchor,pub after:Anchor,pub row_sha256:String,pub authority:String}
fn same(path:&Path,f:&File)->Result<(),&'static str>{
 let a=fs::symlink_metadata(path).map_err(|_|"IDENTITY_HOLD")?;let b=f.metadata().map_err(|_|"IDENTITY_HOLD")?;
 if !a.is_file()||!b.is_file()||a.nlink()!=1||b.nlink()!=1||a.dev()!=b.dev()||a.ino()!=b.ino(){return Err("IDENTITY_HOLD")}Ok(())
}
fn read(f:&mut File)->Result<Vec<u8>,&'static str>{
 f.seek(SeekFrom::Start(0)).map_err(|_|"READ_HOLD")?;
 let mut b=Vec::new();f.take((LIMIT+1)as u64).read_to_end(&mut b).map_err(|_|"READ_HOLD")?;
 if b.len()>LIMIT{return Err("REGISTRY_LIMIT")}Ok(b)
}
fn exclusive(path:&Path,exists:&'static str)->Result<File,&'static str>{
 OpenOptions::new().write(true).create_new(true).mode(0o600).custom_flags(libc::O_NOFOLLOW|libc::O_CLOEXEC).open(path).map_err(|e|if e.kind()==std::io::ErrorKind::AlreadyExists{exists}else{"CREATE_HOLD"})
}
// Cooperating writers must use the same private, stable directory for this registry.
// Marker survives success and every later failure; no automatic repair or retry.
fn consume_persistent(p:&WitnessPolicy,starting:&Anchor,r:&Record,custody:&Path,root:&Path,identity:&str,keys:[[u8;32];3],trust:&str,before:&[u8],epoch_anchor:&EpochAnchor,t:&Transition,pin:&str)->Result<Anchor,&'static str>{
 consume_inner(p,starting,r,custody,root,identity,keys,trust,before,epoch_anchor,t,pin,&mut |_|{},None,&mut |_|Err("ACK_MISSING"),None,None,None).map(|x|x.0)
}
fn consume_inner(p:&WitnessPolicy,starting:&Anchor,r:&Record,custody:&Path,root:&Path,identity:&str,keys:[[u8;32];3],trust:&str,before:&[u8],epoch_anchor:&EpochAnchor,t:&Transition,pin:&str,checkpoint:&mut dyn FnMut(&str),expected_inventory:Option<&InventoryAnchor>,acknowledge:&mut dyn FnMut(&Publication)->Result<Acknowledgment,&'static str>,policy:Option<&Custodian>,archive:Option<&Path>,expected_archive:Option<&ArchiveAnchor>)->Result<(Anchor,InventoryAnchor,ArchiveAnchor),&'static str>{
 if !digest(&r.nonce)||!digest(&r.registry){return Err("NONCE_INVALID")}
 let dir=OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW|libc::O_CLOEXEC).open(custody).map_err(|_|"ROOT_HOLD")?;
 let jp=custody.join("registry.jsonl");let lp=custody.join("registry.lock");
 let mp=custody.join(format!("{}.consumed",r.nonce));
 match fs::symlink_metadata(&mp){Ok(_)=>return Err("PERSISTENT_REPLAY"),Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},Err(_)=>return Err("MARKER_HOLD")}
 let mut f=OpenOptions::new().read(true).append(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK|libc::O_CLOEXEC).open(&jp).map_err(|_|"REGISTRY_HOLD")?;
 same(&jp,&f)?;let original=read(&mut f)?;
 let (row,next)=authorize(p,&original,starting,r,root,identity,keys,trust,before,epoch_anchor,t,pin)?;
 let mut lock=exclusive(&lp,"LOCK_HOLD")?;lock.write_all(r.challenge.as_bytes()).map_err(|_|"LOCK_HOLD")?;lock.sync_all().map_err(|_|"SYNC_HOLD")?;dir.sync_all().map_err(|_|"SYNC_HOLD")?;
 same(&jp,&f)?;if read(&mut f)?!=original{return Err("STARTING_INVENTORY_CHANGED")}
 let prior=observe_entries(custody,&r.registry)?;
 if let Some(expected)=expected_inventory{if inventory_anchor(&r.registry,&prior)!=*expected{return Err("INVENTORY_ANCHOR_MISMATCH")}}
 if prior.len()>=MARKER_CAPACITY{return Err("MARKER_CAPACITY")}
 // Legacy interruption fixtures stop before acknowledgment; public path always pins archive.
 let archive_prior=match (archive,policy,expected_archive){
 (Some(path),Some(c),Some(expected))=>{let entries=observe_archive_entries(path,c,&r.registry)?;if archive_anchor(c,&r.registry,&entries)!=*expected{return Err("ARCHIVE_ANCHOR_MISMATCH")}if entries.len()>=ACK_CAPACITY{return Err("ACK_CAPACITY")}reconcile_history(p,&original,starting,custody,path,c,&r.registry,&prior,&entries)?;Some(entries)},
 (None,None,None)=>None,_=>return Err("ARCHIVE_POLICY_MISSING")};
 let mut marker=exclusive(&mp,"PERSISTENT_REPLAY")?;
 let m=Marker{registry:r.registry.clone(),nonce:r.nonce.clone(),challenge:r.challenge.clone(),before:starting.clone(),after:next.clone(),row_sha256:hash(&row),authority:"HOLD".into()};
 let mut wire=serde_json::to_vec(&m).map_err(|_|"MARKER_WIRE")?;wire.push(10);
 marker.write_all(&wire).map_err(|_|"MARKER_HOLD")?;marker.sync_all().map_err(|_|"SYNC_HOLD")?;dir.sync_all().map_err(|_|"SYNC_HOLD")?;
 checkpoint("RESERVED");
 same(&jp,&f)?;if read(&mut f)?!=original{return Err("STARTING_INVENTORY_CHANGED")}
 f.write_all(&row).map_err(|_|"APPEND_HOLD")?;f.sync_all().map_err(|_|"SYNC_HOLD")?;
 checkpoint("APPENDED");
 same(&jp,&f)?;let observed=read(&mut f)?;
 if observed.len()!=original.len()+row.len()||!observed.starts_with(&original)||observed[original.len()..]!=row{return Err("READBACK_MISMATCH")}
 replay(p,&observed,&next)?;same(&mp,&marker)?;same(&lp,&lock)?;
 let successor=observe_entries(custody,&r.registry)?;
 let successor_anchor=verify_exact_successor(&r.registry,&prior,&successor,&r.nonce,&hash(&wire))?;
 if capture(&mp,MARKER_LIMIT)?.as_deref()!=Some(wire.as_slice()){return Err("MARKER_READBACK_MISMATCH")}
 let publication=Publication{registry:r.registry.clone(),challenge:r.challenge.clone(),registry_before:starting.clone(),registry_after:next.clone(),inventory_before:inventory_anchor(&r.registry,&prior),inventory_after:successor_anchor.clone()};
 let custodian=policy.ok_or("ACK_MISSING")?;
 let ack=acknowledge(&publication)?;
 verify_ack(custodian,&publication,&ack)?;
 let archive=archive.ok_or("ARCHIVE_MISSING")?;
 let archive_prior=archive_prior.ok_or("ARCHIVE_POLICY_MISSING")?;
 if observe_archive_entries(archive,custodian,&r.registry)?!=archive_prior{return Err("ARCHIVE_START_CHANGED")}
 let archive_digest=persist_ack(archive,custodian,&publication,&ack)?;
 let mut expected_successor=archive_prior.clone();
 if expected_successor.insert(publication_slot(&publication)?,archive_digest).is_some(){return Err("PUBLICATION_REPLAY")}
 if observe_archive_entries(archive,custodian,&r.registry)?!=expected_successor{return Err("ARCHIVE_SUCCESSOR_MISMATCH")}
 let archive_successor=archive_anchor(custodian,&r.registry,&expected_successor);
 checkpoint("ACK_ARCHIVED");
 // Recheck all local evidence after external interaction, before release.
 if observe_entries(custody,&r.registry)?!=successor{return Err("POST_ACK_INVENTORY_CHANGED")}
 same(&jp,&f)?;if read(&mut f)?!=observed{return Err("POST_ACK_REGISTRY_CHANGED")}
 if capture(&mp,MARKER_LIMIT)?.as_deref()!=Some(wire.as_slice()){return Err("MARKER_READBACK_MISMATCH")}
 same(&lp,&lock)?;if capture(&lp,4096)?.as_deref()!=Some(r.challenge.as_bytes()){return Err("LOCK_READBACK_MISMATCH")}
 if read_archived_ack(archive,custodian,&publication)?!=ack{return Err("ACK_ARCHIVE_CHANGED")}
 if observe_archive_entries(archive,custodian,&r.registry)?!=expected_successor{return Err("ARCHIVE_SUCCESSOR_MISMATCH")}
 reconcile_history(p,&observed,&next,custody,archive,custodian,&r.registry,&successor,&expected_successor)?;
 fs::remove_file(&lp).map_err(|_|"RELEASE_HOLD")?;dir.sync_all().map_err(|_|"RELEASE_SYNC_UNCERTAIN")?;
 Ok((next,successor_anchor,archive_successor))
}

#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
pub enum ConsumptionClass{Original,Partial{matching_bytes:usize},Complete,Divergent}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
pub struct Reconciliation{pub classification:ConsumptionClass,pub marker:String,pub lock:String,pub observed_sha256:String,pub observed_bytes:usize,pub authority:String,pub retry_authorized:bool,pub mutation_authorized:bool}
fn capture(path:&Path,limit:usize)->Result<Option<Vec<u8>>,&'static str>{
 let mut f=match OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK|libc::O_CLOEXEC).open(path){Ok(f)=>f,Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok(None),Err(_)=>return Err("READ_HOLD")};
 same(path,&f)?;let m=f.metadata().map_err(|_|"IDENTITY_HOLD")?;
 let mut b=Vec::new();(&mut f).take((limit+1)as u64).read_to_end(&mut b).map_err(|_|"READ_HOLD")?;
 if b.len()>limit{return Err("EVIDENCE_LIMIT")}
 same(path,&f)?;let n=f.metadata().map_err(|_|"IDENTITY_HOLD")?;
 if m.len()!=n.len()||m.mtime()!=n.mtime()||m.mtime_nsec()!=n.mtime_nsec()||m.ctime()!=n.ctime()||m.ctime_nsec()!=n.ctime_nsec()||n.len()!=b.len()as u64{return Err("UNSTABLE_EVIDENCE")}
 Ok(Some(b))
}
fn status(b:&Option<Vec<u8>>,expected:&[u8])->String{match b{None=>"MISSING",Some(v) if v==expected=>"EXACT",_=>"UNEXPECTED"}.into()}
// Caller retains original registry and signed proposal; reconstruct using fresh source evidence.
pub fn reconcile(p:&WitnessPolicy,starting:&Anchor,original:&[u8],r:&Record,custody:&Path,root:&Path,identity:&str,keys:[[u8;32];3],trust:&str,before:&[u8],epoch_anchor:&EpochAnchor,t:&Transition,pin:&str)->Result<Reconciliation,&'static str>{
 let (row,next)=authorize(p,original,starting,r,root,identity,keys,trust,before,epoch_anchor,t,pin)?;
 let m=Marker{registry:r.registry.clone(),nonce:r.nonce.clone(),challenge:r.challenge.clone(),before:starting.clone(),after:next.clone(),row_sha256:hash(&row),authority:"HOLD".into()};
 let mut wire=serde_json::to_vec(&m).map_err(|_|"MARKER_WIRE")?;wire.push(10);
 let jp=custody.join("registry.jsonl");let mp=custody.join(format!("{}.consumed",r.nonce));let lp=custody.join("registry.lock");
 let pass=||->Result<_,&'static str>{Ok((capture(&jp,LIMIT)?.ok_or("REGISTRY_MISSING")?,capture(&mp,4096)?,capture(&lp,4096)?))};
 let a=pass()?;let b=pass()?;if a!=b{return Err("UNSTABLE_EVIDENCE")}
 let classification=if a.0==original{ConsumptionClass::Original}else if let Some(tail)=a.0.strip_prefix(original){
 if tail==row{replay(p,&a.0,&next)?;ConsumptionClass::Complete}else if row.starts_with(tail){ConsumptionClass::Partial{matching_bytes:tail.len()}}else{ConsumptionClass::Divergent}
 }else{ConsumptionClass::Divergent};
 let result=Reconciliation{classification,marker:status(&a.1,&wire),lock:status(&a.2,r.challenge.as_bytes()),observed_sha256:hash(&a.0),observed_bytes:a.0.len(),authority:"HOLD".into(),retry_authorized:false,mutation_authorized:false};
 if a!=pass()?{return Err("UNSTABLE_EVIDENCE")}Ok(result)
}
#[cfg(test)]
mod interruption{
 use super::*;use alchemical_187r::{genesis_anchor,scheduler_trust,epoch_message,observe_epoch_recovery,recovery_seal,WITNESSES};
 use ed25519_dalek::{SigningKey,Signer};
 use std::{process::Command,time::{Instant,Duration},os::unix::process::ExitStatusExt};
 struct Fixture{identity:String,keys:[[u8;32];3],trust:String,g:EpochAnchor,t:Transition,pin:String,p:WitnessPolicy,a:Anchor,r:Record}
 fn fixture(base:&Path)->Fixture{
 let sk=[11,12,13].map(|x|SigningKey::from_bytes(&[x;32]));let keys=sk.each_ref().map(|k|k.verifying_key().to_bytes());
 let identity="a".repeat(64);let trust=scheduler_trust(&identity,keys);let g=genesis_anchor(&identity,keys,&trust).unwrap();
 let mut t=Transition{scheduler:identity.clone(),trust:trust.clone(),previous:g.head.clone(),from:0,to:90,signatures:Default::default()};
 t.signatures=std::array::from_fn(|j|hex::encode(sk[j].sign(&epoch_message(&t,WITNESSES[j])).to_bytes()));
 // Independently reconstruct intent using a fresh process-local scheduler only once.
 let i=alchemical_187r::restore_scheduler(&identity,keys,&trust,b"",&g);
 assert!(i.is_ok()||i==Err("SCHEDULER_INITIALIZED"));
 let pin=alchemical_187r::intent_pin(&alchemical_187r::plan_epoch(&t).unwrap());
 let registry="b".repeat(64);let wk=[21,22,23].map(|x|SigningKey::from_bytes(&[x;32]));let wkeys=wk.each_ref().map(|k|k.verifying_key().to_bytes());
 let p=WitnessPolicy::new(&registry,wkeys,&trust_pin(&registry,wkeys)).unwrap();let a=genesis(&p).unwrap();
 let root=base.join("evidence");let receipt=observe_epoch_recovery(&root,&identity,keys,&trust,b"",&g,&t,&pin).unwrap();
 let mut r=prepare(&p,b"",&a,&"1".repeat(64),&receipt,&recovery_seal(&receipt),&root,&identity,keys,&trust,b"",&g,&t,&pin).unwrap();
 r.signatures=std::array::from_fn(|j|hex::encode(wk[j].sign(&message(&r,ROLES[j])).to_bytes()));
 Fixture{identity,keys,trust,g,t,pin,p,a,r}
 }
 #[test]fn child(){
 let Ok(base)=std::env::var("NEON192_ROOT")else{return};let base=Path::new(&base);let stop=std::env::var("NEON192_STOP").unwrap();let x=fixture(base);
 consume_inner(&x.p,&x.a,&x.r,&base.join("custody"),&base.join("evidence"),&x.identity,x.keys,&x.trust,b"",&x.g,&x.t,&x.pin,&mut |s|{if s==stop{fs::write(base.join("ready"),s).unwrap();loop{std::thread::park()}}},None,&mut |_|Err("ACK_MISSING"),None,None,None).unwrap();panic!("checkpoint not reached");
 }
 #[test]fn interrupted_markers(){
 let top=std::env::temp_dir().join(format!("neon192-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir(&top).unwrap();
 for stage in ["RESERVED","APPENDED"]{
 let base=top.join(stage);fs::create_dir(&base).unwrap();let root=base.join("evidence");let custody=base.join("custody");fs::create_dir(&root).unwrap();fs::create_dir(&custody).unwrap();fs::write(root.join("epoch.jsonl"),b"").unwrap();let jp=custody.join("registry.jsonl");fs::write(&jp,b"").unwrap();
 let x=fixture(&base);let mut child=Command::new(std::env::current_exe().unwrap()).args(["--exact","interruption::child","--nocapture"]).env("NEON192_ROOT",&base).env("NEON192_STOP",stage).spawn().unwrap();
 let deadline=Instant::now()+Duration::from_secs(30);loop{if fs::read(base.join("ready")).ok().as_deref()==Some(stage.as_bytes()){break}if child.try_wait().unwrap().is_some(){panic!("early exit")}if Instant::now()>=deadline{let _=child.kill();let _=child.wait();panic!("timeout")}std::thread::sleep(Duration::from_millis(5));}
 child.kill().unwrap();assert_eq!(child.wait().unwrap().signal(),Some(9));
 let mp=custody.join(format!("{}.consumed",x.r.nonce));let retained=fs::read(&mp).unwrap();let original=fs::read(&jp).unwrap();
 let observe=||reconcile(&x.p,&x.a,b"",&x.r,&custody,&root,&x.identity,x.keys,&x.trust,b"",&x.g,&x.t,&x.pin);
 let z=observe().unwrap();assert_eq!(z.classification,if stage=="RESERVED"{ConsumptionClass::Original}else{ConsumptionClass::Complete});assert_eq!(z.marker,"EXACT");assert_eq!(z.lock,"EXACT");assert!(!z.retry_authorized);assert!(!z.mutation_authorized);
 assert_eq!(consume_persistent(&x.p,&x.a,&x.r,&custody,&root,&x.identity,x.keys,&x.trust,b"",&x.g,&x.t,&x.pin),Err("PERSISTENT_REPLAY"));
 assert_eq!(fs::read(&mp).unwrap(),retained);assert_eq!(fs::read(&jp).unwrap(),original);
 fs::write(&mp,b"altered").unwrap();assert_eq!(observe().unwrap().marker,"UNEXPECTED");
 }
 fs::remove_dir_all(top).unwrap();
 }
}

pub const MARKER_CAPACITY:usize=8192;
pub const MARKER_LIMIT:usize=4096;
pub const DIRECTORY_ENTRY_LIMIT:usize=MARKER_CAPACITY+2;
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InventoryAnchor{pub registry:String,pub count:usize,pub head:String}
pub type Entries=std::collections::BTreeMap<String,String>;
fn inventory_pass(custody:&Path,registry:&str)->Result<Entries,&'static str>{
 if !digest(registry){return Err("REGISTRY_ID")}
 let root=fs::symlink_metadata(custody).map_err(|_|"ROOT_HOLD")?;
 if !root.is_dir(){return Err("ROOT_HOLD")}
 let mut entries=std::collections::BTreeMap::new();
 for (index,item) in fs::read_dir(custody).map_err(|_|"INVENTORY_READ")?.enumerate(){
 if index>=DIRECTORY_ENTRY_LIMIT{return Err("DIRECTORY_CAPACITY")}
 let item=item.map_err(|_|"INVENTORY_READ")?;let name=item.file_name();let name=name.to_str().ok_or("ENTRY_NAME")?;
 if name=="registry.jsonl"||name=="registry.lock"{continue}
 let nonce=name.strip_suffix(".consumed").ok_or("UNEXPECTED_ENTRY")?;
 if !digest(nonce){return Err("NONCE_INVALID")}
 if entries.len()>=MARKER_CAPACITY{return Err("MARKER_CAPACITY")}
 let bytes=capture(&item.path(),MARKER_LIMIT)?.ok_or("MARKER_MISSING")?;
 let m:Marker=serde_json::from_slice(&bytes).map_err(|_|"MARKER_INVALID")?;
 let mut canonical=serde_json::to_vec(&m).map_err(|_|"MARKER_INVALID")?;canonical.push(10);
 if canonical!=bytes||m.registry!=registry||m.nonce!=nonce||m.authority!="HOLD"||!digest(&m.challenge)||!digest(&m.row_sha256)||!digest(&m.before.head)||!digest(&m.after.head)||m.before.count.checked_add(1)!=Some(m.after.count)||m.after.count>CAPACITY{return Err("MARKER_INVALID")}
 entries.insert(nonce.to_owned(),hash(&bytes));
 }
 let end=fs::symlink_metadata(custody).map_err(|_|"ROOT_HOLD")?;
 if (root.dev(),root.ino(),root.mtime(),root.mtime_nsec(),root.ctime(),root.ctime_nsec())!=(end.dev(),end.ino(),end.mtime(),end.mtime_nsec(),end.ctime(),end.ctime_nsec()){return Err("UNSTABLE_INVENTORY")}
 Ok(entries)
}
fn inventory_anchor(registry:&str,entries:&Entries)->InventoryAnchor{
 let head=hash(serde_json::json!(["ALCHEMICAL-193R:inventory:v1",registry,entries]).to_string().as_bytes());
 InventoryAnchor{registry:registry.into(),count:entries.len(),head}
}
fn observe_entries(custody:&Path,registry:&str)->Result<Entries,&'static str>{
 let a=inventory_pass(custody,registry)?;if a!=inventory_pass(custody,registry)?||a!=inventory_pass(custody,registry)?{return Err("UNSTABLE_INVENTORY")}Ok(a)
}
pub fn observe_inventory(custody:&Path,registry:&str)->Result<InventoryAnchor,&'static str>{
 Ok(inventory_anchor(registry,&observe_entries(custody,registry)?))
}
pub fn verify_exact_successor(registry:&str,prior:&Entries,successor:&Entries,nonce:&str,expected_digest:&str)->Result<InventoryAnchor,&'static str>{
 if !digest(registry)||!digest(nonce)||!digest(expected_digest)||prior.iter().chain(successor).any(|(k,v)|!digest(k)||!digest(v)){return Err("INVENTORY_SHAPE")}
 if prior.len()>=MARKER_CAPACITY{return Err("MARKER_CAPACITY")}
 if prior.contains_key(nonce){return Err("PERSISTENT_REPLAY")}
 if successor.len()!=prior.len()+1{return Err("SUCCESSOR_COUNT_MISMATCH")}
 if prior.iter().any(|(k,v)|successor.get(k)!=Some(v)){return Err("HISTORICAL_MARKER_CHANGED")}
 if successor.get(nonce).map(String::as_str)!=Some(expected_digest){return Err("SUCCESSOR_MARKER_MISMATCH")}
 Ok(inventory_anchor(registry,successor))
}
pub fn verify_inventory(custody:&Path,registry:&str,expected:&InventoryAnchor)->Result<(),&'static str>{
 if observe_inventory(custody,registry)?!=*expected{return Err("INVENTORY_ANCHOR_MISMATCH")}Ok(())
}
// External anchor is mandatory for this interface; cooperating writers must all use it.
pub fn consume_conserved(p:&WitnessPolicy,starting:&Anchor,r:&Record,custody:&Path,expected:&InventoryAnchor,root:&Path,identity:&str,keys:[[u8;32];3],trust:&str,before:&[u8],epoch_anchor:&EpochAnchor,t:&Transition,pin:&str,custodian:&Custodian,archive:&Path,expected_archive:&ArchiveAnchor,acknowledge:&mut dyn FnMut(&Publication)->Result<Acknowledgment,&'static str>)->Result<(Anchor,InventoryAnchor,ArchiveAnchor),&'static str>{
 verify_archive(archive,custodian,&r.registry,expected_archive)?;
 verify_inventory(custody,&r.registry,expected)?;
 if expected.count>=MARKER_CAPACITY{return Err("MARKER_CAPACITY")}
 consume_inner(p,starting,r,custody,root,identity,keys,trust,before,epoch_anchor,t,pin,&mut |_|{},Some(expected),acknowledge,Some(custodian),Some(archive),Some(expected_archive))
}

use ed25519_dalek::{VerifyingKey,Signature};
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Publication{
 pub registry:String,pub challenge:String,
 pub registry_before:Anchor,pub registry_after:Anchor,
 pub inventory_before:InventoryAnchor,pub inventory_after:InventoryAnchor
}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Acknowledgment{pub publication:Publication,pub trust:String,pub signature:String}
pub struct Custodian{key:VerifyingKey,trust:String}
pub fn custodian_pin(key:[u8;32])->String{
 hash(serde_json::json!(["ALCHEMICAL-195R:custodian:v1",hex::encode(key)]).to_string().as_bytes())
}
impl Custodian{
 pub fn new(key:[u8;32],external:&str)->Result<Self,&'static str>{
 if custodian_pin(key)!=external{return Err("CUSTODIAN_PIN_MISMATCH")}
 let key=VerifyingKey::from_bytes(&key).map_err(|_|"CUSTODIAN_KEY_INVALID")?;
 if key.is_weak(){return Err("CUSTODIAN_KEY_WEAK")}
 Ok(Self{key,trust:external.into()})
 }
}
pub fn acknowledgment_message(p:&Publication,trust:&str)->Vec<u8>{
 serde_json::json!(["ALCHEMICAL-195R:publication:v1",p,trust,"HOLD",false]).to_string().into_bytes()
}
pub fn verify_ack(c:&Custodian,expected:&Publication,ack:&Acknowledgment)->Result<(),&'static str>{
 if &ack.publication!=expected{return Err("ACK_PUBLICATION_MISMATCH")}
 if ack.trust!=c.trust{return Err("ACK_TRUST_MISMATCH")}
 let mut bytes=[0u8;64];if ack.signature.len()!=128{return Err("ACK_SIGNATURE_WIRE")}
 hex::decode_to_slice(&ack.signature,&mut bytes).map_err(|_|"ACK_SIGNATURE_WIRE")?;
 if hex::encode(bytes)!=ack.signature{return Err("ACK_SIGNATURE_WIRE")}
 c.key.verify_strict(&acknowledgment_message(expected,&c.trust),&Signature::from_bytes(&bytes)).map_err(|_|"ACK_SIGNATURE_INVALID")
}

pub const ACK_LIMIT:usize=8192;
pub fn publication_id(p:&Publication)->String{
 hash(serde_json::json!(["ALCHEMICAL-196R:publication-id:v1",p]).to_string().as_bytes())
}
// Stable registry/challenge identity, independent of changes to proposed heads.
pub fn publication_slot(p:&Publication)->Result<String,&'static str>{
 if !digest(&p.registry)||!digest(&p.challenge){return Err("PUBLICATION_ID")}
 Ok(hash(serde_json::json!(["ALCHEMICAL-196R:slot:v1",p.registry,p.challenge]).to_string().as_bytes()))
}
fn ack_wire(ack:&Acknowledgment)->Result<Vec<u8>,&'static str>{
 let mut b=serde_json::to_vec(ack).map_err(|_|"ACK_WIRE")?;b.push(10);
 if b.len()>ACK_LIMIT{return Err("ACK_LIMIT")}Ok(b)
}
pub fn read_archived_ack(archive:&Path,c:&Custodian,p:&Publication)->Result<Acknowledgment,&'static str>{
 let path=archive.join(format!("{}.ack.json",publication_slot(p)?));
 let bytes=capture(&path,ACK_LIMIT)?.ok_or("ACK_ARCHIVE_MISSING")?;
 let ack:Acknowledgment=serde_json::from_slice(&bytes).map_err(|_|"ACK_ARCHIVE_INVALID")?;
 if ack_wire(&ack)?!=bytes{return Err("ACK_ARCHIVE_NONCANONICAL")}
 verify_ack(c,p,&ack)?;Ok(ack)
}
// Cooperative private archive. A failed create/write/sync is never repaired automatically.
fn persist_ack(archive:&Path,c:&Custodian,p:&Publication,ack:&Acknowledgment)->Result<String,&'static str>{
 verify_ack(c,p,ack)?;
 let slot=publication_slot(p)?;let path=archive.join(format!("{slot}.ack.json"));
 let dir=OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW|libc::O_CLOEXEC).open(archive).map_err(|_|"ACK_ARCHIVE_HOLD")?;
 let bytes=ack_wire(ack)?;
 let mut f=exclusive(&path,"PUBLICATION_REPLAY")?;
 f.write_all(&bytes).map_err(|_|"ACK_ARCHIVE_WRITE_HOLD")?;
 f.sync_all().map_err(|_|"ACK_ARCHIVE_SYNC_HOLD")?;
 dir.sync_all().map_err(|_|"ACK_DIRECTORY_SYNC_HOLD")?;
 same(&path,&f)?;
 if capture(&path,ACK_LIMIT)?.as_deref()!=Some(bytes.as_slice()){return Err("ACK_ARCHIVE_CHANGED")}
 if read_archived_ack(archive,c,p)?!=*ack{return Err("ACK_ARCHIVE_CHANGED")}
 Ok(hash(&bytes))
}

pub const ACK_CAPACITY:usize=8192;
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArchiveAnchor{pub registry:String,pub trust:String,pub count:usize,pub head:String}
fn archive_anchor(c:&Custodian,registry:&str,entries:&Entries)->ArchiveAnchor{
 ArchiveAnchor{registry:registry.into(),trust:c.trust.clone(),count:entries.len(),head:hash(serde_json::json!(["ALCHEMICAL-197R:archive:v1",registry,c.trust,entries]).to_string().as_bytes())}
}
fn archive_pass(archive:&Path,c:&Custodian,registry:&str)->Result<Entries,&'static str>{
 if !digest(registry){return Err("REGISTRY_ID")}
 let root=fs::symlink_metadata(archive).map_err(|_|"ARCHIVE_ROOT_HOLD")?;
 if !root.is_dir(){return Err("ARCHIVE_ROOT_HOLD")}
 let mut entries=Entries::new();
 for (i,item) in fs::read_dir(archive).map_err(|_|"ARCHIVE_READ")?.enumerate(){
 if i>=ACK_CAPACITY{return Err("ACK_CAPACITY")}
 let item=item.map_err(|_|"ARCHIVE_READ")?;let name=item.file_name();let name=name.to_str().ok_or("ARCHIVE_ENTRY")?;
 let slot=name.strip_suffix(".ack.json").ok_or("ARCHIVE_ENTRY")?;
 if !digest(slot){return Err("ARCHIVE_ENTRY")}
 let bytes=capture(&item.path(),ACK_LIMIT)?.ok_or("ACK_ARCHIVE_MISSING")?;
 let ack:Acknowledgment=serde_json::from_slice(&bytes).map_err(|_|"ACK_ARCHIVE_INVALID")?;
 if ack_wire(&ack)?!=bytes{return Err("ACK_ARCHIVE_NONCANONICAL")}
 if ack.publication.registry!=registry||publication_slot(&ack.publication)?!=slot{return Err("ARCHIVE_SLOT_MISMATCH")}
 verify_ack(c,&ack.publication,&ack)?;
 entries.insert(slot.into(),hash(&bytes));
 }
 let end=fs::symlink_metadata(archive).map_err(|_|"ARCHIVE_ROOT_HOLD")?;
 if (root.dev(),root.ino(),root.mtime(),root.mtime_nsec(),root.ctime(),root.ctime_nsec())!=(end.dev(),end.ino(),end.mtime(),end.mtime_nsec(),end.ctime(),end.ctime_nsec()){return Err("UNSTABLE_ARCHIVE")}
 Ok(entries)
}
fn observe_archive_entries(archive:&Path,c:&Custodian,registry:&str)->Result<Entries,&'static str>{
 let a=archive_pass(archive,c,registry)?;if a!=archive_pass(archive,c,registry)?||a!=archive_pass(archive,c,registry)?{return Err("UNSTABLE_ARCHIVE")}Ok(a)
}
pub fn observe_archive(archive:&Path,c:&Custodian,registry:&str)->Result<ArchiveAnchor,&'static str>{
 Ok(archive_anchor(c,registry,&observe_archive_entries(archive,c,registry)?))
}
pub fn verify_archive(archive:&Path,c:&Custodian,registry:&str,external:&ArchiveAnchor)->Result<(),&'static str>{
 if observe_archive(archive,c,registry)?!=*external{return Err("ARCHIVE_ANCHOR_MISMATCH")}Ok(())
}

#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
pub struct Correspondence{pub count:usize,pub registry:Anchor,pub markers:InventoryAnchor,pub archive:ArchiveAnchor,pub authority:String,pub mutation_authorized:bool}
fn reconcile_history(p:&WitnessPolicy,bytes:&[u8],terminal:&Anchor,custody:&Path,archive:&Path,c:&Custodian,registry:&str,markers:&Entries,acks:&Entries)->Result<Correspondence,&'static str>{
 replay(p,bytes,terminal)?;
 if markers.len()!=terminal.count||acks.len()!=terminal.count{return Err("CORRESPONDENCE_COUNT")}
 let mut prior=genesis(p)?;let mut seen=Entries::new();let mut publications=Entries::new();
 for row in bytes.split_inclusive(|b|*b==10){
 let r:Record=serde_json::from_slice(row).map_err(|_|"ROW_INVALID")?;
 if r.registry!=registry{return Err("CORRESPONDENCE_REGISTRY")}
 let next=Anchor{count:r.sequence,head:r.head.clone()};
 let marker=Marker{registry:registry.into(),nonce:r.nonce.clone(),challenge:r.challenge.clone(),before:prior.clone(),after:next.clone(),row_sha256:hash(row),authority:"HOLD".into()};
 let mut wire=serde_json::to_vec(&marker).map_err(|_|"MARKER_WIRE")?;wire.push(10);
 let md=hash(&wire);
 if markers.get(&r.nonce)!=Some(&md)||capture(&custody.join(format!("{}.consumed",r.nonce)),MARKER_LIMIT)?.as_deref()!=Some(wire.as_slice()){return Err("MARKER_CORRESPONDENCE")}
 let ib=inventory_anchor(registry,&seen);
 if seen.insert(r.nonce.clone(),md).is_some(){return Err("MARKER_REPLAY")}
 let publication=Publication{registry:registry.into(),challenge:r.challenge.clone(),registry_before:prior,registry_after:next.clone(),inventory_before:ib,inventory_after:inventory_anchor(registry,&seen)};
 let slot=publication_slot(&publication)?;
 let ack=read_archived_ack(archive,c,&publication)?;
 let ad=hash(&ack_wire(&ack)?);
 if acks.get(&slot)!=Some(&ad)||publications.insert(slot,ad).is_some(){return Err("ACK_CORRESPONDENCE")}
 prior=next;
 }
 if &seen!=markers||&publications!=acks{return Err("ORPHAN_EVIDENCE")}
 if observe_entries(custody,registry)?!=*markers||observe_archive_entries(archive,c,registry)?!=*acks||capture(&custody.join("registry.jsonl"),LIMIT)?.as_deref()!=Some(bytes){return Err("CORRESPONDENCE_UNSTABLE")}
 Ok(Correspondence{count:terminal.count,registry:terminal.clone(),markers:inventory_anchor(registry,markers),archive:archive_anchor(c,registry,acks),authority:"HOLD".into(),mutation_authorized:false})
}
pub fn verify_correspondence(p:&WitnessPolicy,terminal:&Anchor,custody:&Path,archive:&Path,c:&Custodian,markers:&InventoryAnchor,acks:&ArchiveAnchor)->Result<Correspondence,&'static str>{
 let registry=&markers.registry;
 let bytes=capture(&custody.join("registry.jsonl"),LIMIT)?.ok_or("REGISTRY_MISSING")?;
 let m=observe_entries(custody,registry)?;let a=observe_archive_entries(archive,c,registry)?;
 if inventory_anchor(registry,&m)!=*markers{return Err("INVENTORY_ANCHOR_MISMATCH")}
 if archive_anchor(c,registry,&a)!=*acks{return Err("ARCHIVE_ANCHOR_MISMATCH")}
 reconcile_history(p,&bytes,terminal,custody,archive,c,registry,&m,&a)
}
