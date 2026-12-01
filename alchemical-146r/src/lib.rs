// ALCHEMICAL-146R — native Unix filesystem adapter. .dlw
// Scope: a provisioned private directory and cooperating writers.
// No automatic lock reclamation, truncation, or historical overwrite.
#![cfg(unix)]
use alchemical_145r::{Storage,INTENT_LIMIT};
use alchemical_140r::LIMIT;
use std::{fs::{self,File,OpenOptions},io::{Read,Write,Seek,SeekFrom},path::{Path,PathBuf},os::unix::fs::{MetadataExt,OpenOptionsExt}};
pub struct Native{
 root:PathBuf, journal:Option<File>, lock:Option<File>,
 intent:Option<File>, intent_path:PathBuf, ready:bool
}
fn identity(f:&File,path:&Path)->Result<(),()>{
 let a=f.metadata().map_err(|_|())?;
 let b=fs::symlink_metadata(path).map_err(|_|())?;
 if !a.is_file()||!b.is_file()||a.dev()!=b.dev()||a.ino()!=b.ino()||a.nlink()!=1||b.nlink()!=1{return Err(())}Ok(())
}
fn read_bounded(f:&mut File,limit:usize)->Result<Vec<u8>,()>{
 f.seek(SeekFrom::Start(0)).map_err(|_|())?;
 let mut b=Vec::new();f.take((limit+1) as u64).read_to_end(&mut b).map_err(|_|())?;
 if b.len()>limit{return Err(())}Ok(b)
}
fn sync_dir(p:&Path)->Result<(),()>{File::open(p).and_then(|f|f.sync_all()).map_err(|_|())}
impl Native{
 pub fn new(root:&Path,commitment:&str)->Result<Self,()>{
 if commitment.len()!=64||!commitment.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b)){return Err(())}
 let root=fs::canonicalize(root).map_err(|_|())?;
 if !root.is_dir(){return Err(())}
 let intent_path=root.join(format!("intent-{commitment}.json"));
 Ok(Self{root,journal:None,lock:None,intent:None,intent_path,ready:false})
 }
 fn owned(&self)->Result<(),()>{identity(self.lock.as_ref().ok_or(())?,&self.root.join("transaction.lock"))}
}
impl Storage for Native{
 fn acquire(&mut self)->Result<(),()>{
 if self.lock.is_some(){return Err(())}
 let lp=self.root.join("transaction.lock");
 let l=OpenOptions::new().write(true).create_new(true).mode(0o600).open(&lp).map_err(|_|())?;
 self.lock=Some(l);
 self.lock.as_mut().ok_or(())?.write_all(b"ALCHEMICAL-146R HOLD\n").map_err(|_|())?;
 self.lock.as_ref().ok_or(())?.sync_all().map_err(|_|())?;
 sync_dir(&self.root)?;
 let jp=self.root.join("journal.jsonl");
 if !fs::symlink_metadata(&jp).map_err(|_|())?.is_file(){return Err(())}
 let j=OpenOptions::new().read(true).append(true).open(&jp).map_err(|_|())?;
 identity(&j,&jp)?;self.journal=Some(j);Ok(())
 }
 fn journal(&mut self)->Result<Vec<u8>,()>{
 self.owned()?;let jp=self.root.join("journal.jsonl");
 let f=self.journal.as_mut().ok_or(())?;identity(f,&jp)?;
 let b=read_bounded(f,LIMIT)?;identity(f,&jp)?;Ok(b)
 }
 fn create_intent(&mut self,b:&[u8])->Result<(),()>{
 self.owned()?;if b.len()>INTENT_LIMIT||self.intent.is_some(){return Err(())}
 let f=OpenOptions::new().read(true).write(true).create_new(true).mode(0o600).open(&self.intent_path).map_err(|_|())?;
 self.intent=Some(f);self.intent.as_mut().ok_or(())?.write_all(b).map_err(|_|())
 }
 fn sync_intent(&mut self)->Result<(),()>{
 self.owned()?;let f=self.intent.as_ref().ok_or(())?;identity(f,&self.intent_path)?;
 f.sync_all().map_err(|_|())?;sync_dir(&self.root)
 }
 fn read_intent(&mut self)->Result<Vec<u8>,()>{
 self.owned()?;let f=self.intent.as_mut().ok_or(())?;identity(f,&self.intent_path)?;
 let b=read_bounded(f,INTENT_LIMIT)?;identity(f,&self.intent_path)?;Ok(b)
 }
 fn append(&mut self,b:&[u8])->Result<(),()>{
 self.owned()?;if self.intent.is_none(){return Err(())}
 let f=self.journal.as_mut().ok_or(())?;identity(f,&self.root.join("journal.jsonl"))?;
 let len=f.metadata().map_err(|_|())?.len();
 if len>LIMIT as u64||b.len() as u64>LIMIT as u64-len{return Err(())}
 f.write_all(b).map_err(|_|())?;self.ready=true;Ok(())
 }
 fn sync_journal(&mut self)->Result<(),()>{
 self.owned()?;if !self.ready{return Err(())}
 let f=self.journal.as_ref().ok_or(())?;identity(f,&self.root.join("journal.jsonl"))?;
 f.sync_all().map_err(|_|())
 }
 fn release(&mut self)->Result<(),()>{
 self.owned()?;if !self.ready{return Err(())}
 fs::remove_file(self.root.join("transaction.lock")).map_err(|_|())?;
 self.lock=None;sync_dir(&self.root)
 }
}
