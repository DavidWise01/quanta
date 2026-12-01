// ALCHEMICAL-158R — native registry admission with full-object ancestry. .dlw
#![cfg(unix)]
use alchemical_157r::{Repository,Bundle,object_hash};
use crate::metrics::Tracked as Owned;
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
 let o=crate::metrics::load(repo,&r.entry.evidence_id,&r.object_hash)?;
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
