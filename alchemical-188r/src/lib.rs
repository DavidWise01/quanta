// ALCHEMICAL-188R — detached recovery registry; no operational authority. .dlw
#![cfg(target_os="linux")]
use alchemical_187r::{EpochRecovery,EpochAnchor,Transition,EpochClass,recovery_seal,verify_epoch_recovery,EPOCH_JOURNAL_LIMIT};
use serde::{Serialize,Deserialize};
use sha2::{Sha256,Digest};
use std::{collections::BTreeSet,path::Path};
pub const CAPACITY:usize=8192;
pub const ROW_LIMIT:usize=16384;
pub const LIMIT:usize=CAPACITY*ROW_LIMIT;
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
fn digest(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Anchor{pub count:usize,pub head:String}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record{pub registry:String,pub sequence:usize,pub previous:String,pub observation:String,pub receipt:EpochRecovery,pub seal:String,pub head:String}
pub fn genesis(registry:&str)->Result<Anchor,&'static str>{
 if !digest(registry){return Err("REGISTRY_ID")}
 Ok(Anchor{count:0,head:hash(serde_json::json!(["ALCHEMICAL-188R:genesis:v1",registry]).to_string().as_bytes())})
}
// Semantic identity ignores filesystem inode churn and the receipt seal.
pub fn observation_id(r:&EpochRecovery)->String{
 hash(serde_json::json!(["ALCHEMICAL-188R:observation:v1",r.intent_pin,r.classification,r.observed_sha256,r.observed_bytes,r.intent,r.append,r.lock]).to_string().as_bytes())
}
pub fn record_head(r:&Record)->String{
 hash(serde_json::json!(["ALCHEMICAL-188R:record:v1",r.registry,r.sequence,r.previous,r.observation,r.seal,"HOLD",false]).to_string().as_bytes())
}
fn receipt_shape(r:&EpochRecovery)->Result<(),&'static str>{
 if r.authority!="HOLD"||r.mutation_authorized||r.atomic{return Err("AUTHORITY_HOLD")}
 if !digest(&r.intent_pin)||!digest(&r.observed_sha256)||r.observed_bytes>EPOCH_JOURNAL_LIMIT||r.inventory.len()!=4||r.ancestry.is_empty()||r.ancestry.len()>33{return Err("RECEIPT_SHAPE")}
 if matches!(r.classification,EpochClass::Partial{matching_bytes:0}){return Err("RECEIPT_SHAPE")}
 let journal=&r.inventory[0];
 if journal.sha256.as_deref()!=Some(&r.observed_sha256)||journal.identity.as_ref().map(|i|i.length)!=Some(r.observed_bytes as u64)||journal.mount_id.unwrap_or(0)==0{return Err("INVENTORY_MISMATCH")}
 for (e,s) in [&r.intent,&r.append,&r.lock].into_iter().zip(&r.inventory[1..]){
 match e.status.as_str(){
 "MISSING" if e.bytes.is_none()&&e.sha256.is_none()&&s.identity.is_none()&&s.sha256.is_none()&&s.mount_id.is_none()=>{},
 "EXACT"|"UNEXPECTED" if e.bytes.is_some_and(|n|n<=8192)&&e.sha256.as_deref().is_some_and(digest)&&e.sha256==s.sha256&&s.identity.as_ref().map(|i|i.length)==e.bytes.map(|n|n as u64)&&s.mount_id.unwrap_or(0)>0=>{},
 _=>return Err("INVENTORY_MISMATCH")
 }}
 Ok(())
}
fn encode(r:&Record)->Result<Vec<u8>,&'static str>{let mut b=serde_json::to_vec(r).map_err(|_|"ROW_INVALID")?;b.push(10);if b.len()>ROW_LIMIT{return Err("ROW_LIMIT")}Ok(b)}
struct State{anchor:Anchor,seen:BTreeSet<String>}
fn replay_state(registry:&str,bytes:&[u8],external:&Anchor)->Result<State,&'static str>{
 if bytes.len()>LIMIT{return Err("REGISTRY_LIMIT")}
 let mut s=State{anchor:genesis(registry)?,seen:BTreeSet::new()};
 for row in bytes.split_inclusive(|b|*b==10){
 if s.anchor.count>=CAPACITY{return Err("CAPACITY")}
 if row.len()>ROW_LIMIT{return Err("ROW_LIMIT")}
 if row.last()!=Some(&10){return Err("INCOMPLETE_ROW")}
 let r:Record=serde_json::from_slice(row).map_err(|_|"ROW_INVALID")?;
 if encode(&r)?!=row{return Err("NONCANONICAL_ROW")}
 if r.registry!=registry||r.sequence!=s.anchor.count+1||r.previous!=s.anchor.head{return Err("ANCESTRY_MISMATCH")}
 receipt_shape(&r.receipt)?;
 if recovery_seal(&r.receipt)!=r.seal||observation_id(&r.receipt)!=r.observation||record_head(&r)!=r.head{return Err("COMMITMENT_MISMATCH")}
 if !s.seen.insert(r.observation){return Err("DUPLICATE_OBSERVATION")}
 s.anchor=Anchor{count:r.sequence,head:r.head};
 }
 if &s.anchor!=external{return Err("ANCHOR_MISMATCH")}Ok(s)
}
pub fn replay(registry:&str,bytes:&[u8],external:&Anchor)->Result<Anchor,&'static str>{Ok(replay_state(registry,bytes,external)?.anchor)}
// Historical replay establishes committed receipt integrity, not renewed filesystem evidence.
pub fn prepare(registry:&str,bytes:&[u8],external:&Anchor,receipt:&EpochRecovery,external_seal:&str,root:&Path,identity:&str,keys:[[u8;32];3],trust:&str,before:&[u8],epoch_anchor:&EpochAnchor,t:&Transition,pin:&str)->Result<(Vec<u8>,Anchor),&'static str>{
 let s=replay_state(registry,bytes,external)?;
 if s.anchor.count>=CAPACITY{return Err("CAPACITY")}
 receipt_shape(receipt)?;
 verify_epoch_recovery(receipt,external_seal,root,identity,keys,trust,before,epoch_anchor,t,pin)?;
 let observation=observation_id(receipt);
 if s.seen.contains(&observation){return Err("DUPLICATE_OBSERVATION")}
 let mut r=Record{registry:registry.into(),sequence:s.anchor.count+1,previous:s.anchor.head,observation,receipt:receipt.clone(),seal:external_seal.into(),head:String::new()};
 r.head=record_head(&r);let row=encode(&r)?;
 if bytes.len()+row.len()>LIMIT{return Err("REGISTRY_LIMIT")}
 Ok((row,Anchor{count:r.sequence,head:r.head}))
}
