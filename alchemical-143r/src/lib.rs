// ALCHEMICAL-143R — observation-only quarantine reconciliation. .dlw
use alchemical_140r::{Envelope,Policy,Highwater,prepare_append,replay,LIMIT};
use sha2::{Digest,Sha256};
use std::{fs::File,io::Read,path::Path};
pub const AUTHORITY:&str="HOLD";
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
#[derive(Debug,PartialEq,Eq)]
pub struct Observation{
 pub classification:&'static str,
 pub observed_sha256:Option<String>,
 pub observed_bytes:Option<usize>,
 pub matching_append_bytes:Option<usize>,
 pub authority:&'static str
}
fn result(classification:&'static str,b:Option<&[u8]>,matching:Option<usize>)->Observation{
 Observation{classification,observed_sha256:b.map(hash),observed_bytes:b.map(|v|v.len()),matching_append_bytes:matching,authority:AUTHORITY}
}
// The pre-state and proposed envelope must be supplied from trusted transaction
// evidence. This function cannot establish their custody or physical durability.
pub fn observe(before:&[u8],observed:Option<&[u8]>,p:&Policy,pin:&Highwater,expected_head:&str,e:&Envelope)->Observation{
 let row=match prepare_append(before,p,pin,expected_head,e){
 Ok(r)=>r,Err(_)=>return result("INSUFFICIENT_INTENT_EVIDENCE",None,None)
 };
 let b=match observed{Some(b) if b.len()<=LIMIT=>b,_=>return result("INSUFFICIENT_OBSERVATION",None,None)};
 if !b.starts_with(before){return result("DIVERGENT_HISTORY",Some(b),None)}
 let suffix=&b[before.len()..];
 if suffix.is_empty(){return result("PRESTATE_MATCH",Some(b),Some(0))}
 if suffix==row.as_slice(){
 return match replay(b,p,pin){
 Ok(s) if s.head==e.digest&&s.records==e.sequence=>result("SUCCESSOR_MATCH",Some(b),Some(row.len())),
 _=>result("DIVERGENT_HISTORY",Some(b),None)
 }
 }
 if suffix.len()<row.len()&&row.starts_with(suffix){return result("PARTIAL_APPEND_MATCH",Some(b),Some(suffix.len()))}
 result("DIVERGENT_HISTORY",Some(b),None)
}
pub fn read_observed(path:&Path)->Option<Vec<u8>>{
 let f=File::open(path).ok()?;
 if !f.metadata().ok()?.is_file(){return None}
 let mut b=Vec::new();f.take((LIMIT+1) as u64).read_to_end(&mut b).ok()?;
 if b.len()>LIMIT{return None}Some(b)
}
