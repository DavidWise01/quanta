// ALCHEMICAL-128R — native strict journal byte language. .dlw
use crate::{extension,Anchor,Match,LIMIT};
use serde::{Deserialize,Serialize};
#[derive(Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
struct Wire{seq:u64,prev:String,kind:String,challenge:String,trust:String,binding:String,digest:String}
fn hex(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))}
pub fn canonical(bytes:&[u8])->Result<(),&'static str>{
 if bytes.len()>LIMIT{return Err("SNAPSHOT_INVALID")}
 if bytes.is_empty(){return Ok(())}
 if !bytes.is_ascii()||bytes.last()!=Some(&10){return Err("NONCANONICAL_BYTES")}
 let raw=std::str::from_utf8(bytes).map_err(|_|"NONCANONICAL_BYTES")?;
 for line in raw.split_terminator('\n'){
 let r:Wire=serde_json::from_str(line).map_err(|_|"NONCANONICAL_BYTES")?;
 if r.seq==0||r.seq>9007199254740991||!matches!(r.kind.as_str(),"ISSUE"|"CONSUME")||![&r.prev,&r.challenge,&r.trust,&r.binding,&r.digest].iter().all(|s|hex(s)){return Err("NONCANONICAL_BYTES")}
 if serde_json::to_string(&r).map_err(|_|"NONCANONICAL_BYTES")?!=line{return Err("NONCANONICAL_BYTES")}
 }
 Ok(())
}
pub fn admitted(bytes:&[u8],a:&Anchor,spki:&[u8],journal:&str,minimum:u64)->Result<Match,&'static str>{
 canonical(bytes)?;extension(bytes,a,spki,journal,minimum)
}
