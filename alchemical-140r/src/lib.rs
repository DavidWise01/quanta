// ALCHEMICAL-140R — authenticated append envelope replay. .dlw
use serde::{Serialize,Deserialize};
use serde_json::json;
use sha2::{Digest,Sha256};
use ed25519_dalek::{Signature,VerifyingKey,pkcs8::DecodePublicKey};
use std::collections::BTreeMap;
pub const AUTHORITY:&str="HOLD";
pub const LIMIT:usize=16*1024*1024;
pub const CAPACITY:usize=8192;
pub const ROLES:[&str;3]=["SOURCE","EXECUTION","ARTIFACT"];
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
fn hex64(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))}
#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Envelope{
 pub sequence:u64,pub previous:String,pub kind:String,pub challenge:String,
 pub seal:String,pub trust:String,pub signatures:Vec<String>,pub digest:String
}
pub struct Policy<'a>{pub journal:&'a str,pub issuer:&'a [u8],pub witnesses:[&'a [u8];3]}
pub struct Highwater<'a>{pub records:u64,pub head:&'a str}
#[derive(Debug,PartialEq,Eq)]
pub struct State{pub records:u64,pub head:String,pub authority:&'static str,inventory:BTreeMap<String,(String,bool)>}
impl State{pub fn consumed(&self,c:&str)->Option<bool>{self.inventory.get(c).map(|p|p.1)}}
pub fn trust_id(p:&Policy)->String{
 hash(json!(["ALCHEMICAL-140R:trust:v1",hash(p.issuer),p.witnesses.map(hash)]).to_string().as_bytes())
}
pub fn message(p:&Policy,e:&Envelope,role:&str)->Vec<u8>{
 json!(["ALCHEMICAL-140R:authorization:v1",p.journal,e.sequence,e.previous,e.kind,e.challenge,e.seal,e.trust,role,AUTHORITY]).to_string().into_bytes()
}
pub fn digest(p:&Policy,e:&Envelope)->String{
 hash(json!(["ALCHEMICAL-140R:entry:v1",p.journal,e.sequence,e.previous,e.kind,e.challenge,e.seal,e.trust,e.signatures]).to_string().as_bytes())
}
fn check(key:&VerifyingKey,msg:&[u8],sig:&str)->Result<(),&'static str>{
 if sig.len()!=128||!sig.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b)){return Err("SIGNATURE_INVALID")}
 let raw=hex::decode(sig).map_err(|_|"SIGNATURE_INVALID")?;
 let sig=Signature::from_slice(&raw).map_err(|_|"SIGNATURE_INVALID")?;
 key.verify_strict(msg,&sig).map_err(|_|"SIGNATURE_INVALID")
}
pub fn replay(bytes:&[u8],p:&Policy,pin:&Highwater)->Result<State,&'static str>{
 if bytes.len()>LIMIT{return Err("JOURNAL_LIMIT")}
 if !hex64(p.journal)||!hex64(pin.head)||pin.records>2*CAPACITY as u64{return Err("CONTEXT_INVALID")}
 let keys=[p.issuer,p.witnesses[0],p.witnesses[1],p.witnesses[2]].iter().map(|b|VerifyingKey::from_public_key_der(b).map_err(|_|"KEY_INVALID")).collect::<Result<Vec<_>,_>>()?;
 for i in 0..4{for j in 0..i{if keys[i].to_bytes()==keys[j].to_bytes(){return Err("KEY_REUSE")}}}
 let trust=trust_id(p);
 if !bytes.is_empty()&&bytes.last()!=Some(&10){return Err("TORN_TAIL_HOLD")}
 let raw=std::str::from_utf8(bytes).map_err(|_|"WIRE_INVALID")?;
 let mut s=State{records:0,head:"0".repeat(64),authority:AUTHORITY,inventory:BTreeMap::new()};
 let mut prefix=if pin.records==0{Some(s.head.clone())}else{None};
 for line in raw.split_terminator('\n'){
 let e:Envelope=serde_json::from_str(line).map_err(|_|"WIRE_INVALID")?;
 if serde_json::to_string(&e).map_err(|_|"WIRE_INVALID")?!=line{return Err("WIRE_INVALID")}
 if e.sequence!=s.records+1||e.previous!=s.head||!hex64(&e.challenge)||!hex64(&e.seal)||e.trust!=trust||e.digest!=digest(p,&e){return Err("ANCESTRY_INVALID")}
 match e.kind.as_str(){
 "ISSUE"=>{
 if s.inventory.contains_key(&e.challenge){return Err("CHALLENGE_REUSE")}
 if s.inventory.len()>=CAPACITY{return Err("INVENTORY_LIMIT")}
 if e.signatures.len()!=1{return Err("SIGNATURE_COUNT")}
 check(&keys[0],&message(p,&e,"ISSUER"),&e.signatures[0])?;
 s.inventory.insert(e.challenge.clone(),(e.seal.clone(),false));
 },
 "CONSUME"=>{
 let q=s.inventory.get_mut(&e.challenge).ok_or("CHALLENGE_UNKNOWN")?;
 if q.1{return Err("CHALLENGE_CONSUMED")}
 if q.0!=e.seal{return Err("ISSUANCE_MISMATCH")}
 if e.signatures.len()!=3{return Err("SIGNATURE_COUNT")}
 for i in 0..3{check(&keys[i+1],&message(p,&e,ROLES[i]),&e.signatures[i])?;}
 q.1=true;
 },
 _=>return Err("EVENT_INVALID")
 }
 s.records=e.sequence;s.head=e.digest;if s.records==pin.records{prefix=Some(s.head.clone())}
 }
 if s.records<pin.records{return Err("ROLLBACK_DETECTED")}
 if prefix.as_deref()!=Some(pin.head){return Err("DIVERGENT_PREFIX")}
 Ok(s)
}
// Stage a canonical append only after authenticated replay of the proposed successor.
// No filesystem mutation here; durable transactional integration is a separate gate.
pub fn prepare_append(bytes:&[u8],p:&Policy,pin:&Highwater,expected_head:&str,e:&Envelope)->Result<Vec<u8>,&'static str>{
 let s=replay(bytes,p,pin)?;
 if s.head!=expected_head{return Err("STALE_HEAD")}
 let mut row=serde_json::to_vec(e).map_err(|_|"WIRE_INVALID")?;row.push(10);
 if row.len()>LIMIT-bytes.len(){return Err("JOURNAL_LIMIT")}
 let mut proposed=bytes.to_vec();proposed.extend_from_slice(&row);
 replay(&proposed,p,pin)?;
 Ok(row)
}
