// ALCHEMICAL-158R — native registry admission with full-object ancestry. .dlw
#![cfg(unix)]
use alchemical_157r::{Repository,Bundle,Owned,object_hash};
use alchemical_156r::{Entry,Trust,Anchor,evidence_id};
use alchemical_155r::{Challenge,Proof};
use serde::{Serialize,Deserialize};
use sha2::{Digest,Sha256};
use std::{fs::{self,File,OpenOptions},io::{Read,Write,Seek,SeekFrom},path::Path,os::unix::fs::{MetadataExt,OpenOptionsExt}};
pub const AUTHORITY:&str="HOLD";
pub const LIMIT:usize=64*1024*1024;
pub const ROW_LIMIT:usize=16384;
pub const WORKING_EVIDENCE_LIMIT:usize=256*1024*1024;
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
fn hex64(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))}
#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Row{pub entry:Entry,pub object_hash:String,pub previous:String,pub head:String}
#[derive(Debug,PartialEq,Eq)]
pub struct State{pub count:u64,pub head:String,pub admission_head:String,pub authority:&'static str}
pub struct Pin<'a>{pub count:u64,pub head:&'a str}
fn row_head(r:&Row,registry:&str)->String{
 hash(serde_json::json!(["ALCHEMICAL-158R:row:v1",registry,r.previous,r.object_hash,r.entry,AUTHORITY]).to_string().as_bytes())
}
fn encode(r:&Row)->Result<Vec<u8>,&'static str>{
 let mut b=serde_json::to_vec(r).map_err(|_|"WIRE_INVALID")?;b.push(10);
 if b.len()>ROW_LIMIT{return Err("ROW_LIMIT")}Ok(b)
}
// Evidence objects are retained in a bounded arena for the legacy resolver.
// The encoded bundle size is a conservative accounting proxy, not RSS.
fn reconstruct(bytes:&[u8],repo:&Repository,t:&Trust,pin:&Pin)->Result<(State,Vec<u8>,std::collections::BTreeMap<String,Owned>),&'static str>{
 if bytes.len()>LIMIT{return Err("JOURNAL_LIMIT")}
 if !hex64(pin.head){return Err("PIN_INVALID")}
 if !bytes.is_empty()&&bytes.last()!=Some(&10){return Err("TORN_JOURNAL")}
 let zero="0".repeat(64);let mut head=zero.clone();let mut count=0u64;
 let mut legacy=Vec::new();let mut arena=std::collections::BTreeMap::new();
 let mut pins=std::collections::BTreeMap::new();let mut budget=0usize;
 if pin.count==0&&pin.head!=head{return Err("ANCHOR_MISMATCH")}
 for line in bytes.split_inclusive(|b|*b==10){
 if line.len()>ROW_LIMIT{return Err("ROW_LIMIT")}
 let r:Row=serde_json::from_slice(line).map_err(|_|"WIRE_INVALID")?;
 if encode(&r)?!=line||r.previous!=head||r.head!=row_head(&r,t.identity)||!hex64(&r.object_hash){return Err("ROW_MISMATCH")}
 if let Some(old)=pins.get(&r.entry.evidence_id){
 if old!=&r.object_hash{return Err("OBJECT_PIN_CONFLICT")}
 }else{
 let o=repo.load(&r.entry.evidence_id,&r.object_hash)?;
 let h=o.historical();let b=Bundle::from_history(&h);
 let size=serde_json::to_vec(&b).map_err(|_|"WIRE_INVALID")?.len();
 budget=budget.checked_add(size+1).ok_or("EVIDENCE_BUDGET")?;
 if budget>WORKING_EVIDENCE_LIMIT{return Err("EVIDENCE_BUDGET")}
 pins.insert(r.entry.evidence_id.clone(),r.object_hash.clone());
 arena.insert(r.entry.evidence_id.clone(),o);
 }
 serde_json::to_writer(&mut legacy,&r.entry).map_err(|_|"WIRE_INVALID")?;legacy.push(10);
 count+=1;if count>8192||legacy.len()>alchemical_156r::LIMIT{return Err("REGISTRY_LIMIT")}
 head=r.head;
 if count==pin.count&&head!=pin.head{return Err("ANCHOR_MISMATCH")}
 }
 if count<pin.count{return Err("ROLLBACK_DETECTED")}
 let reg=alchemical_156r::replay(&legacy,t,&Anchor{count:0,head:&zero},|id|arena.get(id).map(|o|o.historical()))?;
 if reg.sequence()!=count{return Err("COUNT_MISMATCH")}
 let state=State{count,head,admission_head:reg.head().into(),authority:AUTHORITY};
 Ok((state,legacy,arena))
}
pub fn replay(bytes:&[u8],repo:&Repository,t:&Trust,pin:&Pin)->Result<State,&'static str>{Ok(reconstruct(bytes,repo,t,pin)?.0)}
fn identity(f:&File,p:&Path)->Result<(),&'static str>{
 let a=f.metadata().map_err(|_|"IDENTITY_HOLD")?;let b=fs::symlink_metadata(p).map_err(|_|"IDENTITY_HOLD")?;
 if !a.is_file()||!b.is_file()||a.dev()!=b.dev()||a.ino()!=b.ino()||a.nlink()!=1||b.nlink()!=1{return Err("IDENTITY_HOLD")}Ok(())
}
fn read(f:&mut File,p:&Path)->Result<Vec<u8>,&'static str>{
 identity(f,p)?;f.seek(SeekFrom::Start(0)).map_err(|_|"READ_HOLD")?;
 let mut b=Vec::new();f.take((LIMIT+1) as u64).read_to_end(&mut b).map_err(|_|"READ_HOLD")?;
 if b.len()>LIMIT{return Err("JOURNAL_LIMIT")}identity(f,p)?;Ok(b)
}
fn sync_dir(p:&Path)->Result<(),&'static str>{File::open(p).and_then(|f|f.sync_all()).map_err(|_|"DIRECTORY_SYNC_HOLD")}
// Private pre-provisioned directory; cooperating writers only. All errors
// after lock creation preserve the lock, except uncertain unlink durability.
pub fn admit(root:&Path,repo:&Repository,t:&Trust,pin:&Pin,expected_head:&str,c:&Challenge,b:&Bundle,object_pin:&str,proof:&Proof)->Result<State,&'static str>{
 let root=fs::canonicalize(root).map_err(|_|"ROOT_INVALID")?;
 let lp=root.join("registry.lock");let jp=root.join("registry.jsonl");
 let mut lock=OpenOptions::new().write(true).create_new(true).mode(0o600).open(&lp).map_err(|_|"LOCK_HOLD")?;
 lock.write_all(b"ALCHEMICAL-158R HOLD\n").map_err(|_|"LOCK_WRITE_HOLD")?;lock.sync_all().map_err(|_|"LOCK_SYNC_HOLD")?;sync_dir(&root)?;
 if !fs::symlink_metadata(&jp).map_err(|_|"READ_HOLD")?.is_file(){return Err("IDENTITY_HOLD")}
 let mut f=OpenOptions::new().read(true).append(true).open(&jp).map_err(|_|"READ_HOLD")?;
 let before=read(&mut f,&jp)?;
 let (s,legacy,arena)=reconstruct(&before,repo,t,pin)?;
 if s.head!=expected_head{return Err("STALE_HEAD")}
 if object_hash(b)?!=object_pin{return Err("OBJECT_PIN_MISMATCH")}
 let o=b.decode()?;let h=o.historical();let zero="0".repeat(64);
 let next=alchemical_156r::prepare(&legacy,t,&Anchor{count:0,head:&zero},&s.admission_head,|id|arena.get(id).map(|v|v.historical()),c,&h,proof)?;
 let entry:Entry=serde_json::from_slice(&next).map_err(|_|"WIRE_INVALID")?;
 let id=repo.retain(b)?;repo.load(&id,object_pin)?;
 if id!=entry.evidence_id||id!=evidence_id(&h.evidence){return Err("EVIDENCE_ID_MISMATCH")}
 let mut r=Row{entry,object_hash:object_pin.into(),previous:s.head.clone(),head:String::new()};
 r.head=row_head(&r,t.identity);let row=encode(&r)?;
 if row.len()>LIMIT-before.len(){return Err("JOURNAL_LIMIT")}
 let mut expected=before.clone();expected.extend_from_slice(&row);
 let proposed=replay(&expected,repo,t,pin)?;
 identity(&lock,&lp)?;if read(&mut f,&jp)?!=before{return Err("PREAPPEND_DIVERGENCE_HOLD")}
 f.write_all(&row).map_err(|_|"WRITE_UNCERTAIN_HOLD")?;
 f.sync_all().map_err(|_|"SYNC_UNCERTAIN_HOLD")?;
 let after=read(&mut f,&jp)?;if after!=expected{return Err("POSTWRITE_BYTES_HOLD")}
 let observed=replay(&after,repo,t,pin)?;if observed!=proposed{return Err("POSTWRITE_REPLAY_HOLD")}
 identity(&lock,&lp)?;fs::remove_file(&lp).map_err(|_|"UNLOCK_UNCERTAIN_HOLD")?;
 sync_dir(&root).map_err(|_|"UNLOCK_UNCERTAIN_HOLD")?;Ok(observed)
}
