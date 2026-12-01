// ALCHEMICAL-132R — deterministic first-fault streaming ancestry. .dlw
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
pub fn stream(mut reader:impl BufRead,a:&Anchor,spki:&[u8],journal:&str,minimum:u64)->Result<Match,&'static str>{
 if !hex64(journal)||a.journal_id!=journal||a.records>MAX||minimum>MAX||!hex64(&a.head)||!hex64(&a.key_id)||a.signature.len()!=128||!a.signature.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b)){return Err("ANCHOR_INVALID")}
 let key=VerifyingKey::from_public_key_der(spki).map_err(|_|"ANCHOR_INVALID")?;
 if hash(spki)!=a.key_id{return Err("ANCHOR_INVALID")}
 let sig=Signature::from_slice(&hex::decode(&a.signature).map_err(|_|"ANCHOR_INVALID")?).map_err(|_|"ANCHOR_INVALID")?;
 key.verify_strict(json!(["ALCHEMICAL-123R:v1",a.journal_id,a.records,a.head,a.key_id]).to_string().as_bytes(),&sig).map_err(|_|"ANCHOR_INVALID")?;
 if a.records<minimum{return Err("ANCHOR_STALE")}
 let mut row=Vec::with_capacity(RECORD_LIMIT);
 let mut total=0usize;let mut digest=Sha256::new();
 let mut seq=0u64;let mut head="0".repeat(64);
 let mut prefix=if a.records==0{Some(head.clone())}else{None};
 let mut inventory:HashMap<String,(String,String,bool)>=HashMap::new();
 loop{
 let buf=reader.fill_buf().map_err(|_|"READ_FAILURE")?;
 if buf.is_empty(){break}
 let total_left=LIMIT-total;
 let row_left=RECORD_LIMIT-row.len();
 let inspect=buf.len().min(total_left.min(row_left)+1);
 let n=buf[..inspect].iter().position(|&b|b==10).map_or(inspect,|i|i+1);
 if n>total_left && total_left<=row_left{return Err("SNAPSHOT_INVALID")}
 if n>row_left{return Err("RECORD_LIMIT")}
 if n>total_left{return Err("SNAPSHOT_INVALID")}
 total+=n;digest.update(&buf[..n]);row.extend_from_slice(&buf[..n]);
 let complete=row.last()==Some(&10);reader.consume(n);
 if !complete{continue}
 canonical(&row)?;
 let r:Record=serde_json::from_slice(&row).map_err(|_|"JOURNAL_INVALID")?;
 if r.seq!=seq+1||r.prev!=head||hash(json!([r.seq,r.prev,r.kind,r.challenge,r.trust,r.binding]).to_string().as_bytes())!=r.digest{return Err("JOURNAL_INVALID")}
 match r.kind.as_str(){
 "ISSUE"=>{if inventory.contains_key(&r.challenge){return Err("JOURNAL_INVALID")}if inventory.len()>=INVENTORY_LIMIT{return Err("INVENTORY_LIMIT")}inventory.insert(r.challenge,(r.trust,r.binding,false));},
 "CONSUME"=>{let i=inventory.get_mut(&r.challenge).ok_or("JOURNAL_INVALID")?;if i.2||i.0!=r.trust||i.1!=r.binding{return Err("JOURNAL_INVALID")}i.2=true;},
 _=>return Err("JOURNAL_INVALID")
 }
 seq=r.seq;head=r.digest;if seq==a.records{prefix=Some(head.clone())}row.clear();
 }
 if !row.is_empty(){return Err("NONCANONICAL_BYTES")}
 if seq<a.records{return Err("ROLLBACK_DETECTED")}
 if prefix.as_deref()!=Some(a.head.as_str()){return Err("DIVERGENT_PREFIX")}
 Ok(Match{records:seq,head,extension:seq-a.records,snapshot_sha256:hex::encode(digest.finalize())})
}
