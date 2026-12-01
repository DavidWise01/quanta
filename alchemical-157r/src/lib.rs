// ALCHEMICAL-157R — create-only historical evidence repository. .dlw
#![cfg(unix)]
use alchemical_156r::{Historical,Trust,Anchor,evidence_id};
use alchemical_155r::{Evidence,Challenge,Proof};
use alchemical_140r::{Policy,Highwater,LIMIT};
use serde::{Serialize,Deserialize};
use sha2::{Digest,Sha256};
use std::{fs::{self,File,OpenOptions},io::{Read,Write},path::{Path,PathBuf},os::unix::fs::{MetadataExt,OpenOptionsExt}};
pub const AUTHORITY:&str="HOLD";
pub const OBJECT_LIMIT:usize=34*1024*1024;
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
fn hex64(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bundle{
 pub receipt:String,pub receipt_pin:String,pub retained:String,pub append:String,pub journal:String,pub lock:Option<String>,
 pub intent_signer:String,pub intent_pin:String,
 pub journal_id:String,pub issuer:String,pub witnesses:[String;3],pub highwater_records:u64,pub highwater_head:String
}
pub struct Owned{
 receipt:Vec<u8>,receipt_pin:String,retained:Vec<u8>,append:Vec<u8>,journal:Vec<u8>,lock:Option<Vec<u8>>,intent_signer:Vec<u8>,intent_pin:String,
 journal_id:String,issuer:Vec<u8>,witnesses:[Vec<u8>;3],highwater_records:u64,highwater_head:String
}
impl Owned{
 pub fn historical(&self)->Historical<'_>{
 Historical{evidence:Evidence{wire:&self.receipt,receipt_pin:&self.receipt_pin,retained:&self.retained,append:&self.append,journal:&self.journal,lock:self.lock.as_deref(),intent_signer:&self.intent_signer,intent_pin:&self.intent_pin},policy:Policy{journal:&self.journal_id,issuer:&self.issuer,witnesses:[&self.witnesses[0],&self.witnesses[1],&self.witnesses[2]]},highwater:Highwater{records:self.highwater_records,head:&self.highwater_head}}
 }
}
fn unhex(s:&str,max:usize)->Result<Vec<u8>,&'static str>{
 if s.len()>max*2{return Err("FIELD_LIMIT")}
 let b=hex::decode(s).map_err(|_|"WIRE_INVALID")?;
 if hex::encode(&b)!=s{return Err("WIRE_INVALID")}Ok(b)
}
impl Bundle{
 pub fn from_history(h:&Historical)->Self{
 let e=&h.evidence;let p=&h.policy;
 Self{receipt:hex::encode(e.wire),receipt_pin:e.receipt_pin.into(),retained:hex::encode(e.retained),append:hex::encode(e.append),journal:hex::encode(e.journal),lock:e.lock.map(hex::encode),intent_signer:hex::encode(e.intent_signer),intent_pin:e.intent_pin.into(),journal_id:p.journal.into(),issuer:hex::encode(p.issuer),witnesses:p.witnesses.map(hex::encode),highwater_records:h.highwater.records,highwater_head:h.highwater.head.into()}
 }
 pub fn decode(&self)->Result<Owned,&'static str>{
 if ![&self.receipt_pin,&self.intent_pin,&self.journal_id,&self.highwater_head].iter().all(|s|hex64(s)){return Err("CONTEXT_INVALID")}
 Ok(Owned{receipt:unhex(&self.receipt,4096)?,receipt_pin:self.receipt_pin.clone(),retained:unhex(&self.retained,4096)?,append:unhex(&self.append,4096)?,journal:unhex(&self.journal,LIMIT)?,lock:self.lock.as_ref().map(|s|unhex(s,4096)).transpose()?,intent_signer:unhex(&self.intent_signer,1024)?,intent_pin:self.intent_pin.clone(),journal_id:self.journal_id.clone(),issuer:unhex(&self.issuer,1024)?,witnesses:[unhex(&self.witnesses[0],1024)?,unhex(&self.witnesses[1],1024)?,unhex(&self.witnesses[2],1024)?],highwater_records:self.highwater_records,highwater_head:self.highwater_head.clone()})
 }
}
fn wire(b:&Bundle)->Result<Vec<u8>,&'static str>{
 let mut v=serde_json::to_vec(b).map_err(|_|"WIRE_INVALID")?;v.push(10);
 if v.len()>OBJECT_LIMIT{return Err("OBJECT_LIMIT")}Ok(v)
}
fn read(path:&Path)->Result<Vec<u8>,&'static str>{
 let m=fs::symlink_metadata(path).map_err(|_|"READ_FAILURE")?;
 if !m.is_file()||m.nlink()!=1{return Err("IDENTITY_INVALID")}
 let f=File::open(path).map_err(|_|"READ_FAILURE")?;
 let a=f.metadata().map_err(|_|"READ_FAILURE")?;
 if a.dev()!=m.dev()||a.ino()!=m.ino()||a.nlink()!=1{return Err("IDENTITY_INVALID")}
 let mut b=Vec::new();f.take((OBJECT_LIMIT+1) as u64).read_to_end(&mut b).map_err(|_|"READ_FAILURE")?;
 if b.len()>OBJECT_LIMIT{return Err("OBJECT_LIMIT")}
 let z=fs::symlink_metadata(path).map_err(|_|"READ_FAILURE")?;
 if z.dev()!=a.dev()||z.ino()!=a.ino()||z.nlink()!=1{return Err("IDENTITY_INVALID")}Ok(b)
}
pub struct Repository{root:PathBuf}
impl Repository{
 pub fn open(root:&Path)->Result<Self,&'static str>{
 let root=fs::canonicalize(root).map_err(|_|"ROOT_INVALID")?;
 if !root.is_dir(){return Err("ROOT_INVALID")}Ok(Self{root})
 }
 fn path(&self,id:&str)->Result<PathBuf,&'static str>{if !hex64(id){return Err("ID_INVALID")}Ok(self.root.join(format!("{id}.json")))}
 // Existing objects are never overwritten, even if incomplete.
 pub fn retain(&self,b:&Bundle)->Result<String,&'static str>{
 let owned=b.decode()?;let id=evidence_id(&owned.historical().evidence);
 let bytes=wire(b)?;let path=self.path(&id)?;
 match OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path){
 Ok(mut f)=>{f.write_all(&bytes).map_err(|_|"WRITE_HOLD")?;f.sync_all().map_err(|_|"SYNC_HOLD")?;}
 Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>{},
 Err(_)=>return Err("CREATE_HOLD")
 }
 if read(&path)?!=bytes{return Err("OBJECT_CONFLICT")}
 File::open(&path).and_then(|f|f.sync_all()).map_err(|_|"SYNC_HOLD")?;
 File::open(&self.root).and_then(|f|f.sync_all()).map_err(|_|"DIRECTORY_SYNC_HOLD")?;
 if read(&path)?!=bytes{return Err("OBJECT_CONFLICT")}Ok(id)
 }
 pub fn load(&self,id:&str,expected_object_hash:&str)->Result<Owned,&'static str>{
 let bytes=read(&self.path(id)?)?;
 if hash(&bytes)!=expected_object_hash{return Err("OBJECT_PIN_MISMATCH")}
 let b:Bundle=serde_json::from_slice(&bytes).map_err(|_|"WIRE_INVALID")?;
 if wire(&b)?!=bytes{return Err("WIRE_NONCANONICAL")}
 let o=b.decode()?;
 if evidence_id(&o.historical().evidence)!=id{return Err("EVIDENCE_ID_MISMATCH")}Ok(o)
 }
}
// Full bundle hash includes policy and highwater, which are not directly
// included in the older evidence_id. External custody must pin both.
pub fn object_hash(b:&Bundle)->Result<String,&'static str>{Ok(hash(&wire(b)?))}
pub fn retain_and_prepare<'a>(repo:&Repository,bytes:&[u8],t:&Trust,anchor:&Anchor,head:&str,resolve:impl FnMut(&str)->Option<Historical<'a>>,c:&Challenge,b:&Bundle,expected_object_hash:&str,proof:&Proof)->Result<(String,Vec<u8>),&'static str>{
 if object_hash(b)?!=expected_object_hash{return Err("OBJECT_PIN_MISMATCH")}
 let o=b.decode()?;let h=o.historical();
 let row=alchemical_156r::prepare(bytes,t,anchor,head,resolve,c,&h,proof)?;
 let id=repo.retain(b)?;
 repo.load(&id,expected_object_hash)?;
 Ok((id,row))
}
