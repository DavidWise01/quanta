// ALCHEMICAL-153R — canonical observation receipt, no mutation authority. .dlw
use alchemical_140r::{Policy,Highwater,LIMIT};
use alchemical_149r::{observe_prefix,APPEND_LIMIT};
use alchemical_145r::INTENT_LIMIT;
use serde::{Serialize,Deserialize};
use sha2::{Digest,Sha256};
pub const AUTHORITY:&str="HOLD";
pub const RECEIPT_LIMIT:usize=4096;
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Receipt{
 pub version:String,pub journal:String,pub intent_commitment:String,
 pub retained_intent_sha256:String,pub append_sha256:String,
 pub observed_sha256:String,pub observed_bytes:usize,
 pub classification:String,pub matching_prefix_bytes:Option<usize>,
 pub highwater_records:u64,pub highwater_head:String,
 pub lock_observation:String,pub lock_sha256:Option<String>,
 pub authority:String,pub mutation_authorized:bool
}
// Lock bytes are observation only. Presence is not proof of ownership,
// liveness, exclusive access, durability or authority to reclaim.
pub fn issue(retained:&[u8],append:&[u8],journal:&[u8],lock:Option<&[u8]>,signer:&[u8],external_pin:&str,p:&Policy,pin:&Highwater)->Result<Receipt,&'static str>{
 if retained.len()>INTENT_LIMIT||append.len()>APPEND_LIMIT||journal.len()>LIMIT||lock.is_some_and(|b|b.len()>4096){return Err("EVIDENCE_LIMIT")}
 let r=observe_prefix(retained,append,journal,signer,external_pin,p,pin)?;
 Ok(Receipt{version:"ALCHEMICAL-153R:receipt:v1".into(),journal:p.journal.into(),intent_commitment:r.intent_commitment,retained_intent_sha256:hash(retained),append_sha256:r.append_sha256,observed_sha256:r.observed_sha256,observed_bytes:r.observed_bytes,classification:r.classification.into(),matching_prefix_bytes:r.matching_prefix_bytes,highwater_records:pin.records,highwater_head:pin.head.into(),lock_observation:if lock.is_some(){"BYTES_SUPPLIED"}else{"UNOBSERVED"}.into(),lock_sha256:lock.map(hash),authority:AUTHORITY.into(),mutation_authorized:false})
}
pub fn encode(r:&Receipt)->Result<Vec<u8>,&'static str>{
 let mut b=serde_json::to_vec(r).map_err(|_|"RECEIPT_WIRE_INVALID")?;b.push(10);
 if b.len()>RECEIPT_LIMIT{return Err("RECEIPT_LIMIT")}Ok(b)
}
pub fn commitment(r:&Receipt)->Result<String,&'static str>{Ok(hash(&encode(r)?))}
pub fn verify(wire:&[u8],expected_commitment:&str,retained:&[u8],append:&[u8],journal:&[u8],lock:Option<&[u8]>,signer:&[u8],external_pin:&str,p:&Policy,pin:&Highwater)->Result<Receipt,&'static str>{
 if wire.len()>RECEIPT_LIMIT{return Err("RECEIPT_LIMIT")}
 let r:Receipt=serde_json::from_slice(wire).map_err(|_|"RECEIPT_WIRE_INVALID")?;
 if encode(&r)?!=wire{return Err("RECEIPT_WIRE_INVALID")}
 if hash(wire)!=expected_commitment{return Err("RECEIPT_PIN_MISMATCH")}
 let expected=issue(retained,append,journal,lock,signer,external_pin,p,pin)?;
 if r!=expected{return Err("RECEIPT_EVIDENCE_MISMATCH")}
 Ok(r)
}
