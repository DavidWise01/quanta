// ALCHEMICAL-134R — context-bound fault seals. .dlw
use alchemical_129r::{canonical,Anchor,Match,LIMIT};
use ed25519_dalek::{VerifyingKey,Signature,pkcs8::DecodePublicKey};
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest,Sha256};
use std::{io::BufRead,collections::HashMap};
pub const AUTHORITY:&str="HOLD";
pub const RECORD_LIMIT:usize=512;
pub const INVENTORY_LIMIT:usize=32768;
const MAX:u64=9007199254740991;
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
fn hex64(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))}
#[derive(Deserialize)]
struct Record{seq:u64,prev:String,kind:String,challenge:String,trust:String,binding:String,digest:String}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Fault {
 pub classification:&'static str,
 pub coordinate:&'static str,
 pub byte_offset:Option<usize>,
 pub record_sequence:Option<u64>,
 pub preceding_digest:Option<String>,
 pub authority:&'static str,
 pub observed_bytes:usize,
 pub observed_sha256:String
}
fn fault(classification:&'static str,coordinate:&'static str,byte_offset:Option<usize>,record_sequence:Option<u64>,head:Option<&str>,observed_bytes:usize,observed_sha256:String)->Fault{
 Fault{classification,coordinate,byte_offset,record_sequence,preceding_digest:head.map(str::to_owned),authority:AUTHORITY,observed_bytes,observed_sha256}
}
pub fn stream(mut reader:impl BufRead,a:&Anchor,spki:&[u8],journal:&str,minimum:u64)->Result<Match,Fault>{
 let pre=|c|fault(c,"PRE_ADMISSION",None,None,None,0,hash(b""));
 if !hex64(journal)||a.journal_id!=journal||a.records>MAX||minimum>MAX||!hex64(&a.head)||!hex64(&a.key_id)||a.signature.len()!=128||!a.signature.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b)){return Err(pre("ANCHOR_INVALID"))}
 let key=VerifyingKey::from_public_key_der(spki).map_err(|_|pre("ANCHOR_INVALID"))?;
 if hash(spki)!=a.key_id{return Err(pre("ANCHOR_INVALID"))}
 let sig=Signature::from_slice(&hex::decode(&a.signature).map_err(|_|pre("ANCHOR_INVALID"))?).map_err(|_|pre("ANCHOR_INVALID"))?;
 key.verify_strict(json!(["ALCHEMICAL-123R:v1",a.journal_id,a.records,a.head,a.key_id]).to_string().as_bytes(),&sig).map_err(|_|pre("ANCHOR_INVALID"))?;
 if a.records<minimum{return Err(pre("ANCHOR_STALE"))}
 let mut row=Vec::with_capacity(RECORD_LIMIT);
 let mut total=0usize;let mut digest=Sha256::new();
 let mut seq=0u64;let mut head="0".repeat(64);
 let mut prefix=if a.records==0{Some(head.clone())}else{None};
 let mut inventory:HashMap<String,(String,String,bool)>=HashMap::new();
 loop{
 let buf=reader.fill_buf().map_err(|_|fault("READ_FAILURE","NEXT_BYTE",Some(total+1),Some(seq+1),Some(&head),total,hex::encode(digest.clone().finalize())))?;
 if buf.is_empty(){break}
 let total_left=LIMIT-total;
 let row_left=RECORD_LIMIT-row.len();
 let inspect=buf.len().min(total_left.min(row_left)+1);
 let n=buf[..inspect].iter().position(|&b|b==10).map_or(inspect,|i|i+1);
 if n>total_left && total_left<=row_left{return Err(fault("SNAPSHOT_INVALID","RESOURCE_BYTE",Some(total+n),Some(seq+1),Some(&head),total+n,{let mut d=digest.clone();d.update(&buf[..n]);hex::encode(d.finalize())}))}
 if n>row_left{return Err(fault("RECORD_LIMIT","RESOURCE_BYTE",Some(total+n),Some(seq+1),Some(&head),total+n,{let mut d=digest.clone();d.update(&buf[..n]);hex::encode(d.finalize())}))}
 if n>total_left{return Err(fault("SNAPSHOT_INVALID","RESOURCE_BYTE",Some(total+n),Some(seq+1),Some(&head),total+n,{let mut d=digest.clone();d.update(&buf[..n]);hex::encode(d.finalize())}))}
 total+=n;digest.update(&buf[..n]);row.extend_from_slice(&buf[..n]);
 let complete=row.last()==Some(&10);reader.consume(n);
 if !complete{continue}
 let record_fault=|c|fault(c,"RECORD_END",Some(total),Some(seq+1),Some(&head),total,hex::encode(digest.clone().finalize()));
 canonical(&row).map_err(record_fault)?;
 let r:Record=serde_json::from_slice(&row).map_err(|_|record_fault("JOURNAL_INVALID"))?;
 if r.seq!=seq+1||r.prev!=head||hash(json!([r.seq,r.prev,r.kind,r.challenge,r.trust,r.binding]).to_string().as_bytes())!=r.digest{return Err(record_fault("JOURNAL_INVALID"))}
 match r.kind.as_str(){
 "ISSUE"=>{if inventory.contains_key(&r.challenge){return Err(record_fault("JOURNAL_INVALID"))}if inventory.len()>=INVENTORY_LIMIT{return Err(record_fault("INVENTORY_LIMIT"))}inventory.insert(r.challenge,(r.trust,r.binding,false));},
 "CONSUME"=>{let i=inventory.get_mut(&r.challenge).ok_or_else(||record_fault("JOURNAL_INVALID"))?;if i.2||i.0!=r.trust||i.1!=r.binding{return Err(record_fault("JOURNAL_INVALID"))}i.2=true;},
 _=>return Err(record_fault("JOURNAL_INVALID"))
 }
 seq=r.seq;head=r.digest;if seq==a.records{prefix=Some(head.clone())}row.clear();
 }
 if !row.is_empty(){return Err(fault("NONCANONICAL_BYTES","EOF",Some(total+1),Some(seq+1),Some(&head),total,hex::encode(digest.clone().finalize())))}
 if seq<a.records{return Err(fault("ROLLBACK_DETECTED","EOF",Some(total+1),None,Some(&head),total,hex::encode(digest.clone().finalize())))}
 if prefix.as_deref()!=Some(a.head.as_str()){return Err(fault("DIVERGENT_PREFIX","EOF",Some(total+1),None,Some(&head),total,hex::encode(digest.clone().finalize())))}
 Ok(Match{records:seq,head,extension:seq-a.records,snapshot_sha256:hex::encode(digest.finalize())})
}

// Fixed array preimage, UTF-8 JSON without trailing LF. Context includes supplied
// checkpoint even when its signature fails. A seal is not an authenticated receipt.
pub fn canonical_fault(f:&Fault,a:&Anchor,spki:&[u8],journal:&str,minimum:u64)->Vec<u8>{
 json!(["ALCHEMICAL-134R:v1",journal,minimum,hash(spki),
 [a.journal_id,a.records,a.head,a.key_id,a.signature],
 [f.classification,f.coordinate,f.byte_offset,f.record_sequence,f.preceding_digest,f.authority,f.observed_bytes,f.observed_sha256]]).to_string().into_bytes()
}
pub fn seal_fault(f:&Fault,a:&Anchor,spki:&[u8],journal:&str,minimum:u64)->String{
 hash(&canonical_fault(f,a,spki,journal,minimum))
}
