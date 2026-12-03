// ALCHEMICAL-212R: externally retained consumption succession. .dlw
pub use alchemical_211r::{Permit,ConsumptionAnchor,consume_anchored,observe_consumption,verify_consumption,consumption_slot,permit_message,verify_permit,witness_pin,CONSUMPTION_CAPACITY,CONSUMPTION_LIMIT};
use sha2::{Digest,Sha256};
use std::collections::BTreeMap;
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
pub fn canonical_permit(p:&Permit)->Result<Vec<u8>,&'static str>{let mut b=serde_json::to_vec(p).map_err(|_|"WIRE")?;b.push(10);if b.len()>CONSUMPTION_LIMIT{return Err("CONSUMPTION_LIMIT")}Ok(b)}
// Ordered, caller-retained permits and anchors. The caller must authenticate
// and retain this evidence independently of the source directory.
pub fn verify_prefixes(permits:&[Permit],anchors:&[ConsumptionAnchor],key:[u8;32],trust:&str)->Result<(),&'static str>{
 if witness_pin(key)!=trust{return Err("WITNESS_TRUST")}
 if permits.len()>CONSUMPTION_CAPACITY||anchors.len()!=permits.len()+1{return Err("PREFIX_COUNT")}
 let mut entries=BTreeMap::<String,String>::new();
 let commit=|entries:&BTreeMap<String,String>|ConsumptionAnchor{trust:trust.into(),count:entries.len(),head:hash(serde_json::json!(["ALCHEMICAL-211R:inventory:v1",trust,entries]).to_string().as_bytes())};
 if anchors[0]!=commit(&entries){return Err("PREFIX_ANCHOR")}
 for (i,p) in permits.iter().enumerate(){
 verify_permit(p,key,trust,&p.intent,&p.snapshot,p.generation,&p.checkpoint,&p.challenge)?;
 let slot=consumption_slot(trust,&p.challenge);
 if entries.insert(slot,hash(&canonical_permit(p)?)).is_some(){return Err("PERMIT_REPLAY")}
 if anchors[i+1]!=commit(&entries){return Err("PREFIX_ANCHOR")}
 }Ok(())
}
