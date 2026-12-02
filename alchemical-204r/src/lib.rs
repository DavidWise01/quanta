// ALCHEMICAL-204R: signed generation sidecars; cooperative append-only custody. .dlw
pub use alchemical_203r::*;
use serde::{Serialize,Deserialize};
use sha2::{Digest,Sha256};
use ed25519_dalek::{VerifyingKey,Signature};
use std::{fs::{self,OpenOptions},io::{Read,Write},path::Path,os::unix::fs::{MetadataExt,OpenOptionsExt}};
pub const GENERATION_CAPACITY:usize=8192;
pub const ENVELOPE_LIMIT:usize=4096;
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Head{pub registry:String,pub trust:String,pub count:usize,pub head:String}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Envelope{pub registry:String,pub trust:String,pub sequence:usize,pub previous:String,pub receipt:Generation,pub signature:String}
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
fn digest(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))}
pub fn generation_trust(key:[u8;32])->String{hash(serde_json::json!(["ALCHEMICAL-204R:trust:v1",hex::encode(key)]).to_string().as_bytes())}
pub fn generation_genesis(registry:&str,trust:&str)->Result<Head,&'static str>{
 if !digest(registry)||!digest(trust){return Err("IDENTITY")}
 Ok(Head{registry:registry.into(),trust:trust.into(),count:0,head:hash(serde_json::json!(["ALCHEMICAL-204R:genesis:v1",registry,trust]).to_string().as_bytes())})
}
pub fn generation_message(e:&Envelope)->Vec<u8>{serde_json::json!(["ALCHEMICAL-204R:signature:v1",e.registry,e.trust,e.sequence,e.previous,e.receipt,"HOLD",false]).to_string().into_bytes()}
fn wire(e:&Envelope)->Result<Vec<u8>,&'static str>{let mut b=serde_json::to_vec(e).map_err(|_|"WIRE")?;b.push(10);if b.len()>ENVELOPE_LIMIT{return Err("ENVELOPE_LIMIT")}Ok(b)}
pub fn verify_link(before:&Head,e:&Envelope,expected:&Generation,key:[u8;32])->Result<Head,&'static str>{
 if generation_trust(key)!=before.trust||e.trust!=before.trust||e.registry!=before.registry{return Err("TRUST_MISMATCH")}
 if before.count>=GENERATION_CAPACITY||e.sequence!=before.count+1||e.previous!=before.head{return Err("PREDECESSOR_MISMATCH")}
 if &e.receipt!=expected||!digest(&expected.seal){return Err("RECEIPT_MISMATCH")}
 let k=VerifyingKey::from_bytes(&key).map_err(|_|"KEY_INVALID")?;if k.is_weak(){return Err("KEY_INVALID")}
 let mut sig=[0u8;64];hex::decode_to_slice(&e.signature,&mut sig).map_err(|_|"SIGNATURE_WIRE")?;
 if hex::encode(sig)!=e.signature{return Err("SIGNATURE_WIRE")}
 k.verify_strict(&generation_message(e),&Signature::from_bytes(&sig)).map_err(|_|"SIGNATURE_INVALID")?;
 Ok(Head{registry:before.registry.clone(),trust:before.trust.clone(),count:e.sequence,head:hash(&wire(e)?)})
}
fn capture(root:&Path,count:usize)->Result<Envelope,&'static str>{
 let path=root.join(format!("{count:08}.generation.json"));
 let f=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(&path).map_err(|_|"GENERATION_MISSING")?;
 let m=f.metadata().map_err(|_|"READ_HOLD")?;if !m.is_file()||m.nlink()!=1{return Err("IDENTITY_HOLD")}
 let mut b=Vec::new();(&f).take((ENVELOPE_LIMIT+1)as u64).read_to_end(&mut b).map_err(|_|"READ_HOLD")?;
 let n=fs::symlink_metadata(&path).map_err(|_|"IDENTITY_HOLD")?;
 if !n.is_file()||n.nlink()!=1||(m.dev(),m.ino(),m.len(),m.mtime(),m.mtime_nsec(),m.ctime(),m.ctime_nsec())!=(n.dev(),n.ino(),n.len(),n.mtime(),n.mtime_nsec(),n.ctime(),n.ctime_nsec())||n.len()!=b.len()as u64{return Err("UNSTABLE")}
 if b.len()>ENVELOPE_LIMIT{return Err("ENVELOPE_LIMIT")}
 let e:Envelope=serde_json::from_slice(&b).map_err(|_|"WIRE")?;if wire(&e)?!=b{return Err("NONCANONICAL")}Ok(e)
}
fn replay(root:&Path,registry:&str,key:[u8;32],g:&[Generation])->Result<Head,&'static str>{
 if g.len()>GENERATION_CAPACITY{return Err("CAPACITY")}verify_order(g)?;
 let md=fs::symlink_metadata(root).map_err(|_|"ROOT_HOLD")?;if !md.is_dir(){return Err("ROOT_HOLD")}
 let mut entries=0usize;
 for entry in fs::read_dir(root).map_err(|_|"READ_HOLD")?{let entry=entry.map_err(|_|"READ_HOLD")?;if entry.file_name()=="generation.lock"{continue}entries+=1;if entries>g.len(){return Err("ORPHAN_ENVELOPE")}}
 if entries!=g.len(){return Err("GENERATION_MISSING")}
 let mut h=generation_genesis(registry,&generation_trust(key))?;
 for (i,r) in g.iter().enumerate(){h=verify_link(&h,&capture(root,i+1)?,r,key)?;}
 Ok(h)
}
pub fn verify_signed_history(root:&Path,external:&Head,key:[u8;32],receipts:&Path,ra:&ReceiptAnchor,p:&WitnessPolicy,terminal:&Anchor,custody:&Path,archive:&Path,c:&Custodian,m:&InventoryAnchor,a:&ArchiveAnchor)->Result<(),&'static str>{
 let g=verify_generations(receipts,ra,p,terminal,custody,archive,c,m,a)?;
 if external.registry!=ra.registry{return Err("REGISTRY_ID")}
 if replay(root,&ra.registry,key,&g)?!=*external||replay(root,&ra.registry,key,&g)?!=*external{return Err("HEAD_MISMATCH")}Ok(())
}
// The receipt archive is already one generation ahead. No receipt bytes are rewritten.
pub fn append_signed(root:&Path,external:&Head,e:&Envelope,key:[u8;32],receipts:&Path,ra:&ReceiptAnchor,p:&WitnessPolicy,terminal:&Anchor,custody:&Path,archive:&Path,c:&Custodian,m:&InventoryAnchor,a:&ArchiveAnchor)->Result<Head,&'static str>{
 let g=verify_generations(receipts,ra,p,terminal,custody,archive,c,m,a)?;
 if external.registry!=ra.registry||g.len()!=external.count.checked_add(1).ok_or("CAPACITY")?{return Err("GENERATION_COUNT")}
 let dir=OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW).open(root).map_err(|_|"ROOT_HOLD")?;
 let lp=root.join("generation.lock");let mut lock=OpenOptions::new().write(true).create_new(true).mode(0o600).open(&lp).map_err(|_|"LOCK_HOLD")?;
 lock.write_all(external.head.as_bytes()).map_err(|_|"LOCK_HOLD")?;lock.sync_all().map_err(|_|"SYNC_HOLD")?;dir.sync_all().map_err(|_|"SYNC_HOLD")?;
 if replay(root,&ra.registry,key,&g[..g.len()-1])?!=*external{return Err("HEAD_MISMATCH")}
 let next=verify_link(external,e,g.last().ok_or("GENERATION_COUNT")?,key)?;
 let path=root.join(format!("{:08}.generation.json",e.sequence));let mut f=OpenOptions::new().write(true).create_new(true).mode(0o600).open(path).map_err(|_|"CREATE_HOLD")?;
 f.write_all(&wire(e)?).map_err(|_|"WRITE_HOLD")?;f.sync_all().map_err(|_|"SYNC_HOLD")?;dir.sync_all().map_err(|_|"SYNC_HOLD")?;
 verify_signed_history(root,&next,key,receipts,ra,p,terminal,custody,archive,c,m,a)?;
 let lm=lock.metadata().map_err(|_|"LOCK_HOLD")?;let pm=fs::symlink_metadata(&lp).map_err(|_|"LOCK_HOLD")?;
 if !pm.is_file()||pm.nlink()!=1||lm.dev()!=pm.dev()||lm.ino()!=pm.ino(){return Err("LOCK_HOLD")}
 fs::remove_file(lp).map_err(|_|"RELEASE_HOLD")?;dir.sync_all().map_err(|_|"RELEASE_SYNC_UNCERTAIN")?;Ok(next)
}
