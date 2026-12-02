// ALCHEMICAL-203R: bounded cooperative archive conservation. .dlw
pub use alchemical_201r::{reconstruct,RECEIPT_LIMIT};
pub use alchemical_201r::{issue,verify,seal,SealedCorrespondence,Anchor,InventoryAnchor,ArchiveAnchor,WitnessPolicy,Custodian};
use serde::{Serialize,Deserialize};
use sha2::{Sha256,Digest};
use std::{collections::BTreeMap,fs::{self,OpenOptions},io::{Read,Write},path::Path,os::unix::fs::{MetadataExt,OpenOptionsExt}};
pub const CAPACITY_RECEIPTS:usize=8192;
pub type ReceiptEntries=BTreeMap<String,String>;
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReceiptAnchor{pub registry:String,pub count:usize,pub head:String}
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
fn digest(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))}
fn anchor(registry:&str,e:&ReceiptEntries)->ReceiptAnchor{ReceiptAnchor{registry:registry.into(),count:e.len(),head:hash(serde_json::json!(["ALCHEMICAL-202R:archive:v1",registry,e]).to_string().as_bytes())}}
fn scan(root:&Path,registry:&str)->Result<ReceiptEntries,&'static str>{
 if !digest(registry){return Err("REGISTRY_ID")}
 let a=fs::symlink_metadata(root).map_err(|_|"ROOT_HOLD")?;if !a.is_dir(){return Err("ROOT_HOLD")}
 let mut entries=ReceiptEntries::new();
 for (i,item) in fs::read_dir(root).map_err(|_|"ARCHIVE_READ")?.enumerate(){
 if i>CAPACITY_RECEIPTS{return Err("ARCHIVE_CAPACITY")}
 let item=item.map_err(|_|"ARCHIVE_READ")?;let name=item.file_name();let name=name.to_str().ok_or("ARCHIVE_ENTRY")?;
 if name=="receipt.lock"{continue}
 if entries.len()>=CAPACITY_RECEIPTS{return Err("ARCHIVE_CAPACITY")}
 let pin=name.strip_suffix(".receipt.json").ok_or("ARCHIVE_ENTRY")?;if !digest(pin){return Err("ARCHIVE_ENTRY")}
 let f=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(item.path()).map_err(|_|"READ_HOLD")?;
 let m=f.metadata().map_err(|_|"IDENTITY_HOLD")?;if !m.is_file()||m.nlink()!=1{return Err("IDENTITY_HOLD")}
 let mut b=Vec::new();(&f).take((RECEIPT_LIMIT+1)as u64).read_to_end(&mut b).map_err(|_|"READ_HOLD")?;if b.len()>RECEIPT_LIMIT{return Err("RECEIPT_LIMIT")}
 let n=fs::symlink_metadata(item.path()).map_err(|_|"IDENTITY_HOLD")?;
 if !n.is_file()||n.nlink()!=1||(m.dev(),m.ino(),m.len(),m.mtime(),m.mtime_nsec(),m.ctime(),m.ctime_nsec())!=(n.dev(),n.ino(),n.len(),n.mtime(),n.mtime_nsec(),n.ctime(),n.ctime_nsec())||n.len()!=b.len()as u64{return Err("UNSTABLE_RECEIPT")}
 let r:SealedCorrespondence=serde_json::from_slice(&b).map_err(|_|"RECEIPT_INVALID")?;
 let mut canonical=serde_json::to_vec(&r).map_err(|_|"RECEIPT_INVALID")?;canonical.push(10);
 if canonical!=b{return Err("RECEIPT_NONCANONICAL")}
 if r.schema!="ALCHEMICAL-200R:v1"||r.seal!=pin||seal(&r.observation)!=pin{return Err("SEAL_MISMATCH")}
 if r.observation.authority!="HOLD"||r.observation.mutation_authorized||r.observation.markers.registry!=registry||r.observation.archive.registry!=registry||r.observation.count!=r.observation.registry.count||r.observation.count!=r.observation.markers.count||r.observation.count!=r.observation.archive.count{return Err("RECEIPT_SHAPE")}
 entries.insert(pin.into(),hash(&b));
 }
 let z=fs::symlink_metadata(root).map_err(|_|"ROOT_HOLD")?;
 if (a.dev(),a.ino(),a.mtime(),a.mtime_nsec(),a.ctime(),a.ctime_nsec())!=(z.dev(),z.ino(),z.mtime(),z.mtime_nsec(),z.ctime(),z.ctime_nsec()){return Err("UNSTABLE_ARCHIVE")}Ok(entries)
}
fn stable(root:&Path,registry:&str)->Result<ReceiptEntries,&'static str>{let a=scan(root,registry)?;if a!=scan(root,registry)?||a!=scan(root,registry)?{return Err("UNSTABLE_ARCHIVE")}Ok(a)}
pub fn observe_receipts(root:&Path,registry:&str)->Result<ReceiptAnchor,&'static str>{Ok(anchor(registry,&stable(root,registry)?))}
pub fn verify_receipts(root:&Path,external:&ReceiptAnchor)->Result<(),&'static str>{if observe_receipts(root,&external.registry)?!=*external{return Err("ARCHIVE_ANCHOR_MISMATCH")}Ok(())}
fn persist_conserved(root:&Path,external:&ReceiptAnchor,r:&SealedCorrespondence,pin:&str,p:&WitnessPolicy,terminal:&Anchor,custody:&Path,archive:&Path,c:&Custodian,m:&InventoryAnchor,a:&ArchiveAnchor)->Result<ReceiptAnchor,&'static str>{
 verify(r,pin,p,terminal,custody,archive,c,m,a)?;
 if m.registry!=external.registry{return Err("REGISTRY_ID")}
 verify_receipts(root,external)?;
 let dir=OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW).open(root).map_err(|_|"ROOT_HOLD")?;
 let lp=root.join("receipt.lock");let mut lock=OpenOptions::new().write(true).create_new(true).mode(0o600).open(&lp).map_err(|_|"LOCK_HOLD")?;
 lock.write_all(pin.as_bytes()).map_err(|_|"LOCK_HOLD")?;lock.sync_all().map_err(|_|"SYNC_HOLD")?;dir.sync_all().map_err(|_|"SYNC_HOLD")?;
 let mut prior=stable(root,&external.registry)?;if anchor(&external.registry,&prior)!=*external{return Err("ARCHIVE_ANCHOR_MISMATCH")}
 if prior.len()>=CAPACITY_RECEIPTS{return Err("ARCHIVE_CAPACITY")}if prior.contains_key(pin){return Err("RECEIPT_REPLAY")}
 let mut wire=serde_json::to_vec(r).map_err(|_|"RECEIPT_INVALID")?;wire.push(10);
 alchemical_201r::persist(root,r,pin,p,terminal,custody,archive,c,m,a)?;
 prior.insert(pin.into(),hash(&wire));if stable(root,&external.registry)?!=prior{return Err("ARCHIVE_SUCCESSOR_MISMATCH")}
 let result=anchor(&external.registry,&prior);
 let lm=lock.metadata().map_err(|_|"LOCK_HOLD")?;let pm=fs::symlink_metadata(&lp).map_err(|_|"LOCK_HOLD")?;
 if !pm.is_file()||pm.nlink()!=1||lm.dev()!=pm.dev()||lm.ino()!=pm.ino(){return Err("LOCK_HOLD")}
 fs::remove_file(lp).map_err(|_|"RELEASE_HOLD")?;dir.sync_all().map_err(|_|"RELEASE_SYNC_UNCERTAIN")?;Ok(result)
}

