// ALCHEMICAL-144R — authenticated prewrite intent, observation only. .dlw
use alchemical_140r::{Envelope,Policy,Highwater,prepare_append,trust_id};
use alchemical_143r::{Observation,observe};
use serde::{Serialize,Deserialize};
use sha2::{Digest,Sha256};
use ed25519_dalek::{VerifyingKey,Signature,pkcs8::DecodePublicKey};
pub const AUTHORITY:&str="HOLD";
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Intent{
 pub journal:String,pub trust:String,pub signer:String,
 pub pinned_records:u64,pub pinned_head:String,pub expected_head:String,
 pub before_bytes:usize,pub before_sha256:String,
 pub append_bytes:usize,pub append_sha256:String,
 pub successor_sha256:String,pub successor_head:String,pub sequence:u64
}
pub fn prepare(before:&[u8],p:&Policy,pin:&Highwater,head:&str,e:&Envelope,signer:&[u8])->Result<Intent,&'static str>{
 let key=VerifyingKey::from_public_key_der(signer).map_err(|_|"INTENT_KEY_INVALID")?;
 for spki in [p.issuer,p.witnesses[0],p.witnesses[1],p.witnesses[2]]{
 let k=VerifyingKey::from_public_key_der(spki).map_err(|_|"KEY_INVALID")?;
 if key.to_bytes()==k.to_bytes(){return Err("INTENT_KEY_REUSE")}
 }
 let row=prepare_append(before,p,pin,head,e)?;
 let mut h=Sha256::new();h.update(before);h.update(&row);
 Ok(Intent{journal:p.journal.into(),trust:trust_id(p),signer:hash(signer),pinned_records:pin.records,pinned_head:pin.head.into(),expected_head:head.into(),before_bytes:before.len(),before_sha256:hash(before),append_bytes:row.len(),append_sha256:hash(&row),successor_sha256:hex::encode(h.finalize()),successor_head:e.digest.clone(),sequence:e.sequence})
}
pub fn message(i:&Intent)->Vec<u8>{
 serde_json::json!(["ALCHEMICAL-144R:intent:v1",i,AUTHORITY]).to_string().into_bytes()
}
pub fn commitment(i:&Intent)->String{hash(&message(i))}
pub fn verify(i:&Intent,signature:&[u8],signer:&[u8],expected_commitment:&str,before:&[u8],p:&Policy,pin:&Highwater,head:&str,e:&Envelope)->Result<(),&'static str>{
 let expected=prepare(before,p,pin,head,e,signer)?;
 if *i!=expected{return Err("INTENT_MISMATCH")}
 if commitment(i)!=expected_commitment{return Err("INTENT_PIN_MISMATCH")}
 let key=VerifyingKey::from_public_key_der(signer).map_err(|_|"INTENT_KEY_INVALID")?;
 let sig=Signature::from_slice(signature).map_err(|_|"INTENT_SIGNATURE_INVALID")?;
 key.verify_strict(&message(i),&sig).map_err(|_|"INTENT_SIGNATURE_INVALID")
}
pub fn reconcile(i:&Intent,signature:&[u8],signer:&[u8],expected_commitment:&str,before:&[u8],observed:Option<&[u8]>,p:&Policy,pin:&Highwater,head:&str,e:&Envelope)->Result<Observation,&'static str>{
 verify(i,signature,signer,expected_commitment,before,p,pin,head,e)?;
 Ok(observe(before,observed,p,pin,head,e))
}
