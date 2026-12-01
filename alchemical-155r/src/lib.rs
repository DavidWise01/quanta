// ALCHEMICAL-155R — temporal recovery testimony, in-memory admission. .dlw
use alchemical_140r::{Policy,Highwater};
use alchemical_154r::{Witnesses,ROLES};
use ed25519_dalek::{VerifyingKey,Signature,pkcs8::DecodePublicKey};
use serde::{Serialize,Deserialize};
use sha2::{Digest,Sha256};
use std::collections::BTreeSet;
pub const AUTHORITY:&str="HOLD";
pub const CAPACITY:usize=8192;
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
fn hex64(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))}
fn key(b:&[u8])->Result<VerifyingKey,&'static str>{VerifyingKey::from_public_key_der(b).map_err(|_|"KEY_INVALID")}
fn check(k:&VerifyingKey,m:&[u8],s:&[u8])->Result<(),&'static str>{let sig=Signature::from_slice(s).map_err(|_|"SIGNATURE_INVALID")?;k.verify_strict(m,&sig).map_err(|_|"SIGNATURE_INVALID")}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Challenge{
 pub registry:String,pub nonce:String,pub sequence:u64,pub previous:String,
 pub receipt:String,pub witness_trust:String,pub issuer:String,
 pub highwater_records:u64,pub highwater_head:String
}
pub fn issue_message(c:&Challenge)->Vec<u8>{serde_json::json!(["ALCHEMICAL-155R:issue:v1",c,AUTHORITY,false]).to_string().into_bytes()}
pub fn challenge_id(c:&Challenge)->String{hash(&issue_message(c))}
pub fn witness_message(c:&Challenge,role:&str)->Vec<u8>{serde_json::json!(["ALCHEMICAL-155R:fresh:v1",challenge_id(c),role,AUTHORITY,false]).to_string().into_bytes()}
pub struct Evidence<'a>{
 pub wire:&'a [u8],pub receipt_pin:&'a str,pub retained:&'a [u8],pub append:&'a [u8],pub journal:&'a [u8],pub lock:Option<&'a [u8]>,
 pub intent_signer:&'a [u8],pub intent_pin:&'a str
}
pub struct Proof<'a>{pub issuer_signature:&'a [u8],pub witnesses:Witnesses<'a>,pub fresh_signatures:[&'a [u8];3]}
#[derive(Debug,PartialEq,Eq)]
pub struct Admission{pub sequence:u64,pub head:String,pub challenge:String,pub receipt:String,pub authority:&'static str}
pub struct Registry{identity:String,issuer:Vec<u8>,sequence:u64,head:String,used:BTreeSet<String>}
impl Registry{
 pub fn new(identity:&str,issuer:&[u8])->Result<Self,&'static str>{
 if !hex64(identity){return Err("REGISTRY_INVALID")}key(issuer)?;
 Ok(Self{identity:identity.into(),issuer:issuer.to_vec(),sequence:0,head:"0".repeat(64),used:BTreeSet::new()})
 }
 pub fn head(&self)->&str{&self.head}
 pub fn sequence(&self)->u64{self.sequence}
 pub fn admit(&mut self,c:&Challenge,e:&Evidence,p:&Policy,pin:&Highwater,proof:&Proof)->Result<Admission,&'static str>{
 if c.registry!=self.identity||c.issuer!=hash(&self.issuer){return Err("ISSUER_CONTEXT_MISMATCH")}
 if !hex64(&c.nonce)||c.nonce=="0".repeat(64){return Err("CHALLENGE_INVALID")}
 if self.used.contains(&c.nonce){return Err("CHALLENGE_REPLAY")}
 if self.used.len()>=CAPACITY{return Err("REGISTRY_FULL")}
 if self.sequence.checked_add(1)!=Some(c.sequence)||c.previous!=self.head{return Err("STALE_ANCESTRY")}
 if c.receipt!=e.receipt_pin||c.witness_trust!=proof.witnesses.external_trust||c.highwater_records!=pin.records||c.highwater_head!=pin.head{return Err("CHALLENGE_CONTEXT_MISMATCH")}
 let issuer=key(&self.issuer)?;
 for der in [p.issuer,p.witnesses[0],p.witnesses[1],p.witnesses[2],e.intent_signer,proof.witnesses.keys[0],proof.witnesses.keys[1],proof.witnesses.keys[2]]{
 if key(der)?.to_bytes()==issuer.to_bytes(){return Err("KEY_REUSE")}
 }
 check(&issuer,&issue_message(c),proof.issuer_signature)?;
 let verified=alchemical_154r::verify(e.wire,e.receipt_pin,e.retained,e.append,e.journal,e.lock,e.intent_signer,e.intent_pin,p,pin,&proof.witnesses)?;
 for j in 0..3{check(&key(proof.witnesses.keys[j])?,&witness_message(c,ROLES[j]),proof.fresh_signatures[j])?;}
 let id=challenge_id(c);
 let head=hash(serde_json::json!(["ALCHEMICAL-155R:consume:v1",self.head,c.sequence,id,verified.witness_commitment,hex::encode(proof.issuer_signature),proof.fresh_signatures.map(hex::encode),AUTHORITY,false]).to_string().as_bytes());
 self.used.insert(c.nonce.clone());self.sequence=c.sequence;self.head=head.clone();
 Ok(Admission{sequence:c.sequence,head,challenge:id,receipt:c.receipt.clone(),authority:AUTHORITY})
 }
}
pub fn issuer_id(der:&[u8])->String{hash(der)}
