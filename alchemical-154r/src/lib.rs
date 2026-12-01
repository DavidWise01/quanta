// ALCHEMICAL-154R — role-separated recovery witnessing. .dlw
use alchemical_140r::{Policy,Highwater};
use alchemical_153r::Receipt;
use ed25519_dalek::{Signature,VerifyingKey,pkcs8::DecodePublicKey};
use sha2::{Digest,Sha256};
pub const AUTHORITY:&str="HOLD";
pub const ROLES:[&str;3]=["SOURCE","EXECUTION","ARTIFACT"];
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
fn key(b:&[u8])->Result<VerifyingKey,&'static str>{VerifyingKey::from_public_key_der(b).map_err(|_|"KEY_INVALID")}
pub fn trust_id(keys:[&[u8];3])->String{
 hash(serde_json::json!(["ALCHEMICAL-154R:trust:v1",ROLES,keys.map(hash)]).to_string().as_bytes())
}
pub fn message(receipt_pin:&str,trust:&str,role:&str)->Vec<u8>{
 serde_json::json!(["ALCHEMICAL-154R:witness:v1",receipt_pin,trust,role,AUTHORITY,false]).to_string().into_bytes()
}
pub struct Witnesses<'a>{pub keys:[&'a [u8];3],pub signatures:[&'a [u8];3],pub external_trust:&'a str}
#[derive(Debug,PartialEq,Eq)]
pub struct WitnessedReceipt{pub receipt:Receipt,pub receipt_commitment:String,pub trust_commitment:String,pub witness_commitment:String,pub authority:&'static str}
pub fn verify(wire:&[u8],receipt_pin:&str,retained:&[u8],append:&[u8],journal:&[u8],lock:Option<&[u8]>,intent_signer:&[u8],intent_pin:&str,p:&Policy,pin:&Highwater,w:&Witnesses)->Result<WitnessedReceipt,&'static str>{
 let r=alchemical_153r::verify(wire,receipt_pin,retained,append,journal,lock,intent_signer,intent_pin,p,pin)?;
 let trust=trust_id(w.keys);
 if trust!=w.external_trust{return Err("WITNESS_TRUST_MISMATCH")}
 let mut seen=std::collections::BTreeSet::new();
 for der in [p.issuer,p.witnesses[0],p.witnesses[1],p.witnesses[2],intent_signer]{
 if !seen.insert(key(der)?.to_bytes()){return Err("KEY_REUSE")}
 }
 for j in 0..3{
 let k=key(w.keys[j])?;
 if !seen.insert(k.to_bytes()){return Err("KEY_REUSE")}
 let s=Signature::from_slice(w.signatures[j]).map_err(|_|"WITNESS_SIGNATURE_INVALID")?;
 k.verify_strict(&message(receipt_pin,&trust,ROLES[j]),&s).map_err(|_|"WITNESS_SIGNATURE_INVALID")?;
 }
 let witness_commitment=hash(serde_json::json!(["ALCHEMICAL-154R:witness-set:v1",receipt_pin,trust,ROLES,w.signatures.map(hex::encode),AUTHORITY,false]).to_string().as_bytes());
 Ok(WitnessedReceipt{receipt:r,receipt_commitment:receipt_pin.into(),trust_commitment:trust,witness_commitment,authority:AUTHORITY})
}
