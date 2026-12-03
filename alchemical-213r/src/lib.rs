// ALCHEMICAL-213R: signed external consumption checkpoints. .dlw
pub use alchemical_212r::*;
use serde::{Serialize,Deserialize};
use sha2::{Sha256,Digest};
use ed25519_dalek::{VerifyingKey,Signature};
use std::{fs::{self,OpenOptions},io::{Read,Write},path::Path,os::unix::fs::{OpenOptionsExt,MetadataExt}};
pub const CHECKPOINT_LIMIT:usize=4096;
pub const CHECKPOINT_CAPACITY:usize=CONSUMPTION_CAPACITY+1;
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
fn digest(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checkpoint{pub sequence:usize,pub previous:String,pub inventory:ConsumptionAnchor,pub custodian:String,pub signature:String}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CheckpointHead{pub witness:String,pub custodian:String,pub count:usize,pub head:String}
pub fn checkpoint_trust(key:[u8;32])->String{hash(serde_json::json!(["ALCHEMICAL-213R:trust:v1",hex::encode(key)]).to_string().as_bytes())}
pub fn checkpoint_genesis(witness:&str,custodian:&str)->Result<CheckpointHead,&'static str>{
 if !digest(witness)||!digest(custodian){return Err("IDENTITY")}
 Ok(CheckpointHead{witness:witness.into(),custodian:custodian.into(),count:0,head:hash(serde_json::json!(["ALCHEMICAL-213R:genesis:v1",witness,custodian]).to_string().as_bytes())})
}
pub fn checkpoint_message(c:&Checkpoint)->Vec<u8>{serde_json::json!(["ALCHEMICAL-213R:checkpoint:v1",c.sequence,c.previous,c.inventory,c.custodian,"HOLD",false]).to_string().into_bytes()}
pub fn checkpoint_wire(c:&Checkpoint)->Result<Vec<u8>,&'static str>{let mut b=serde_json::to_vec(c).map_err(|_|"WIRE")?;b.push(10);if b.len()>CHECKPOINT_LIMIT{return Err("CHECKPOINT_LIMIT")}Ok(b)}
pub fn verify_checkpoint(before:&CheckpointHead,c:&Checkpoint,expected:&ConsumptionAnchor,key:[u8;32])->Result<CheckpointHead,&'static str>{
 if checkpoint_trust(key)!=before.custodian||c.custodian!=before.custodian{return Err("CUSTODIAN_TRUST")}
 if before.count>=CHECKPOINT_CAPACITY||c.sequence!=before.count||c.previous!=before.head{return Err("CHECKPOINT_PREDECESSOR")}
 if c.inventory!=*expected||c.inventory.count!=c.sequence||c.inventory.trust!=before.witness||!digest(&c.inventory.head){return Err("CHECKPOINT_INVENTORY")}
 let k=VerifyingKey::from_bytes(&key).map_err(|_|"KEY_INVALID")?;if k.is_weak(){return Err("KEY_INVALID")}
 let mut sig=[0u8;64];hex::decode_to_slice(&c.signature,&mut sig).map_err(|_|"SIGNATURE_WIRE")?;if hex::encode(sig)!=c.signature{return Err("SIGNATURE_WIRE")}
 k.verify_strict(&checkpoint_message(c),&Signature::from_bytes(&sig)).map_err(|_|"CHECKPOINT_SIGNATURE")?;
 Ok(CheckpointHead{witness:before.witness.clone(),custodian:before.custodian.clone(),count:before.count+1,head:hash(&checkpoint_wire(c)?)})
}
fn capture(root:&Path,n:usize)->Result<Checkpoint,&'static str>{
 let path=root.join(format!("{n:08}.checkpoint.json"));let f=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(&path).map_err(|_|"CHECKPOINT_MISSING")?;
 let m=f.metadata().map_err(|_|"READ_HOLD")?;if !m.is_file()||m.nlink()!=1{return Err("IDENTITY_HOLD")}
 let mut b=Vec::new();(&f).take((CHECKPOINT_LIMIT+1)as u64).read_to_end(&mut b).map_err(|_|"READ_HOLD")?;
 let z=fs::symlink_metadata(&path).map_err(|_|"IDENTITY_HOLD")?;
 if !z.is_file()||z.nlink()!=1||(m.dev(),m.ino(),m.len(),m.mtime(),m.mtime_nsec(),m.ctime(),m.ctime_nsec())!=(z.dev(),z.ino(),z.len(),z.mtime(),z.mtime_nsec(),z.ctime(),z.ctime_nsec())||z.len()!=b.len()as u64{return Err("UNSTABLE_CHECKPOINT")}
 if b.len()>CHECKPOINT_LIMIT{return Err("CHECKPOINT_LIMIT")}
 let c:Checkpoint=serde_json::from_slice(&b).map_err(|_|"WIRE")?;if checkpoint_wire(&c)?!=b{return Err("NONCANONICAL")}Ok(c)
}
fn replay(root:&Path,anchors:&[ConsumptionAnchor],witness:&str,key:[u8;32])->Result<CheckpointHead,&'static str>{
 if anchors.len()>CHECKPOINT_CAPACITY{return Err("CHECKPOINT_CAPACITY")}
 let m=fs::symlink_metadata(root).map_err(|_|"ROOT_HOLD")?;if !m.is_dir(){return Err("ROOT_HOLD")}
 let mut count=0;for entry in fs::read_dir(root).map_err(|_|"READ_HOLD")?{let entry=entry.map_err(|_|"READ_HOLD")?;if entry.file_name()=="checkpoint.lock"{continue}count+=1;if count>anchors.len(){return Err("ORPHAN_CHECKPOINT")}}
 if count!=anchors.len(){return Err("CHECKPOINT_MISSING")}
 let mut h=checkpoint_genesis(witness,&checkpoint_trust(key))?;
 for (i,a) in anchors.iter().enumerate(){h=verify_checkpoint(&h,&capture(root,i)?,a,key)?}
 Ok(h)
}
pub fn verify_checkpoint_history(root:&Path,external:&CheckpointHead,permits:&[Permit],anchors:&[ConsumptionAnchor],witness_key:[u8;32],custodian_key:[u8;32])->Result<(),&'static str>{
 if witness_key==custodian_key{return Err("KEY_SEPARATION")}
 verify_prefixes(permits,anchors,witness_key,&external.witness)?;
 if replay(root,anchors,&external.witness,custodian_key)?!=*external||replay(root,anchors,&external.witness,custodian_key)?!=*external{return Err("CHECKPOINT_HEAD_MISMATCH")}Ok(())
}
pub fn append_checkpoint(root:&Path,external:&CheckpointHead,c:&Checkpoint,permits:&[Permit],anchors:&[ConsumptionAnchor],witness_key:[u8;32],custodian_key:[u8;32])->Result<CheckpointHead,&'static str>{
 if witness_key==custodian_key{return Err("KEY_SEPARATION")}
 verify_prefixes(permits,anchors,witness_key,&external.witness)?;
 if anchors.len()!=external.count.checked_add(1).ok_or("CHECKPOINT_CAPACITY")?{return Err("CHECKPOINT_COUNT")}
 let next=verify_checkpoint(external,c,anchors.last().ok_or("CHECKPOINT_COUNT")?,custodian_key)?;
 let dir=OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW).open(root).map_err(|_|"ROOT_HOLD")?;
 let lp=root.join("checkpoint.lock");let mut lock=OpenOptions::new().write(true).create_new(true).mode(0o600).open(&lp).map_err(|_|"LOCK_HOLD")?;
 lock.write_all(next.head.as_bytes()).map_err(|_|"LOCK_HOLD")?;lock.sync_all().map_err(|_|"SYNC_HOLD")?;dir.sync_all().map_err(|_|"SYNC_HOLD")?;
 if replay(root,&anchors[..anchors.len()-1],&external.witness,custodian_key)?!=*external{return Err("CHECKPOINT_HEAD_MISMATCH")}
 let mut f=OpenOptions::new().write(true).create_new(true).mode(0o600).open(root.join(format!("{:08}.checkpoint.json",c.sequence))).map_err(|_|"CREATE_HOLD")?;
 f.write_all(&checkpoint_wire(c)?).map_err(|_|"WRITE_HOLD")?;f.sync_all().map_err(|_|"SYNC_HOLD")?;dir.sync_all().map_err(|_|"SYNC_HOLD")?;
 verify_checkpoint_history(root,&next,permits,anchors,witness_key,custodian_key)?;
 let lm=lock.metadata().map_err(|_|"LOCK_HOLD")?;let pm=fs::symlink_metadata(&lp).map_err(|_|"LOCK_HOLD")?;
 if !pm.is_file()||pm.nlink()!=1||lm.dev()!=pm.dev()||lm.ino()!=pm.ino(){return Err("LOCK_HOLD")}
 fs::remove_file(lp).map_err(|_|"RELEASE_HOLD")?;dir.sync_all().map_err(|_|"RELEASE_SYNC_UNCERTAIN")?;Ok(next)
}
