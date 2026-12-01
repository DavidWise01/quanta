// ALCHEMICAL-171R — read-only interruption classification. .dlw
use alchemical_169r::{Policy,Anchor,Entry,prepare,replay,LIMIT,ROW_LIMIT};
use serde::{Serialize,Deserialize};
use sha2::{Digest,Sha256};
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Intent{pub registry:String,pub trust:String,pub anchor_count:u64,pub anchor_head:String,pub before_count:u64,pub before_head:String,pub before_bytes:usize,pub before_sha256:String,pub append_bytes:usize,pub append_sha256:String,pub after_head:String,pub after_sha256:String,pub authority:String}
pub fn commitment(i:&Intent)->String{hash(serde_json::json!(["ALCHEMICAL-171R:intent:v1",i,false]).to_string().as_bytes())}
pub fn plan(before:&[u8],p:&Policy,a:&Anchor,expected:&str,e:&Entry)->Result<(Intent,Vec<u8>),&'static str>{
 let row=prepare(before,p,a,expected,e)?;
 let state=replay(before,p,a)?;
 let mut h=Sha256::new();h.update(before);h.update(&row);
 let i=Intent{registry:p.registry.into(),trust:p.external_trust.into(),anchor_count:a.count,anchor_head:a.head.into(),before_count:state.count,before_head:state.head,before_bytes:before.len(),before_sha256:hash(before),append_bytes:row.len(),append_sha256:hash(&row),after_head:e.head.clone(),after_sha256:hex::encode(h.finalize()),authority:"HOLD".into()};
 Ok((i,row))
}
#[derive(Debug,PartialEq,Eq)]
pub enum Class{Original,Incomplete{matching_bytes:usize},Complete,Divergent}
#[derive(Debug,PartialEq,Eq)]
pub struct Observation{pub class:Class,pub observed_sha256:String,pub observed_bytes:usize,pub authority:&'static str,pub mutation_authorized:bool}
pub fn observe(i:&Intent,external_pin:&str,before:&[u8],append:&[u8],observed:&[u8],p:&Policy,a:&Anchor)->Result<Observation,&'static str>{
 if before.len()>LIMIT||append.len()>ROW_LIMIT||observed.len()>LIMIT{return Err("LIMIT")}
 if commitment(i)!=external_pin{return Err("INTENT_PIN_MISMATCH")}
 let e:Entry=serde_json::from_slice(append).map_err(|_|"APPEND_INVALID")?;
 let (expected,row)=plan(before,p,a,&i.before_head,&e)?;
 if &expected!=i||row!=append{return Err("INTENT_CONTEXT_MISMATCH")}
 let class=if observed==before{Class::Original}
 else if let Some(tail)=observed.strip_prefix(before){
 if tail==append{let s=replay(observed,p,&Anchor{count:e.sequence,head:&e.head})?;if s.count!=e.sequence||s.head!=i.after_head{return Err("SUCCESSOR_MISMATCH")}Class::Complete}
 else if append.starts_with(tail){Class::Incomplete{matching_bytes:tail.len()}}
 else{Class::Divergent}
 }else{Class::Divergent};
 Ok(Observation{class,observed_sha256:hash(observed),observed_bytes:observed.len(),authority:"HOLD",mutation_authorized:false})
}
