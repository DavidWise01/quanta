// ALCHEMICAL-145R — signed intent before mutation. .dlw
use alchemical_140r::{Envelope,Policy,Highwater,State,replay,prepare_append,LIMIT};
use alchemical_144r::{Intent,verify};
pub const AUTHORITY:&str="HOLD";
pub const INTENT_LIMIT:usize=4096;
// Adapter contract: acquire is exclusive; create_intent is create-only;
// sync_intent includes durable directory entry; no method implicitly unlocks.
pub trait Storage {
 fn acquire(&mut self)->Result<(),()>;
 fn journal(&mut self)->Result<Vec<u8>,()>;
 fn create_intent(&mut self,bytes:&[u8])->Result<(),()>;
 fn sync_intent(&mut self)->Result<(),()>;
 fn read_intent(&mut self)->Result<Vec<u8>,()>;
 fn append(&mut self,bytes:&[u8])->Result<(),()>;
 fn sync_journal(&mut self)->Result<(),()>;
 fn release(&mut self)->Result<(),()>;
}
pub struct Authorization<'a>{pub intent:&'a Intent,pub signature:&'a [u8],pub signer:&'a [u8],pub pin:&'a str}
#[derive(Debug,PartialEq,Eq)]
pub struct Failure{pub classification:&'static str,pub lock:&'static str,pub journal_attempted:bool,pub authority:&'static str}
#[derive(Debug,PartialEq,Eq)]
pub struct Receipt{pub state:State,pub intent_bytes:usize,pub appended_bytes:usize,pub authority:&'static str}
fn fail(c:&'static str,l:&'static str,j:bool)->Failure{Failure{classification:c,lock:l,journal_attempted:j,authority:AUTHORITY}}
fn hold(c:&'static str,j:bool)->Failure{fail(c,"RETAIN_REQUIRED",j)}
pub fn transact(s:&mut impl Storage,p:&Policy,pin:&Highwater,head:&str,e:&Envelope,a:&Authorization)->Result<Receipt,Failure>{
 s.acquire().map_err(|_|fail("LOCK_HOLD","NOT_ACQUIRED",false))?;
 let before=s.journal().map_err(|_|hold("PREWRITE_READ_HOLD",false))?;
 if before.len()>LIMIT{return Err(hold("JOURNAL_LIMIT",false))}
 replay(&before,p,pin).map_err(|c|hold(c,false))?;
 verify(a.intent,a.signature,a.signer,a.pin,&before,p,pin,head,e).map_err(|c|hold(c,false))?;
 let row=prepare_append(&before,p,pin,head,e).map_err(|c|hold(c,false))?;
 let mut record=serde_json::to_vec(&serde_json::json!(["ALCHEMICAL-145R:retained:v1",a.intent,hex::encode(a.signature),hex::encode(a.signer),a.pin])).map_err(|_|hold("INTENT_ENCODING_HOLD",false))?;
 record.push(10);
 if record.len()>INTENT_LIMIT{return Err(hold("INTENT_LIMIT",false))}
 s.create_intent(&record).map_err(|_|hold("INTENT_CREATE_UNCERTAIN_HOLD",false))?;
 s.sync_intent().map_err(|_|hold("INTENT_SYNC_UNCERTAIN_HOLD",false))?;
 let retained=s.read_intent().map_err(|_|hold("INTENT_READ_HOLD",false))?;
 if retained!=record{return Err(hold("INTENT_BYTES_HOLD",false))}
 // Recheck the starting journal after intent retention and before mutation.
 if s.journal().map_err(|_|hold("PREAPPEND_READ_HOLD",false))?!=before{return Err(hold("PREAPPEND_DIVERGENCE_HOLD",false))}
 let mut expected=before;expected.extend_from_slice(&row);
 s.append(&row).map_err(|_|hold("WRITE_UNCERTAIN_HOLD",true))?;
 s.sync_journal().map_err(|_|hold("SYNC_UNCERTAIN_HOLD",true))?;
 let after=s.journal().map_err(|_|hold("POSTWRITE_READ_HOLD",true))?;
 if after!=expected{return Err(hold("POSTWRITE_BYTES_HOLD",true))}
 let state=replay(&after,p,pin).map_err(|_|hold("POSTWRITE_AUTH_HOLD",true))?;
 if state.head!=e.digest||state.records!=e.sequence{return Err(hold("POSTWRITE_HEAD_HOLD",true))}
 if s.read_intent().map_err(|_|hold("POSTWRITE_INTENT_READ_HOLD",true))?!=record{return Err(hold("POSTWRITE_INTENT_BYTES_HOLD",true))}
 s.release().map_err(|_|fail("UNLOCK_UNCERTAIN_HOLD","UNKNOWN",true))?;
 Ok(Receipt{state,intent_bytes:record.len(),appended_bytes:row.len(),authority:AUTHORITY})
}