use alchemical_201r::{Record,Marker,Publication,Acknowledgment,Correspondence,Entries,genesis,replay,publication_slot,read_archived_ack,LIMIT};
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
pub struct Generation{pub count:usize,pub seal:String}
fn read_bounded(path:&Path,limit:usize)->Result<Vec<u8>,&'static str>{
 let f=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(path).map_err(|_|"READ_HOLD")?;
 let m=f.metadata().map_err(|_|"IDENTITY_HOLD")?;if !m.is_file()||m.nlink()!=1{return Err("IDENTITY_HOLD")}
 let mut b=Vec::new();(&f).take((limit+1)as u64).read_to_end(&mut b).map_err(|_|"READ_HOLD")?;
 if b.len()>limit{return Err("EVIDENCE_LIMIT")}
 let n=fs::symlink_metadata(path).map_err(|_|"IDENTITY_HOLD")?;
 if !n.is_file()||n.nlink()!=1||(m.dev(),m.ino(),m.len(),m.mtime(),m.mtime_nsec(),m.ctime(),m.ctime_nsec())!=(n.dev(),n.ino(),n.len(),n.mtime(),n.mtime_nsec(),n.ctime(),n.ctime_nsec())||n.len()!=b.len()as u64{return Err("UNSTABLE_EVIDENCE")}Ok(b)
}
fn marker_anchor(registry:&str,e:&Entries)->InventoryAnchor{InventoryAnchor{registry:registry.into(),count:e.len(),head:hash(serde_json::json!(["ALCHEMICAL-193R:inventory:v1",registry,e]).to_string().as_bytes())}}
fn ack_anchor(registry:&str,trust:&str,e:&Entries)->ArchiveAnchor{ArchiveAnchor{registry:registry.into(),trust:trust.into(),count:e.len(),head:hash(serde_json::json!(["ALCHEMICAL-197R:archive:v1",registry,trust,e]).to_string().as_bytes())}}
fn canonical<T:Serialize>(v:&T)->Result<Vec<u8>,&'static str>{let mut b=serde_json::to_vec(v).map_err(|_|"WIRE")?;b.push(10);Ok(b)}
pub fn verify_order(g:&[Generation])->Result<(),&'static str>{if g.windows(2).any(|w|w[0].count>=w[1].count){return Err("GENERATION_ORDER")}Ok(())}
pub fn verify_generations(root:&Path,external:&ReceiptAnchor,p:&WitnessPolicy,terminal:&Anchor,custody:&Path,archive:&Path,c:&Custodian,m:&InventoryAnchor,a:&ArchiveAnchor)->Result<Vec<Generation>,&'static str>{
 let final_observation=alchemical_201r::verify_correspondence(p,terminal,custody,archive,c,m,a)?;
 if external.registry!=m.registry{return Err("REGISTRY_ID")}
 let entries=stable(root,&external.registry)?;if anchor(&external.registry,&entries)!=*external{return Err("ARCHIVE_ANCHOR_MISMATCH")}
 let mut wanted=BTreeMap::new();
 for (pin,d) in &entries{
 let b=read_bounded(&root.join(format!("{pin}.receipt.json")),RECEIPT_LIMIT)?;
 if hash(&b)!=*d{return Err("UNSTABLE_RECEIPT")}
 let r:SealedCorrespondence=serde_json::from_slice(&b).map_err(|_|"RECEIPT_INVALID")?;
 if r.observation.count>terminal.count||wanted.insert(r.observation.count,r).is_some(){return Err("GENERATION_ORDER")}
 }
 let bytes=read_bounded(&custody.join("registry.jsonl"),LIMIT)?;replay(p,&bytes,terminal)?;
 let mut prior=genesis(p)?;let mut markers=Entries::new();let mut acks=Entries::new();let mut generations=Vec::new();
 let check=|j:&Anchor,markers:&Entries,acks:&Entries,g:&mut Vec<Generation>|->Result<(),&'static str>{
 if let Some(r)=wanted.get(&j.count){
 let observation=Correspondence{count:j.count,registry:j.clone(),markers:marker_anchor(&m.registry,markers),archive:ack_anchor(&m.registry,&a.trust,acks),authority:"HOLD".into(),mutation_authorized:false};
 if observation!=r.observation{return Err("GENERATION_PREFIX_MISMATCH")}
 g.push(Generation{count:j.count,seal:r.seal.clone()});
 }Ok(())};
 check(&prior,&markers,&acks,&mut generations)?;
 for row in bytes.split_inclusive(|b|*b==10){
 let r:Record=serde_json::from_slice(row).map_err(|_|"ROW_INVALID")?;
 let next=Anchor{count:r.sequence,head:r.head.clone()};
 let marker=Marker{registry:r.registry.clone(),nonce:r.nonce.clone(),challenge:r.challenge.clone(),before:prior.clone(),after:next.clone(),row_sha256:hash(row),authority:"HOLD".into()};
 let wire=canonical(&marker)?;
 if read_bounded(&custody.join(format!("{}.consumed",r.nonce)),4096)?!=wire{return Err("MARKER_CORRESPONDENCE")}
 let before=marker_anchor(&m.registry,&markers);markers.insert(r.nonce.clone(),hash(&wire));
 let publication=Publication{registry:r.registry,challenge:r.challenge,registry_before:prior,registry_after:next.clone(),inventory_before:before,inventory_after:marker_anchor(&m.registry,&markers)};
 let ack:Acknowledgment=read_archived_ack(archive,c,&publication)?;
 acks.insert(publication_slot(&publication)?,hash(&canonical(&ack)?));prior=next;check(&prior,&markers,&acks,&mut generations)?;
 }
 if generations.len()!=wanted.len()||marker_anchor(&m.registry,&markers)!=*m||ack_anchor(&m.registry,&a.trust,&acks)!=*a{return Err("GENERATION_PREFIX_MISMATCH")}
 verify_order(&generations)?;
 if stable(root,&external.registry)?!=entries||alchemical_201r::verify_correspondence(p,terminal,custody,archive,c,m,a)?!=final_observation{return Err("GENERATION_UNSTABLE")}
 Ok(generations)
}
pub fn persist_generation(root:&Path,external:&ReceiptAnchor,r:&SealedCorrespondence,pin:&str,p:&WitnessPolicy,terminal:&Anchor,custody:&Path,archive:&Path,c:&Custodian,m:&InventoryAnchor,a:&ArchiveAnchor)->Result<ReceiptAnchor,&'static str>{
 let g=verify_generations(root,external,p,terminal,custody,archive,c,m,a)?;
 if g.last().map_or(false,|last|last.count>=r.observation.count){return Err("GENERATION_ORDER")}
 let next=persist_conserved(root,external,r,pin,p,terminal,custody,archive,c,m,a)?;
 verify_generations(root,&next,p,terminal,custody,archive,c,m,a)?;Ok(next)
}
