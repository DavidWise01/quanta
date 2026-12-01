// ALCHEMICAL-159R — native registry admission with full-object ancestry. .dlw
#![cfg(unix)]
use alchemical_157r::{Repository,Bundle,object_hash};
use alchemical_156r::{Entry,Trust,Historical,evidence_id};
use alchemical_155r::{Registry,Challenge,Proof,Admission};
use alchemical_154r::Witnesses;
use serde::{Serialize,Deserialize};
use sha2::{Digest,Sha256};
use std::{fs::{self,File,OpenOptions},io::{Read,Write,Seek,SeekFrom},path::Path,os::unix::fs::{MetadataExt,OpenOptionsExt}};
pub const AUTHORITY:&str="HOLD";
pub const LIMIT:usize=64*1024*1024;
pub const ROW_LIMIT:usize=16384;
pub const MAX_RESIDENT_HISTORICAL_OBJECTS:usize=1;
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
fn signature(s:&str)->Result<Vec<u8>,&'static str>{
 if s.len()!=128{return Err("SIGNATURE_WIRE_INVALID")}
 let b=hex::decode(s).map_err(|_|"SIGNATURE_WIRE_INVALID")?;
 if hex::encode(&b)!=s{return Err("SIGNATURE_WIRE_INVALID")}Ok(b)
}
fn apply(reg:&mut Registry,e:&Entry,t:&Trust,h:&Historical)->Result<Admission,&'static str>{
 if evidence_id(&h.evidence)!=e.evidence_id{return Err("EVIDENCE_ID_MISMATCH")}
 let issuer=signature(&e.issuer_signature)?;
 let [a,b,c]=&e.historical_signatures;let old=[signature(a)?,signature(b)?,signature(c)?];
 let [a,b,c]=&e.fresh_signatures;let fresh=[signature(a)?,signature(b)?,signature(c)?];
 let proof=Proof{issuer_signature:&issuer,witnesses:Witnesses{keys:t.witness_keys,signatures:[&old[0],&old[1],&old[2]],external_trust:t.witness_trust},fresh_signatures:[&fresh[0],&fresh[1],&fresh[2]]};
 let a=reg.admit(&e.challenge,&h.evidence,&h.policy,&h.highwater,&proof)?;
 if a.head!=e.head{return Err("ENTRY_HEAD_MISMATCH")}Ok(a)
}

fn reconstruct(bytes:&[u8],repo:&Repository,t:&Trust,pin:&Pin)->Result<(State,Registry,std::collections::BTreeMap<String,String>),&'static str>{
 if bytes.len()>LIMIT{return Err("JOURNAL_LIMIT")}
 if !hex64(pin.head){return Err("PIN_INVALID")}
 if !bytes.is_empty()&&bytes.last()!=Some(&10){return Err("TORN_JOURNAL")}
 let mut head="0".repeat(64);let mut count=0u64;
 let mut reg=Registry::new(t.identity,t.issuer)?;
 let mut pins=std::collections::BTreeMap::new();
 if pin.count==0&&pin.head!=head{return Err("ANCHOR_MISMATCH")}
 for line in bytes.split_inclusive(|b|*b==10){
 if line.len()>ROW_LIMIT{return Err("ROW_LIMIT")}
 if count>=8192{return Err("REGISTRY_LIMIT")}
 let r:Row=serde_json::from_slice(line).map_err(|_|"WIRE_INVALID")?;
 if encode(&r)?!=line||r.previous!=head||r.head!=row_head(&r,t.identity)||!hex64(&r.object_hash){return Err("ROW_MISMATCH")}
 if let Some(old)=pins.get(&r.entry.evidence_id){if old!=&r.object_hash{return Err("OBJECT_PIN_CONFLICT")}}
 let o=repo.load(&r.entry.evidence_id,&r.object_hash)?;
 apply(&mut reg,&r.entry,t,&o.historical())?;
 drop(o);
 pins.insert(r.entry.evidence_id.clone(),r.object_hash.clone());
 count+=1;head=r.head;
 if count==pin.count&&head!=pin.head{return Err("ANCHOR_MISMATCH")}
 }
 if count<pin.count{return Err("ROLLBACK_DETECTED")}
 let s=State{count,head,admission_head:reg.head().into(),authority:AUTHORITY};
 Ok((s,reg,pins))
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
 let (s,mut reg,pins)=reconstruct(&before,repo,t,pin)?;
 if s.head!=expected_head{return Err("STALE_HEAD")}
 if object_hash(b)?!=object_pin{return Err("OBJECT_PIN_MISMATCH")}
 if proof.witnesses.keys!=t.witness_keys||proof.witnesses.external_trust!=t.witness_trust{return Err("WITNESS_TRUST_MISMATCH")}
 let o=b.decode()?;let h=o.historical();let id=evidence_id(&h.evidence);
 if let Some(old)=pins.get(&id){if old!=object_pin{return Err("OBJECT_PIN_CONFLICT")}}
 let accepted=reg.admit(c,&h.evidence,&h.policy,&h.highwater,proof)?;
 let entry=Entry{challenge:c.clone(),issuer_signature:hex::encode(proof.issuer_signature),historical_signatures:proof.witnesses.signatures.map(hex::encode),fresh_signatures:proof.fresh_signatures.map(hex::encode),evidence_id:id.clone(),head:accepted.head};
 drop(o);
 if repo.retain(b)?!=id{return Err("EVIDENCE_ID_MISMATCH")}
 repo.load(&id,object_pin)?;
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
