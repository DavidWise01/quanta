// ALCHEMICAL-138R — durable structural replay; custody unverified. .dlw
use serde::{Serialize,Deserialize};
use sha2::{Digest,Sha256};
use std::{collections::BTreeMap,fs::{File,OpenOptions},io::{Read,Write},path::Path};
pub const LIMIT:usize=16*1024*1024;
pub const CAPACITY:usize=8192;
pub const AUTHORITY:&str="HOLD";
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
fn hex64(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wire{pub sequence:u64,pub previous:String,pub kind:String,pub challenge:String,pub seal:String,pub trust:String,pub digest:String}
impl From<&alchemical_136r::Entry> for Wire{
 fn from(e:&alchemical_136r::Entry)->Self{Self{sequence:e.sequence,previous:e.previous.clone(),kind:e.kind.into(),challenge:e.challenge.clone(),seal:e.seal.clone(),trust:e.trust.clone(),digest:e.digest.clone()}}
}
#[derive(Debug,PartialEq,Eq)]
pub struct Replay{pub head:String,pub records:u64,inventory:BTreeMap<String,(String,String,bool)>}
impl Replay{
 pub fn consumed(&self,c:&str)->Option<bool>{self.inventory.get(c).map(|p|p.2)}
 fn apply(&mut self,r:&Wire)->Result<(),&'static str>{
 if r.sequence!=self.records+1||r.previous!=self.head||![&r.challenge,&r.seal,&r.trust,&r.digest].iter().all(|s|hex64(s)){return Err("ANCESTRY_INVALID")}
 let d=hash(serde_json::json!(["ALCHEMICAL-136R:entry:v1",r.sequence,r.previous,r.kind,r.challenge,r.seal,r.trust]).to_string().as_bytes());
 if d!=r.digest{return Err("ANCESTRY_INVALID")}
 match r.kind.as_str(){
 "ISSUE"=>{if self.inventory.contains_key(&r.challenge){return Err("CHALLENGE_REUSE")}if self.inventory.len()>=CAPACITY{return Err("INVENTORY_LIMIT")}self.inventory.insert(r.challenge.clone(),(r.seal.clone(),r.trust.clone(),false));},
 "CONSUME"=>{let p=self.inventory.get_mut(&r.challenge).ok_or("CHALLENGE_UNKNOWN")?;if p.2{return Err("CHALLENGE_CONSUMED")}if p.0!=r.seal||p.1!=r.trust{return Err("ISSUANCE_MISMATCH")}p.2=true;},
 _=>return Err("EVENT_INVALID")
 }
 self.records=r.sequence;self.head=r.digest.clone();Ok(())
 }
}
pub fn replay(bytes:&[u8])->Result<Replay,&'static str>{
 if bytes.len()>LIMIT{return Err("JOURNAL_LIMIT")}
 if !bytes.is_empty()&&bytes.last()!=Some(&10){return Err("TORN_TAIL_HOLD")}
 let raw=std::str::from_utf8(bytes).map_err(|_|"WIRE_INVALID")?;
 let mut s=Replay{head:"0".repeat(64),records:0,inventory:BTreeMap::new()};
 for line in raw.split_terminator('\n'){
 let r:Wire=serde_json::from_str(line).map_err(|_|"WIRE_INVALID")?;
 if serde_json::to_string(&r).map_err(|_|"WIRE_INVALID")?!=line{return Err("WIRE_INVALID")}
 s.apply(&r)?;
 }
 Ok(s)
}
pub fn inspect(path:&Path)->Result<Replay,&'static str>{
 let mut bytes=Vec::new();
 File::open(path).map_err(|_|"READ_FAILURE")?.take((LIMIT+1) as u64).read_to_end(&mut bytes).map_err(|_|"READ_FAILURE")?;
 replay(&bytes)
}
// Cooperating writers only. Caller provisions the existing journal and lock path.
// A retained lock after uncertain write/sync requires manual reconciliation.
pub fn append(path:&Path,lock:&Path,expected_head:&str,entry:&alchemical_136r::Entry)->Result<Replay,&'static str>{
 if path==lock{return Err("LOCK_PATH_INVALID")}
 let guard=OpenOptions::new().write(true).create_new(true).open(lock).map_err(|_|"LOCK_HOLD")?;
 let result=(||{
 let mut bytes=Vec::new();
 File::open(path).map_err(|_|"READ_FAILURE")?.take((LIMIT+1) as u64).read_to_end(&mut bytes).map_err(|_|"READ_FAILURE")?;
 let mut state=replay(&bytes)?;
 if state.head!=expected_head{return Err("STALE_HEAD")}
 let wire=Wire::from(entry);state.apply(&wire)?;
 let mut line=serde_json::to_vec(&wire).map_err(|_|"WIRE_INVALID")?;line.push(10);
 if line.len()>LIMIT-bytes.len(){return Err("JOURNAL_LIMIT")}
 let mut f=OpenOptions::new().append(true).open(path).map_err(|_|"OPEN_FAILURE")?;
 f.write_all(&line).map_err(|_|"WRITE_UNCERTAIN_HOLD")?;
 f.sync_all().map_err(|_|"SYNC_UNCERTAIN_HOLD")?;
 Ok(state)
 })();
 drop(guard);
 if matches!(result,Err("WRITE_UNCERTAIN_HOLD"|"SYNC_UNCERTAIN_HOLD"|"TORN_TAIL_HOLD")){return result}
 std::fs::remove_file(lock).map_err(|_|"UNLOCK_UNCERTAIN_HOLD")?;
 result
}
