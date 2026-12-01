// ALCHEMICAL-151R — dual evidence native admission. .dlw
#![cfg(unix)]
use alchemical_140r::{Envelope,Policy,Highwater,prepare_append};
use alchemical_145r::{Storage,Authorization,Receipt,Failure};
use alchemical_146r::Native;
use alchemical_149r::{APPEND_LIMIT,observe_prefix};
use std::{fs::{self,File,OpenOptions},io::{Read,Write,Seek,SeekFrom},path::{Path,PathBuf},os::unix::fs::{MetadataExt,OpenOptionsExt}};
pub const AUTHORITY:&str="HOLD";
fn identity(f:&File,p:&Path)->Result<(),()>{
 let a=f.metadata().map_err(|_|())?;let b=fs::symlink_metadata(p).map_err(|_|())?;
 if !a.is_file()||!b.is_file()||a.dev()!=b.dev()||a.ino()!=b.ino()||a.nlink()!=1||b.nlink()!=1{return Err(())}Ok(())
}
struct Dual{
 native:Native,root:PathBuf,path:PathBuf,expected:Vec<u8>,side:Option<File>,verified:bool, cut: Option<fn(&'static str)>
}
impl Dual{
 fn checkpoint(&self,name:&'static str){if let Some(c)=self.cut{c(name)}}
 fn check_side(&mut self)->Result<(),()>{
 let f=self.side.as_mut().ok_or(())?;
 identity(f,&self.path)?;
 f.seek(SeekFrom::Start(0)).map_err(|_|())?;
 let mut b=Vec::new();f.take((APPEND_LIMIT+1) as u64).read_to_end(&mut b).map_err(|_|())?;
 identity(f,&self.path)?;
 if b!=self.expected{return Err(())}Ok(())
 }
}
impl Storage for Dual{
 fn acquire(&mut self)->Result<(),()>{self.native.acquire()?;self.checkpoint("lock");Ok(())}
 fn journal(&mut self)->Result<Vec<u8>,()>{self.native.journal()}
 fn create_intent(&mut self,b:&[u8])->Result<(),()>{
 self.native.create_intent(b)?;self.checkpoint("intent");
 let f=OpenOptions::new().read(true).write(true).create_new(true).mode(0o600).open(&self.path).map_err(|_|())?;
 self.side=Some(f);self.side.as_mut().ok_or(())?.write_all(&self.expected).map_err(|_|())?;self.checkpoint("sidecar");Ok(())
 }
 fn sync_intent(&mut self)->Result<(),()>{
 self.native.sync_intent()?;self.checkpoint("intent_sync");
 let f=self.side.as_ref().ok_or(())?;identity(f,&self.path)?;
 f.sync_all().map_err(|_|())?;
 File::open(&self.root).and_then(|d|d.sync_all()).map_err(|_|())?;self.checkpoint("sidecar_sync");Ok(())
 }
 fn read_intent(&mut self)->Result<Vec<u8>,()>{
 let b=self.native.read_intent()?;self.check_side()?;if !self.verified{self.checkpoint("evidence_read");}self.verified=true;Ok(b)
 }
 fn append(&mut self,b:&[u8])->Result<(),()>{
 if !self.verified||b!=self.expected{return Err(())}
 self.check_side()?;self.native.append(b)?;self.checkpoint("append");Ok(())
 }
 fn sync_journal(&mut self)->Result<(),()>{self.native.sync_journal()?;self.checkpoint("journal_sync");Ok(())}
 fn release(&mut self)->Result<(),()>{self.check_side()?;self.native.release()}
}
fn failure(c:&'static str)->Failure{Failure{classification:c,lock:"NOT_ACQUIRED",journal_attempted:false,authority:AUTHORITY}}
// A read-only preflight derives the row. The inherited transaction rechecks
// the signed intent and exact journal state under its exclusive lock.
pub fn transact_with_checkpoint(root:&Path,before:&[u8],p:&Policy,pin:&Highwater,head:&str,e:&Envelope,a:&Authorization,cut:Option<fn(&'static str)>)->Result<Receipt,Failure>{
 alchemical_144r::verify(a.intent,a.signature,a.signer,a.pin,before,p,pin,head,e).map_err(failure)?;
 let row=prepare_append(before,p,pin,head,e).map_err(failure)?;
 if row.len()>APPEND_LIMIT{return Err(failure("APPEND_EVIDENCE_LIMIT"))}
 let root=fs::canonicalize(root).map_err(|_|failure("ROOT_INVALID"))?;
 let native=Native::new(&root,a.pin).map_err(|_|failure("ROOT_INVALID"))?;
 let path=root.join(format!("append-{}.bin",a.pin));
 let mut s=Dual{native,root,path,expected:row,side:None,verified:false,cut};
 alchemical_145r::transact(&mut s,p,pin,head,e,a)
}
// Read-only recovery from supplied retained bytes. No lock reclamation.
pub use alchemical_149r::observe_disk;
pub fn classify(retained:&[u8],append:&[u8],journal:&[u8],signer:&[u8],commitment:&str,p:&Policy,pin:&Highwater)->Result<alchemical_149r::Receipt,&'static str>{
 observe_prefix(retained,append,journal,signer,commitment,p,pin)
}
