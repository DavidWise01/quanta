// ALCHEMICAL-190R — detached recovery registry; no operational authority. .dlw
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
pub struct Record{pub registry:String,pub sequence:usize,pub previous:String,pub observation:String,pub receipt:EpochRecovery,pub seal:String,pub witness_trust:String,pub nonce:String,pub starting_sha256:String,pub challenge:String,pub signatures:[String;3],pub head:String}
use ed25519_dalek::{VerifyingKey,Signature};
pub const ROLES:[&str;3]=["SOURCE","EXECUTION","ARTIFACT"];
pub fn trust_pin(registry:&str,keys:[[u8;32];3])->String{
 hash(serde_json::json!(["ALCHEMICAL-190R:trust:v1",registry,ROLES,keys.map(hex::encode)]).to_string().as_bytes())
}
pub struct WitnessPolicy{registry:String,trust:String,keys:[VerifyingKey;3]}
impl WitnessPolicy{
 pub fn new(registry:&str,keys:[[u8;32];3],external:&str)->Result<Self,&'static str>{
 if !digest(registry){return Err("REGISTRY_ID")}
 if keys[0]==keys[1]||keys[0]==keys[2]||keys[1]==keys[2]{return Err("DUPLICATE_WITNESS")}
 let trust=trust_pin(registry,keys);if trust!=external{return Err("TRUST_PIN_MISMATCH")}
 let [a,b,c]=keys.map(|k|VerifyingKey::from_bytes(&k));
 let keys=[a.map_err(|_|"KEY_INVALID")?,b.map_err(|_|"KEY_INVALID")?,c.map_err(|_|"KEY_INVALID")?];
 if keys.iter().any(|k|k.is_weak()){return Err("KEY_WEAK")}
 Ok(Self{registry:registry.into(),trust,keys})
 }
}
pub fn genesis(p:&WitnessPolicy)->Result<Anchor,&'static str>{
 Ok(Anchor{count:0,head:hash(serde_json::json!(["ALCHEMICAL-190R:genesis:v1",p.registry,p.trust]).to_string().as_bytes())})
}
pub fn message(r:&Record,role:&str)->Vec<u8>{
 serde_json::json!(["ALCHEMICAL-190R:signature:v1",r.registry,r.sequence,r.previous,r.observation,r.seal,r.witness_trust,r.nonce,r.starting_sha256,r.challenge,role,"HOLD",false]).to_string().into_bytes()
}
fn verify_signatures(p:&WitnessPolicy,r:&Record)->Result<(),&'static str>{
 if r.witness_trust!=p.trust{return Err("TRUST_MISMATCH")}
 for j in 0..3{
 let wire=&r.signatures[j];if wire.len()!=128{return Err("SIGNATURE_WIRE")}
 let mut b=[0u8;64];hex::decode_to_slice(wire,&mut b).map_err(|_|"SIGNATURE_WIRE")?;
 if hex::encode(b)!=*wire{return Err("SIGNATURE_WIRE")}
 p.keys[j].verify_strict(&message(r,ROLES[j]),&Signature::from_bytes(&b)).map_err(|_|"SIGNATURE_INVALID")?;
 }Ok(())
}
// Semantic identity ignores filesystem inode churn and the receipt seal.
pub fn observation_id(r:&EpochRecovery)->String{
 hash(serde_json::json!(["ALCHEMICAL-188R:observation:v1",r.intent_pin,r.classification,r.observed_sha256,r.observed_bytes,r.intent,r.append,r.lock]).to_string().as_bytes())
}
pub fn record_head(r:&Record)->String{
 hash(serde_json::json!(["ALCHEMICAL-190R:record:v1",r.registry,r.sequence,r.previous,r.observation,r.seal,r.witness_trust,r.nonce,r.starting_sha256,r.challenge,r.signatures,"HOLD",false]).to_string().as_bytes())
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
struct State{anchor:Anchor,seen:BTreeSet<String>,consumed:BTreeSet<String>}
fn replay_state(p:&WitnessPolicy,bytes:&[u8],external:&Anchor)->Result<State,&'static str>{
 if bytes.len()>LIMIT{return Err("REGISTRY_LIMIT")}
 let mut s=State{anchor:genesis(p)?,seen:BTreeSet::new(),consumed:BTreeSet::new()};
 let mut prefix=Sha256::new();
 for row in bytes.split_inclusive(|b|*b==10){
 if s.anchor.count>=CAPACITY{return Err("CAPACITY")}
 if row.len()>ROW_LIMIT{return Err("ROW_LIMIT")}
 if row.last()!=Some(&10){return Err("INCOMPLETE_ROW")}
 let r:Record=serde_json::from_slice(row).map_err(|_|"ROW_INVALID")?;
 if encode(&r)?!=row{return Err("NONCANONICAL_ROW")}
 if r.registry!=p.registry||r.sequence!=s.anchor.count+1||r.previous!=s.anchor.head{return Err("ANCESTRY_MISMATCH")}
 receipt_shape(&r.receipt)?;
 if recovery_seal(&r.receipt)!=r.seal||observation_id(&r.receipt)!=r.observation||record_head(&r)!=r.head{return Err("COMMITMENT_MISMATCH")}
 if !digest(&r.nonce)||r.starting_sha256!=hex::encode(prefix.clone().finalize())||r.challenge!=challenge_id(&r){return Err("CHALLENGE_MISMATCH")}
 verify_signatures(p,&r)?;
 if !s.consumed.insert(r.nonce.clone()){return Err("CHALLENGE_REPLAY")}
 prefix.update(row);
 if !s.seen.insert(r.observation){return Err("DUPLICATE_OBSERVATION")}
 s.anchor=Anchor{count:r.sequence,head:r.head};
 }
 if &s.anchor!=external{return Err("ANCHOR_MISMATCH")}Ok(s)
}
pub fn replay(p:&WitnessPolicy,bytes:&[u8],external:&Anchor)->Result<Anchor,&'static str>{Ok(replay_state(p,bytes,external)?.anchor)}
// Historical replay establishes committed receipt integrity, not renewed filesystem evidence.
pub fn prepare(p:&WitnessPolicy,bytes:&[u8],external:&Anchor,nonce:&str,receipt:&EpochRecovery,external_seal:&str,root:&Path,identity:&str,keys:[[u8;32];3],trust:&str,before:&[u8],epoch_anchor:&EpochAnchor,t:&Transition,pin:&str)->Result<Record,&'static str>{
 let s=replay_state(p,bytes,external)?;
 if !digest(nonce){return Err("NONCE_INVALID")}
 if s.consumed.contains(nonce){return Err("CHALLENGE_REPLAY")}
 if s.anchor.count>=CAPACITY{return Err("CAPACITY")}
 receipt_shape(receipt)?;
 verify_epoch_recovery(receipt,external_seal,root,identity,keys,trust,before,epoch_anchor,t,pin)?;
 let observation=observation_id(receipt);
 if s.seen.contains(&observation){return Err("DUPLICATE_OBSERVATION")}
 let mut r=Record{registry:p.registry.clone(),sequence:s.anchor.count+1,previous:s.anchor.head,observation,receipt:receipt.clone(),seal:external_seal.into(),witness_trust:p.trust.clone(),nonce:nonce.into(),starting_sha256:hash(bytes),challenge:String::new(),signatures:Default::default(),head:String::new()};r.challenge=challenge_id(&r);Ok(r)
}
// Recheck the starting inventory and fresh observation at final authorization.
pub fn authorize(p:&WitnessPolicy,bytes:&[u8],external:&Anchor,r:&Record,root:&Path,identity:&str,keys:[[u8;32];3],trust:&str,before:&[u8],epoch_anchor:&EpochAnchor,t:&Transition,pin:&str)->Result<(Vec<u8>,Anchor),&'static str>{
 let expected=prepare(p,bytes,external,&r.nonce,&r.receipt,&r.seal,root,identity,keys,trust,before,epoch_anchor,t,pin)?;
 let mut unsigned=r.clone();unsigned.signatures=Default::default();unsigned.head.clear();
 if unsigned!=expected{return Err("PROPOSAL_MISMATCH")}
 verify_signatures(p,r)?;
 let mut signed=r.clone();signed.head=record_head(&signed);
 if !r.head.is_empty()&&r.head!=signed.head{return Err("COMMITMENT_MISMATCH")}
 let row=encode(&signed)?;if bytes.len()+row.len()>LIMIT{return Err("REGISTRY_LIMIT")}
 Ok((row,Anchor{count:signed.sequence,head:signed.head}))
}

