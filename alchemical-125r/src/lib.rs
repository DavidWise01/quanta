// ALCHEMICAL-125R — bounded native ancestry verification. .dlw
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest,Sha256};
use ed25519_dalek::{Signature,VerifyingKey,pkcs8::DecodePublicKey};
use std::collections::{HashMap,HashSet};
pub const LIMIT:usize=16*1024*1024;
pub const AUTHORITY:&str="HOLD";
const MAX:u64=9007199254740991;
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
fn hex64(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record{seq:u64,prev:String,kind:String,challenge:String,trust:String,binding:String,digest:String}
#[derive(Deserialize)]
pub struct Anchor{pub journal_id:String,pub records:u64,pub head:String,pub key_id:String,pub signature:String}
#[derive(Debug,PartialEq,Eq)]
pub struct Match{pub records:u64,pub head:String,pub extension:u64,pub snapshot_sha256:String}
pub fn extension(bytes:&[u8],a:&Anchor,spki:&[u8],journal:&str,minimum:u64)->Result<Match,&'static str>{
 if bytes.len()>LIMIT{return Err("SNAPSHOT_INVALID")}
 if !hex64(journal)||a.journal_id!=journal||a.records>MAX||minimum>MAX||!hex64(&a.head)||!hex64(&a.key_id)||a.signature.len()!=128||!a.signature.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b)){return Err("ANCHOR_INVALID")}
 let key=VerifyingKey::from_public_key_der(spki).map_err(|_|"ANCHOR_INVALID")?;
 if hash(spki)!=a.key_id{return Err("ANCHOR_INVALID")}
 let sig=hex::decode(&a.signature).map_err(|_|"ANCHOR_INVALID")?;
 let sig=Signature::from_slice(&sig).map_err(|_|"ANCHOR_INVALID")?;
 let msg=json!(["ALCHEMICAL-123R:v1",a.journal_id,a.records,a.head,a.key_id]).to_string();
 key.verify_strict(msg.as_bytes(),&sig).map_err(|_|"ANCHOR_INVALID")?;
 if a.records<minimum{return Err("ANCHOR_STALE")}
 let raw=std::str::from_utf8(bytes).map_err(|_|"JOURNAL_INVALID")?;
 if !raw.is_empty()&&!raw.ends_with('\n'){return Err("JOURNAL_INVALID")}
 let mut seq=0u64;let mut head="0".repeat(64);
 let mut prefix=if a.records==0{Some(head.clone())}else{None};
 let mut issued=HashMap::new();let mut used=HashSet::new();
 for line in raw.split_terminator('\n'){
 let r:Record=serde_json::from_str(line).map_err(|_|"JOURNAL_INVALID")?;
 if r.seq!=seq+1||r.prev!=head||![&r.challenge,&r.trust,&r.binding,&r.digest].iter().all(|s|hex64(s)){return Err("JOURNAL_INVALID")}
 let pre=json!([r.seq,r.prev,r.kind,r.challenge,r.trust,r.binding]).to_string();
 if hash(pre.as_bytes())!=r.digest{return Err("JOURNAL_INVALID")}
 match r.kind.as_str(){
 "ISSUE"=>{if issued.insert(r.challenge.clone(),(r.trust,r.binding)).is_some(){return Err("JOURNAL_INVALID")}},
 "CONSUME"=>{if issued.get(&r.challenge)!=Some(&(r.trust,r.binding))||!used.insert(r.challenge){return Err("JOURNAL_INVALID")}},
 _=>return Err("JOURNAL_INVALID")
 }
 seq=r.seq;head=r.digest;if seq==a.records{prefix=Some(head.clone())}
 }
 if seq<a.records{return Err("ROLLBACK_DETECTED")}
 if prefix.as_deref()!=Some(a.head.as_str()){return Err("DIVERGENT_PREFIX")}
 Ok(Match{records:seq,head,extension:seq-a.records,snapshot_sha256:hash(bytes)})
}
