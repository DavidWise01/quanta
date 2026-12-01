// ALCHEMICAL-169R — witnessed qualification succession; preparation only. .dlw
use serde::{Serialize,Deserialize};
use sha2::{Digest,Sha256};
use ed25519_dalek::{Signature,VerifyingKey};
use std::collections::BTreeSet;
pub const AUTHORITY:&str="HOLD";
pub const ROLES:[&str;3]=["SOURCE","EXECUTION","ARTIFACT"];
pub const CAPACITY:usize=8192;
pub const ROW_LIMIT:usize=8192;
pub const LIMIT:usize=64*1024*1024;
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
fn hex64(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Receipt{
 pub schema:String,pub native_verifier:String,pub statistical_verifier:String,pub runtime_context:String,
 pub report:String,pub baseline:String,pub observed:String,pub source:String,pub workload:String,pub anchor:String,pub trust:String,
 pub samples:u64,pub contrasts:u64,pub status:String,pub authority:String,pub mutation_authorized:bool,pub independent_custody:String
}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sealed{pub receipt:Receipt,pub seal:String}
pub fn seal(r:&Receipt)->String{
 let mut b=serde_json::json!(["ALCHEMICAL-168R:receipt:v1",r]).to_string().into_bytes();b.push(10);hash(&b)
}
fn validate(s:&Sealed)->Result<(),&'static str>{
 let r=&s.receipt;
 if r.schema!="ALCHEMICAL-168R:v1"||r.authority!=AUTHORITY||r.mutation_authorized||r.independent_custody!="NOT_ESTABLISHED"||r.status!="RECONSTRUCTED_AND_SIGNATURES_VERIFIED"||r.samples!=288||r.contrasts!=48{return Err("RECEIPT_SCOPE")}
 if ![&r.native_verifier,&r.statistical_verifier,&r.runtime_context,&r.report,&r.baseline,&r.observed,&r.source,&r.workload,&r.anchor,&r.trust].iter().all(|s|hex64(s)){return Err("RECEIPT_FORMAT")}
 if seal(r)!=s.seal{return Err("SEAL_MISMATCH")}Ok(())
}
pub fn trust(keys:[[u8;32];3])->String{hash(serde_json::json!(["ALCHEMICAL-169R:trust:v1",ROLES,keys.map(hex::encode)]).to_string().as_bytes())}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry{pub registry:String,pub sequence:u64,pub previous:String,pub sealed:Sealed,pub witness_trust:String,pub signatures:[String;3],pub head:String}
pub fn message(e:&Entry,role:&str)->Vec<u8>{serde_json::json!(["ALCHEMICAL-169R:witness:v1",e.registry,e.sequence,e.previous,e.sealed.seal,e.witness_trust,role,AUTHORITY,false]).to_string().into_bytes()}
pub fn head(e:&Entry)->String{hash(serde_json::json!(["ALCHEMICAL-169R:head:v1",e.registry,e.sequence,e.previous,e.sealed.seal,e.witness_trust,e.signatures,AUTHORITY,false]).to_string().as_bytes())}
pub struct Policy<'a>{pub registry:&'a str,pub keys:[[u8;32];3],pub external_trust:&'a str}
pub struct Anchor<'a>{pub count:u64,pub head:&'a str}
#[derive(Debug,PartialEq,Eq)]
pub struct State{pub count:u64,pub head:String,pub authority:&'static str,seen:BTreeSet<String>}
fn policy(p:&Policy)->Result<(),&'static str>{
 if !hex64(p.registry)||p.keys[0]==p.keys[1]||p.keys[0]==p.keys[2]||p.keys[1]==p.keys[2]{return Err("POLICY_INVALID")}
 if trust(p.keys)!=p.external_trust{return Err("TRUST_MISMATCH")}Ok(())
}
fn apply(s:&mut State,e:&Entry,p:&Policy)->Result<(),&'static str>{
 validate(&e.sealed)?;
 if s.seen.contains(&e.sealed.receipt.report){return Err("REPORT_REPLAY")}
 if s.count>=CAPACITY as u64{return Err("REGISTRY_FULL")}
 if e.registry!=p.registry||e.witness_trust!=p.external_trust||e.sequence!=s.count+1||e.previous!=s.head{return Err("ANCESTRY_MISMATCH")}
 for j in 0..3{
 let k=VerifyingKey::from_bytes(&p.keys[j]).map_err(|_|"KEY_INVALID")?;
 let sig=hex::decode(&e.signatures[j]).map_err(|_|"SIGNATURE_INVALID")?;
 if sig.len()!=64||hex::encode(&sig)!=e.signatures[j]{return Err("SIGNATURE_INVALID")}
 let sig=Signature::from_slice(&sig).map_err(|_|"SIGNATURE_INVALID")?;
 k.verify_strict(&message(e,ROLES[j]),&sig).map_err(|_|"SIGNATURE_INVALID")?;
 }
 if head(e)!=e.head{return Err("HEAD_MISMATCH")}
 s.seen.insert(e.sealed.receipt.report.clone());s.count+=1;s.head=e.head.clone();Ok(())
}
pub fn encode(e:&Entry)->Result<Vec<u8>,&'static str>{let mut b=serde_json::to_vec(e).map_err(|_|"WIRE_INVALID")?;b.push(10);if b.len()>ROW_LIMIT{return Err("ROW_LIMIT")}Ok(b)}
pub fn replay(bytes:&[u8],p:&Policy,a:&Anchor)->Result<State,&'static str>{
 policy(p)?;if !hex64(a.head){return Err("ANCHOR_INVALID")}
 if bytes.len()>LIMIT{return Err("JOURNAL_LIMIT")}
 if !bytes.is_empty()&&bytes.last()!=Some(&10){return Err("TORN_JOURNAL")}
 let mut s=State{count:0,head:"0".repeat(64),authority:AUTHORITY,seen:BTreeSet::new()};
 if a.count==0&&a.head!=s.head{return Err("ANCHOR_MISMATCH")}
 for line in bytes.split_inclusive(|b|*b==10){
 if line.len()>ROW_LIMIT{return Err("ROW_LIMIT")}
 let e:Entry=serde_json::from_slice(line).map_err(|_|"WIRE_INVALID")?;
 if encode(&e)?!=line{return Err("NONCANONICAL")}
 apply(&mut s,&e,p)?;
 if s.count==a.count&&s.head!=a.head{return Err("ANCHOR_MISMATCH")}
 }
 if s.count<a.count{return Err("ROLLBACK_DETECTED")}Ok(s)
}
// Returns bytes only. No disk mutation or qualification execution is authorized.
pub fn prepare(bytes:&[u8],p:&Policy,a:&Anchor,expected_head:&str,e:&Entry)->Result<Vec<u8>,&'static str>{
 let mut s=replay(bytes,p,a)?;if s.head!=expected_head{return Err("STALE_HEAD")}
 apply(&mut s,e,p)?;let row=encode(e)?;if row.len()>LIMIT-bytes.len(){return Err("JOURNAL_LIMIT")}Ok(row)
}
