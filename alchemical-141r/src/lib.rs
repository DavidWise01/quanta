// ALCHEMICAL-141R — authenticated durable transaction boundary. .dlw
use alchemical_140r::{Envelope,Policy,Highwater,State,replay,prepare_append,LIMIT};
use std::{fs::{File,OpenOptions},io::{Read,Write,Seek,SeekFrom},path::Path};
pub const AUTHORITY:&str="HOLD";
#[derive(Debug,PartialEq,Eq)]
pub struct Receipt{pub state:State,pub appended_bytes:usize,pub authority:&'static str}
fn snapshot(f:&mut File)->Result<Vec<u8>,&'static str>{
 f.seek(SeekFrom::Start(0)).map_err(|_|"READ_FAILURE")?;
 let mut b=Vec::new();
 f.take((LIMIT+1) as u64).read_to_end(&mut b).map_err(|_|"READ_FAILURE")?;
 if b.len()>LIMIT{return Err("JOURNAL_LIMIT")}
 Ok(b)
}
// Existing regular journal; cooperating writers share a single trusted lock path.
// No automatic lock reclamation, truncation or recovery writes.
pub fn append(path:&Path,lock:&Path,p:&Policy,pin:&Highwater,expected_head:&str,e:&Envelope)->Result<Receipt,&'static str>{
 if path==lock{return Err("LOCK_PATH_INVALID")}
 let guard=OpenOptions::new().write(true).create_new(true).open(lock).map_err(|_|"LOCK_HOLD")?;
 let mut quarantine=false;
 let result=(||{
 let mut f=OpenOptions::new().read(true).append(true).open(path).map_err(|_|"OPEN_FAILURE")?;
 if !f.metadata().map_err(|_|"READ_FAILURE")?.is_file(){return Err("JOURNAL_TYPE_INVALID")}
 let before=snapshot(&mut f)?;
 let row=match prepare_append(&before,p,pin,expected_head,e){
 Ok(r)=>r,
 Err(err)=>{if replay(&before,p,pin).is_err(){quarantine=true;}return Err(err)}
 };
 let mut expected=before.clone();expected.extend_from_slice(&row);
 // From the first attempted write, every failure is uncertain.
 quarantine=true;
 f.write_all(&row).map_err(|_|"WRITE_UNCERTAIN_HOLD")?;
 f.sync_all().map_err(|_|"SYNC_UNCERTAIN_HOLD")?;
 let after=snapshot(&mut f).map_err(|_|"POSTWRITE_READ_HOLD")?;
 if after!=expected{return Err("POSTWRITE_BYTES_HOLD")}
 let state=replay(&after,p,pin).map_err(|_|"POSTWRITE_AUTH_HOLD")?;
 if state.head!=e.digest||state.records!=e.sequence{return Err("POSTWRITE_HEAD_HOLD")}
 // Reopen the named path to detect ordinary replacement during the transaction.
 let mut named=File::open(path).map_err(|_|"POSTWRITE_PATH_HOLD")?;
 if snapshot(&mut named).map_err(|_|"POSTWRITE_PATH_HOLD")?!=after{return Err("POSTWRITE_PATH_HOLD")}
 quarantine=false;
 Ok(Receipt{state,appended_bytes:row.len(),authority:AUTHORITY})
 })();
 drop(guard);
 if quarantine{return result}
 std::fs::remove_file(lock).map_err(|_|"UNLOCK_UNCERTAIN_HOLD")?;
 result
}
