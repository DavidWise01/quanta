// ALCHEMICAL-142R — injectable authenticated transaction boundary. .dlw
use alchemical_140r::{Envelope,Policy,Highwater,State,replay,prepare_append,LIMIT};
pub const AUTHORITY:&str="HOLD";
pub trait Storage {
 fn acquire(&mut self)->Result<(),()>;
 fn snapshot(&mut self)->Result<Vec<u8>,()>;
 fn append(&mut self,bytes:&[u8])->Result<(),()>;
 fn sync(&mut self)->Result<(),()>;
 fn named_snapshot(&mut self)->Result<Vec<u8>,()>;
 fn release(&mut self)->Result<(),()>;
}
#[derive(Debug,PartialEq,Eq)]
pub struct Failure{pub classification:&'static str,pub lock:&'static str,pub authority:&'static str}
#[derive(Debug,PartialEq,Eq)]
pub struct Receipt{pub state:State,pub appended_bytes:usize,pub authority:&'static str}
fn fault(classification:&'static str,lock:&'static str)->Failure{Failure{classification,lock,authority:AUTHORITY}}
pub fn transact(s:&mut impl Storage,p:&Policy,pin:&Highwater,expected_head:&str,e:&Envelope)->Result<Receipt,Failure>{
 s.acquire().map_err(|_|fault("LOCK_HOLD","NOT_ACQUIRED"))?;
 // Fail closed unless the original history has been authenticated.
 let before=s.snapshot().map_err(|_|fault("PREWRITE_READ_HOLD","RETAIN_REQUIRED"))?;
 if before.len()>LIMIT{return Err(fault("JOURNAL_LIMIT","RETAIN_REQUIRED"))}
 replay(&before,p,pin).map_err(|c|fault(c,"RETAIN_REQUIRED"))?;
 let row=match prepare_append(&before,p,pin,expected_head,e){
 Ok(r)=>r,
 Err(c)=>{s.release().map_err(|_|fault("UNLOCK_UNCERTAIN_HOLD","UNKNOWN"))?;return Err(fault(c,"RELEASED"))}
 };
 let mut expected=before;expected.extend_from_slice(&row);
 // No release call on any failure after the first attempted append.
 s.append(&row).map_err(|_|fault("WRITE_UNCERTAIN_HOLD","RETAIN_REQUIRED"))?;
 s.sync().map_err(|_|fault("SYNC_UNCERTAIN_HOLD","RETAIN_REQUIRED"))?;
 let after=s.snapshot().map_err(|_|fault("POSTWRITE_READ_HOLD","RETAIN_REQUIRED"))?;
 if after!=expected{return Err(fault("POSTWRITE_BYTES_HOLD","RETAIN_REQUIRED"))}
 let state=replay(&after,p,pin).map_err(|_|fault("POSTWRITE_AUTH_HOLD","RETAIN_REQUIRED"))?;
 if state.head!=e.digest||state.records!=e.sequence{return Err(fault("POSTWRITE_HEAD_HOLD","RETAIN_REQUIRED"))}
 if s.named_snapshot().map_err(|_|fault("POSTWRITE_PATH_HOLD","RETAIN_REQUIRED"))?!=after{return Err(fault("POSTWRITE_PATH_HOLD","RETAIN_REQUIRED"))}
 s.release().map_err(|_|fault("UNLOCK_UNCERTAIN_HOLD","UNKNOWN"))?;
 Ok(Receipt{state,appended_bytes:row.len(),authority:AUTHORITY})
}
