// ALCHEMICAL-166R detached custody. .dlw
use ed25519_dalek::{Signature,VerifyingKey};
use serde::{Serialize,Deserialize};
use sha2::{Digest,Sha256};
pub const ROLES:[&str;3]=["SOURCE","EXECUTION","ARTIFACT"];
pub const AUTHORITY:&str="HOLD";
pub fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
fn hex64(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))}
#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest{pub report:String,pub baseline:String,pub observed:String,pub source:String,pub workload:String,pub trust:String}
pub fn trust(keys:[[u8;32];3])->String{hash(serde_json::json!(["ALCHEMICAL-166R:trust:v1",ROLES,keys.map(hex::encode)]).to_string().as_bytes())}
pub fn message(m:&Manifest,role:&str)->Vec<u8>{serde_json::json!(["ALCHEMICAL-166R:witness:v1",m,role,AUTHORITY,false]).to_string().into_bytes()}
pub fn anchor(m:&Manifest)->String{hash(serde_json::json!(["ALCHEMICAL-166R:anchor:v1",m,AUTHORITY,false]).to_string().as_bytes())}
pub fn verify(m:&Manifest,report:&[u8],baseline:&[u8],observed:&[u8],keys:[[u8;32];3],signatures:[[u8;64];3],external_anchor:&str,external_trust:&str)->Result<(),&'static str>{
 if report.len()>32*1024*1024||baseline.len()>128*1024*1024||observed.len()>128*1024*1024{return Err("ARTIFACT_LIMIT")}
 if ![&m.report,&m.baseline,&m.observed,&m.source,&m.workload,&m.trust].iter().all(|s|hex64(s)){return Err("MANIFEST_FORMAT")}
 if anchor(m)!=external_anchor{return Err("ANCHOR_MISMATCH")}
 if keys[0]==keys[1]||keys[0]==keys[2]||keys[1]==keys[2]{return Err("KEY_REUSE")}
 if trust(keys)!=external_trust||m.trust!=external_trust{return Err("TRUST_MISMATCH")}
 if hash(report)!=m.report||hash(baseline)!=m.baseline||hash(observed)!=m.observed{return Err("ARTIFACT_MISMATCH")}
 for j in 0..3{let k=VerifyingKey::from_bytes(&keys[j]).map_err(|_|"KEY_INVALID")?;
 k.verify_strict(&message(m,ROLES[j]),&Signature::from_bytes(&signatures[j])).map_err(|_|"SIGNATURE_INVALID")?;}
 Ok(())
}
