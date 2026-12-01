// ALCHEMICAL-136R — single-use fault challenge ledger. .dlw
use alchemical_135r::{verify,TrustedKey,Witness,ROLES};
use alchemical_134r::{Fault,seal_fault};
use alchemical_129r::Anchor;
use sha2::{Digest,Sha256};
use serde_json::json;
use std::collections::BTreeMap;
pub const AUTHORITY:&str="HOLD";
pub const CAPACITY:usize=8192;
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
fn hex64(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))}
fn trust_id(trust:&[TrustedKey])->Result<String,&'static str>{
 if trust.len()!=3{return Err("WITNESS_COUNT")}
 let mut ids=Vec::new();
 for role in ROLES{
 let mut keys=trust.iter().filter(|k|k.role==role);
 let k=keys.next().ok_or("ROLE_INVALID")?;
 if keys.next().is_some(){return Err("ROLE_INVALID")}
 let id=hash(k.spki);
 if ids.contains(&id){return Err("KEY_REUSE")}
 ids.push(id);
 }
 Ok(hash(json!(["ALCHEMICAL-136R:trust:v1",ids]).to_string().as_bytes()))
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Entry{pub sequence:u64,pub previous:String,pub kind:&'static str,pub challenge:String,pub seal:String,pub trust:String,pub digest:String}
struct Pending{seal:String,trust:String,used:bool}
pub struct Ledger{head:String,entries:Vec<Entry>,inventory:BTreeMap<String,Pending>}
impl Default for Ledger{fn default()->Self{Self{head:"0".repeat(64),entries:Vec::new(),inventory:BTreeMap::new()}}}
impl Ledger{
 pub fn head(&self)->&str{&self.head}
 pub fn entries(&self)->&[Entry]{&self.entries}
 fn append(&mut self,kind:&'static str,challenge:&str,seal:&str,trust:&str)->Entry{
 let sequence=self.entries.len() as u64+1;
 let previous=self.head.clone();
 let digest=hash(json!(["ALCHEMICAL-136R:entry:v1",sequence,previous,kind,challenge,seal,trust]).to_string().as_bytes());
 let e=Entry{sequence,previous,kind,challenge:challenge.into(),seal:seal.into(),trust:trust.into(),digest};
 self.head=e.digest.clone();self.entries.push(e.clone());e
 }
 pub fn issue(&mut self,expected_head:&str,challenge:&str,seal:&str,trust:&[TrustedKey])->Result<Entry,&'static str>{
 if expected_head!=self.head{return Err("STALE_HEAD")}
 if !hex64(challenge)||!hex64(seal){return Err("CONTEXT_INVALID")}
 if self.inventory.contains_key(challenge){return Err("CHALLENGE_REUSE")}
 if self.inventory.len()>=CAPACITY{return Err("INVENTORY_LIMIT")}
 let t=trust_id(trust)?;
 self.inventory.insert(challenge.into(),Pending{seal:seal.into(),trust:t.clone(),used:false});
 Ok(self.append("ISSUE",challenge,seal,&t))
 }
 pub fn consume(&mut self,expected_head:&str,f:&Fault,a:&Anchor,spki:&[u8],journal:&str,minimum:u64,challenge:&str,trust:&[TrustedKey],witnesses:&[Witness])->Result<Entry,&'static str>{
 if expected_head!=self.head{return Err("STALE_HEAD")}
 let p=self.inventory.get(challenge).ok_or("CHALLENGE_UNKNOWN")?;
 if p.used{return Err("CHALLENGE_CONSUMED")}
 let t=trust_id(trust)?;
 let seal=seal_fault(f,a,spki,journal,minimum);
 if p.seal!=seal||p.trust!=t{return Err("ISSUANCE_MISMATCH")}
 let v=verify(f,a,spki,journal,minimum,challenge,trust,witnesses)?;
 if v.seal!=seal||v.authority!=AUTHORITY{return Err("VERIFICATION_MISMATCH")}
 self.inventory.get_mut(challenge).unwrap().used=true;
 Ok(self.append("CONSUME",challenge,&seal,&t))
 }
}
