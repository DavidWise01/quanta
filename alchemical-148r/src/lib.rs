// ALCHEMICAL-148R — disk-derived intent observation. .dlw
use alchemical_144r::{Intent,commitment,message};
use alchemical_140r::{Policy,Highwater,replay,trust_id,LIMIT};
use alchemical_145r::INTENT_LIMIT;
use ed25519_dalek::{VerifyingKey,Signature,pkcs8::DecodePublicKey};
use sha2::{Digest,Sha256};
use std::{fs::File,io::Read,path::Path};
pub const AUTHORITY:&str="HOLD";
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
fn hex64(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))}
#[derive(Debug,PartialEq,Eq)]
pub struct Receipt{pub classification:&'static str,pub observed_sha256:String,pub observed_bytes:usize,pub intent_commitment:String,pub authority:&'static str}
pub fn decode(bytes:&[u8],signer:&[u8],external_pin:&str,p:&Policy,pin:&Highwater)->Result<Intent,&'static str>{
 if bytes.len()>INTENT_LIMIT||bytes.last()!=Some(&10){return Err("INTENT_WIRE_INVALID")}
 let (domain,i,sig,key,stored): (String,Intent,String,String,String)=serde_json::from_slice(bytes).map_err(|_|"INTENT_WIRE_INVALID")?;
 let mut canonical=serde_json::to_vec(&serde_json::json!([domain,i,sig,key,stored])).map_err(|_|"INTENT_WIRE_INVALID")?;canonical.push(10);
 if canonical!=bytes||domain!="ALCHEMICAL-145R:retained:v1"{return Err("INTENT_WIRE_INVALID")}
 if !hex64(external_pin)||stored!=external_pin||commitment(&i)!=external_pin{return Err("INTENT_PIN_MISMATCH")}
 if key!=hex::encode(signer)||i.signer!=hash(signer){return Err("INTENT_KEY_MISMATCH")}
 if i.journal!=p.journal||i.trust!=trust_id(p)||i.pinned_records!=pin.records||i.pinned_head!=pin.head{return Err("INTENT_CONTEXT_MISMATCH")}
 if i.append_bytes==0||i.before_bytes>LIMIT||i.append_bytes>LIMIT-i.before_bytes||i.sequence==0||![&i.before_sha256,&i.append_sha256,&i.successor_sha256,&i.expected_head,&i.successor_head].iter().all(|x|hex64(x)){return Err("INTENT_SHAPE_INVALID")}
 let k=VerifyingKey::from_public_key_der(signer).map_err(|_|"INTENT_KEY_INVALID")?;
 for der in [p.issuer,p.witnesses[0],p.witnesses[1],p.witnesses[2]]{
 let w=VerifyingKey::from_public_key_der(der).map_err(|_|"KEY_INVALID")?;
 if k.to_bytes()==w.to_bytes(){return Err("INTENT_KEY_REUSE")}
 }
 let raw=hex::decode(&sig).map_err(|_|"INTENT_SIGNATURE_INVALID")?;
 if hex::encode(&raw)!=sig{return Err("INTENT_SIGNATURE_INVALID")}
 let signature=Signature::from_slice(&raw).map_err(|_|"INTENT_SIGNATURE_INVALID")?;
 k.verify_strict(&message(&i),&signature).map_err(|_|"INTENT_SIGNATURE_INVALID")?;
 Ok(i)
}
pub fn observe(retained:&[u8],journal:&[u8],signer:&[u8],external_pin:&str,p:&Policy,pin:&Highwater)->Result<Receipt,&'static str>{
 let i=decode(retained,signer,external_pin,p,pin)?;
 if journal.len()>LIMIT{return Err("JOURNAL_LIMIT")}
 let classification=if journal.len()<i.before_bytes||hash(&journal[..i.before_bytes])!=i.before_sha256{"DIVERGENT_HISTORY"}else{
 let before=&journal[..i.before_bytes];
 let s=replay(before,p,pin).map_err(|_|"PRESTATE_AUTH_INVALID")?;
 if s.head!=i.expected_head||s.records.checked_add(1)!=Some(i.sequence){return Err("PRESTATE_AUTH_INVALID")}
 let suffix=&journal[i.before_bytes..];
 if suffix.is_empty(){"PRESTATE_MATCH"}
 else if suffix.len()==i.append_bytes&&hash(suffix)==i.append_sha256&&hash(journal)==i.successor_sha256{
 let next=replay(journal,p,pin).map_err(|_|"SUCCESSOR_AUTH_INVALID")?;
 if next.head!=i.successor_head||next.records!=i.sequence{return Err("SUCCESSOR_AUTH_INVALID")}
 "SUCCESSOR_MATCH"
 }else if suffix.len()<i.append_bytes{"PARTIAL_SUFFIX_UNVERIFIED"}else{"DIVERGENT_HISTORY"}
 };
 Ok(Receipt{classification,observed_sha256:hash(journal),observed_bytes:journal.len(),intent_commitment:external_pin.into(),authority:AUTHORITY})
}
fn read(path:&Path,limit:usize)->Result<Vec<u8>,&'static str>{
 let f=File::open(path).map_err(|_|"READ_FAILURE")?;
 if !f.metadata().map_err(|_|"READ_FAILURE")?.is_file(){return Err("READ_FAILURE")}
 let mut b=Vec::new();f.take((limit+1) as u64).read_to_end(&mut b).map_err(|_|"READ_FAILURE")?;
 if b.len()>limit{return Err("READ_LIMIT")}Ok(b)
}
pub fn observe_disk(root:&Path,signer:&[u8],external_pin:&str,p:&Policy,pin:&Highwater)->Result<Receipt,&'static str>{
 if !hex64(external_pin){return Err("INTENT_PIN_MISMATCH")}
 let retained=read(&root.join(format!("intent-{external_pin}.json")),INTENT_LIMIT)?;
 let journal=read(&root.join("journal.jsonl"),LIMIT)?;
 observe(&retained,&journal,signer,external_pin,p,pin)
}
