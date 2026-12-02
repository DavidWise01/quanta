// ALCHEMICAL-202R: bounded cooperative archive conservation. .dlw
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
pub fn persist_conserved(root:&Path,external:&ReceiptAnchor,r:&SealedCorrespondence,pin:&str,p:&WitnessPolicy,terminal:&Anchor,custody:&Path,archive:&Path,c:&Custodian,m:&InventoryAnchor,a:&ArchiveAnchor)->Result<ReceiptAnchor,&'static str>{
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