pub fn challenge_id(r:&Record)->String{
 hash(serde_json::json!(["ALCHEMICAL-190R:challenge:v1",r.registry,r.sequence,r.previous,r.starting_sha256,r.nonce,r.observation,r.seal,r.witness_trust]).to_string().as_bytes())
}
// Single-owner in-memory consumption. External persistence and anti-rollback custody are separate.
pub struct Session{bytes:Vec<u8>,anchor:Anchor}
impl Session{
 pub fn restore(p:&WitnessPolicy,bytes:Vec<u8>,anchor:Anchor)->Result<Self,&'static str>{replay(p,&bytes,&anchor)?;Ok(Self{bytes,anchor})}
 pub fn inventory(&self)->(&[u8],&Anchor){(&self.bytes,&self.anchor)}
 pub fn consume(&mut self,p:&WitnessPolicy,r:&Record,root:&Path,identity:&str,keys:[[u8;32];3],trust:&str,before:&[u8],epoch_anchor:&EpochAnchor,t:&Transition,pin:&str)->Result<Anchor,&'static str>{
 let (row,next)=authorize(p,&self.bytes,&self.anchor,r,root,identity,keys,trust,before,epoch_anchor,t,pin)?;
 self.bytes.extend(row);self.anchor=next.clone();Ok(next)
 }
}
