// ALCHEMICAL-156R — authenticated restart replay; append preparation only. .dlw
use alchemical_155r::{Registry,Challenge,Evidence,Proof,Admission};
use alchemical_154r::Witnesses;
use alchemical_140r::{Policy,Highwater};
use serde::{Serialize,Deserialize};
use sha2::{Digest,Sha256};
pub const AUTHORITY:&str="HOLD";
pub const LIMIT:usize=64*1024*1024;
pub const ROW_LIMIT:usize=8192;
pub struct Anchor<'a>{pub count:u64,pub head:&'a str}
pub struct Trust<'a>{pub identity:&'a str,pub issuer:&'a [u8],pub witness_keys:[&'a [u8];3],pub witness_trust:&'a str}
#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry{
 pub challenge:Challenge,pub issuer_signature:String,
 pub historical_signatures:[String;3],pub fresh_signatures:[String;3],
 pub evidence_id:String,pub head:String
}
pub struct Historical<'a>{pub evidence:Evidence<'a>,pub policy:Policy<'a>,pub highwater:Highwater<'a>}
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
fn canonical(e:&Entry)->Result<Vec<u8>,&'static str>{
 let mut b=serde_json::to_vec(e).map_err(|_|"ROW_INVALID")?;b.push(10);
 if b.len()>ROW_LIMIT{return Err("ROW_LIMIT")}Ok(b)
}
pub fn evidence_id(e:&Evidence)->String{
 hash(serde_json::json!(["ALCHEMICAL-156R:evidence:v1",e.receipt_pin,hash(e.wire),hash(e.retained),hash(e.append),hash(e.journal),e.lock.map(hash),hash(e.intent_signer),e.intent_pin]).to_string().as_bytes())
}
fn signature(s:&str)->Result<Vec<u8>,&'static str>{
 if s.len()!=128{return Err("SIGNATURE_WIRE_INVALID")}
 let b=hex::decode(s).map_err(|_|"SIGNATURE_WIRE_INVALID")?;
 if hex::encode(&b)!=s{return Err("SIGNATURE_WIRE_INVALID")}Ok(b)
}
fn apply(reg:&mut Registry,e:&Entry,t:&Trust,h:&Historical)->Result<Admission,&'static str>{
 if evidence_id(&h.evidence)!=e.evidence_id{return Err("EVIDENCE_ID_MISMATCH")}
 let issuer=signature(&e.issuer_signature)?;
 let [a,b,c]=&e.historical_signatures;let old=[signature(a)?,signature(b)?,signature(c)?];
 let [a,b,c]=&e.fresh_signatures;let fresh=[signature(a)?,signature(b)?,signature(c)?];
 let proof=Proof{issuer_signature:&issuer,witnesses:Witnesses{keys:t.witness_keys,signatures:[&old[0],&old[1],&old[2]],external_trust:t.witness_trust},fresh_signatures:[&fresh[0],&fresh[1],&fresh[2]]};
 let a=reg.admit(&e.challenge,&h.evidence,&h.policy,&h.highwater,&proof)?;
 if a.head!=e.head{return Err("ENTRY_HEAD_MISMATCH")}Ok(a)
}
// Resolver supplies authenticated historical evidence by content identity.
// Missing evidence fails closed. Registry state is never returned on failure.
pub fn replay<'a>(bytes:&[u8],t:&Trust,anchor:&Anchor,mut resolve:impl FnMut(&str)->Option<Historical<'a>>)->Result<Registry,&'static str>{
 if bytes.len()>LIMIT{return Err("JOURNAL_LIMIT")}
 if !bytes.is_empty()&&bytes.last()!=Some(&10){return Err("TORN_JOURNAL")}
 let mut reg=Registry::new(t.identity,t.issuer)?;
 if anchor.count==0&&reg.head()!=anchor.head{return Err("ANCHOR_MISMATCH")}
 for row in bytes.split_inclusive(|b|*b==10){
 if row.len()>ROW_LIMIT{return Err("ROW_LIMIT")}
 let e:Entry=serde_json::from_slice(row).map_err(|_|"ROW_INVALID")?;
 if canonical(&e)?!=row{return Err("ROW_NONCANONICAL")}
 let h=resolve(&e.evidence_id).ok_or("EVIDENCE_UNAVAILABLE")?;
 apply(&mut reg,&e,t,&h)?;
 if reg.sequence()==anchor.count&&reg.head()!=anchor.head{return Err("ANCHOR_MISMATCH")}
 }
 if reg.sequence()<anchor.count{return Err("ROLLBACK_DETECTED")}Ok(reg)
}
// Returns only the new canonical row; caller must retain evidence and
// implement durable exclusive append plus externally retained highwater.
pub fn prepare<'a>(bytes:&[u8],t:&Trust,anchor:&Anchor,expected_head:&str,mut resolve:impl FnMut(&str)->Option<Historical<'a>>,c:&Challenge,h:&Historical,proof:&Proof)->Result<Vec<u8>,&'static str>{
 let mut reg=replay(bytes,t,anchor,&mut resolve)?;
 if reg.head()!=expected_head{return Err("STALE_HEAD")}
 if proof.witnesses.keys!=t.witness_keys||proof.witnesses.external_trust!=t.witness_trust{return Err("WITNESS_TRUST_MISMATCH")}
 let a=reg.admit(c,&h.evidence,&h.policy,&h.highwater,proof)?;
 let e=Entry{challenge:c.clone(),issuer_signature:hex::encode(proof.issuer_signature),historical_signatures:proof.witnesses.signatures.map(hex::encode),fresh_signatures:proof.fresh_signatures.map(hex::encode),evidence_id:evidence_id(&h.evidence),head:a.head};
 let row=canonical(&e)?;
 if row.len()>LIMIT-bytes.len(){return Err("JOURNAL_LIMIT")}Ok(row)
}
