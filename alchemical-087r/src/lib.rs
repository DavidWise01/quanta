use sha2::{Digest,Sha256};
use serde::{Deserialize,Serialize};
const DIGEST:&str="2613119fa9a798909408a30947fdfdd1014b46c8613fc1d5d97b90d871a04420";
const ZERO:&str="0000000000000000000000000000000000000000000000000000000000000000";
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct Receipt {pub sequence:usize,pub previous:String,pub hash:String,pub calls:u64,pub digest:String,pub linear_bytes:u64,pub output_bytes:u64,pub authority:String}
#[derive(Clone,Debug,Serialize,Deserialize)]
pub struct Witness {pub sequence:usize,pub hash:String}
pub fn canonical_hash(n:usize,p:&str)->String {
 let pre=serde_json::json!(["ALCHEMICAL-085:v1",n,p,46440,DIGEST,1114112,185760,"HOLD"]).to_string();
 format!("{:x}",Sha256::digest(pre.as_bytes()))
}
fn hex(s:&str)->bool {s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))}
pub fn reconcile(rows:&[Receipt],w:Option<&Witness>)->&'static str {
 if rows.len()>1024{return "INVALID"}
 let mut prev=ZERO;
 for (i,r) in rows.iter().enumerate(){
 if r.sequence!=i+1||r.previous!=prev||r.calls!=46440||r.digest!=DIGEST||r.linear_bytes!=1114112||r.output_bytes!=185760||r.authority!="HOLD"||r.hash!=canonical_hash(i+1,prev){return "INVALID"}
 prev=&r.hash;
 }
 let Some(w)=w else{return "UNWITNESSED"};
 if w.sequence>1024||!hex(&w.hash)||(w.sequence==0&&w.hash!=ZERO){return "INVALID_WITNESS"}
 if rows.len()<w.sequence{return "ROLLBACK"}
 let ancestor=if w.sequence==0{ZERO}else{&rows[w.sequence-1].hash};
 if ancestor!=w.hash{return "FORK"}
 if rows.len()==w.sequence{"MATCH"}else{"EXTENSION"}
}
#[cfg(test)]
mod tests {
 use super::*;
 #[test] fn classifications(){
 let mut rows=Vec::new();let mut previous=ZERO.to_string();
 for sequence in 1..=1024 {
 let hash=canonical_hash(sequence,&previous);
 rows.push(Receipt{sequence,previous:previous.clone(),hash:hash.clone(),calls:46440,digest:DIGEST.into(),linear_bytes:1114112,output_bytes:185760,authority:"HOLD".into()});previous=hash;
 }
 let w=Witness{sequence:512,hash:rows[511].hash.clone()};
 assert_eq!(reconcile(&rows[..512],Some(&w)),"MATCH");
 assert_eq!(reconcile(&rows[..511],Some(&w)),"ROLLBACK");
 assert_eq!(reconcile(&rows,Some(&w)),"EXTENSION");
 assert_eq!(reconcile(&rows,Some(&Witness{sequence:512,hash:"f".repeat(64)})),"FORK");
 assert_eq!(reconcile(&rows,None),"UNWITNESSED");
 assert_eq!(reconcile(&[rows[0].clone(),rows[0].clone()],Some(&w)),"INVALID");
 assert_eq!(reconcile(&[rows[1].clone(),rows[0].clone()],Some(&w)),"INVALID");
 let mut bad=rows[0].clone();bad.calls=0;
 assert_eq!(reconcile(&[bad],Some(&w)),"INVALID");
 assert_eq!(reconcile(&rows,Some(&Witness{sequence:1025,hash:ZERO.into()})),"INVALID_WITNESS");
 assert_eq!(reconcile(&rows,Some(&Witness{sequence:1024,hash:previous})),"MATCH");
 assert_eq!(reconcile(&[],Some(&Witness{sequence:0,hash:ZERO.into()})),"MATCH");
 rows.push(rows[0].clone());assert_eq!(reconcile(&rows,Some(&w)),"INVALID");
 }
}
