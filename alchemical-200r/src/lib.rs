// ALCHEMICAL-200R: sealed historical correspondence. .dlw
pub use alchemical_198r::*;
use serde::{Serialize,Deserialize};
use sha2::{Sha256,Digest};
use std::path::Path;
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SealedCorrespondence{pub schema:String,pub observation:Correspondence,pub seal:String}
pub fn seal(r:&Correspondence)->String{
 hex::encode(Sha256::digest(serde_json::json!(["ALCHEMICAL-200R:correspondence:v1",r]).to_string().as_bytes()))
}
pub fn issue(p:&WitnessPolicy,terminal:&Anchor,custody:&Path,archive:&Path,c:&Custodian,markers:&InventoryAnchor,acks:&ArchiveAnchor)->Result<SealedCorrespondence,&'static str>{
 let observation=verify_correspondence(p,terminal,custody,archive,c,markers,acks)?;
 Ok(SealedCorrespondence{schema:"ALCHEMICAL-200R:v1".into(),seal:seal(&observation),observation})
}
pub fn verify(receipt:&SealedCorrespondence,external:&str,p:&WitnessPolicy,terminal:&Anchor,custody:&Path,archive:&Path,c:&Custodian,markers:&InventoryAnchor,acks:&ArchiveAnchor)->Result<(),&'static str>{
 if receipt.schema!="ALCHEMICAL-200R:v1"||receipt.seal!=external||seal(&receipt.observation)!=external{return Err("CORRESPONDENCE_SEAL_MISMATCH")}
 if receipt.observation.authority!="HOLD"||receipt.observation.mutation_authorized{return Err("AUTHORITY_HOLD")}
 if issue(p,terminal,custody,archive,c,markers,acks)?!=*receipt{return Err("CORRESPONDENCE_RECEIPT_MISMATCH")}Ok(())
}
