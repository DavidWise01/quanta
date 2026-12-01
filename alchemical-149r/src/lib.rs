// ALCHEMICAL-149R — authenticated exact append evidence. .dlw
use alchemical_148r::{decode,observe};
use alchemical_140r::{Policy,Highwater,replay,LIMIT};
use alchemical_145r::INTENT_LIMIT;
use sha2::{Digest,Sha256};
use std::{fs::File,io::Read,path::Path};
pub const AUTHORITY:&str="HOLD";
pub const APPEND_LIMIT:usize=4096;
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
#[derive(Debug,PartialEq,Eq)]
pub struct Receipt{
 pub classification:&'static str,pub intent_commitment:String,
 pub observed_sha256:String,pub observed_bytes:usize,
 pub append_sha256:String,pub matching_prefix_bytes:Option<usize>,
 pub authority:&'static str
}
// Append evidence is authenticated by the existing externally pinned signed
// intent. No new signer, private key, or regenerated envelope is required.
pub fn observe_prefix(retained:&[u8],append:&[u8],journal:&[u8],signer:&[u8],external_pin:&str,p:&Policy,pin:&Highwater)->Result<Receipt,&'static str>{
 let i=decode(retained,signer,external_pin,p,pin)?;
 if append.len()>APPEND_LIMIT{return Err("APPEND_EVIDENCE_LIMIT")}
 if append.len()!=i.append_bytes||hash(append)!=i.append_sha256{return Err("APPEND_EVIDENCE_MISMATCH")}
 let base=observe(retained,journal,signer,external_pin,p,pin)?;
 let (classification,matching)=if journal.len()<i.before_bytes||hash(&journal[..i.before_bytes])!=i.before_sha256{
 ("DIVERGENT_HISTORY",None)
 }else{
 let before=&journal[..i.before_bytes];
 let mut expected=before.to_vec();expected.extend_from_slice(append);
 if hash(&expected)!=i.successor_sha256{return Err("SUCCESSOR_COMMITMENT_MISMATCH")}
 let state=replay(&expected,p,pin).map_err(|_|"APPEND_AUTH_INVALID")?;
 if state.head!=i.successor_head||state.records!=i.sequence{return Err("APPEND_AUTH_INVALID")}
 let suffix=&journal[i.before_bytes..];
 if suffix.is_empty(){("PRESTATE_MATCH",Some(0))}
 else if suffix==append{("SUCCESSOR_MATCH",Some(append.len()))}
 else if suffix.len()<append.len()&&append.starts_with(suffix){("PARTIAL_APPEND_MATCH",Some(suffix.len()))}
 else{("DIVERGENT_HISTORY",None)}
 };
 Ok(Receipt{classification,intent_commitment:external_pin.into(),observed_sha256:base.observed_sha256,observed_bytes:base.observed_bytes,append_sha256:i.append_sha256,matching_prefix_bytes:matching,authority:AUTHORITY})
}
fn read(path:&Path,limit:usize)->Result<Vec<u8>,&'static str>{
 let f=File::open(path).map_err(|_|"READ_FAILURE")?;
 if !f.metadata().map_err(|_|"READ_FAILURE")?.is_file(){return Err("READ_FAILURE")}
 let mut b=Vec::new();f.take((limit+1) as u64).read_to_end(&mut b).map_err(|_|"READ_FAILURE")?;
 if b.len()>limit{return Err("READ_LIMIT")}Ok(b)
}
// Sidecar must be retained by a separate prewrite persistence gate.
// This observer never creates it and never releases quarantine.
pub fn observe_disk(root:&Path,signer:&[u8],external_pin:&str,p:&Policy,pin:&Highwater)->Result<Receipt,&'static str>{
 if external_pin.len()!=64||!external_pin.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b)){return Err("INTENT_PIN_MISMATCH")}
 let retained=read(&root.join(format!("intent-{external_pin}.json")),INTENT_LIMIT)?;
 let append=read(&root.join(format!("append-{external_pin}.bin")),APPEND_LIMIT)?;
 let journal=read(&root.join("journal.jsonl"),LIMIT)?;
 observe_prefix(&retained,&append,&journal,signer,external_pin,p,pin)
}
