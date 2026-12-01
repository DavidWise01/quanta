// ALCHEMICAL-135R — role-bound fault witnesses. .dlw
use alchemical_134r::{Fault,seal_fault};
use alchemical_129r::Anchor;
use ed25519_dalek::{Signature,VerifyingKey,pkcs8::DecodePublicKey};
use sha2::{Digest,Sha256};
use serde_json::json;
pub const ROLES:[&str;3]=["SOURCE","EXECUTION","ARTIFACT"];
pub const AUTHORITY:&str="HOLD";
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
fn hex64(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))}
pub struct TrustedKey<'a>{pub role:&'a str,pub spki:&'a [u8]}
pub struct Witness<'a>{pub role:&'a str,pub key_id:&'a str,pub signature:&'a [u8]}
#[derive(Debug,PartialEq,Eq)]
pub struct Verified{pub status:&'static str,pub seal:String,pub challenge:String,pub authority:&'static str}
pub fn message(role:&str,seal:&str,challenge:&str,key_id:&str)->Vec<u8>{
 json!(["ALCHEMICAL-135R:v1",role,seal,challenge,key_id,AUTHORITY]).to_string().into_bytes()
}
pub fn verify(f:&Fault,a:&Anchor,checkpoint_spki:&[u8],journal:&str,minimum:u64,challenge:&str,trust:&[TrustedKey],witnesses:&[Witness])->Result<Verified,&'static str>{
 if !hex64(challenge)||!hex64(journal)||f.authority!=AUTHORITY{return Err("CONTEXT_INVALID")}
 if trust.len()!=3||witnesses.len()!=3{return Err("WITNESS_COUNT")}
 let seal=seal_fault(f,a,checkpoint_spki,journal,minimum);
 let mut identities=Vec::with_capacity(3);
 for role in ROLES{
 let mut ts=trust.iter().filter(|t|t.role==role);
 let t=ts.next().ok_or("ROLE_INVALID")?;
 if ts.next().is_some(){return Err("ROLE_INVALID")}
 let mut ws=witnesses.iter().filter(|w|w.role==role);
 let w=ws.next().ok_or("ROLE_INVALID")?;
 if ws.next().is_some(){return Err("ROLE_INVALID")}
 let key=VerifyingKey::from_public_key_der(t.spki).map_err(|_|"KEY_INVALID")?;
 let raw=key.to_bytes();
 if identities.contains(&raw){return Err("KEY_REUSE")}
 identities.push(raw);
 let kid=hash(t.spki);
 if w.key_id!=kid{return Err("KEY_MISMATCH")}
 let sig=Signature::from_slice(w.signature).map_err(|_|"SIGNATURE_INVALID")?;
 key.verify_strict(&message(role,&seal,challenge,&kid),&sig).map_err(|_|"SIGNATURE_INVALID")?;
 }
 Ok(Verified{status:"THREE_SIGNATURES_VALID_CUSTODY_UNVERIFIED",seal,challenge:challenge.to_owned(),authority:AUTHORITY})
}
