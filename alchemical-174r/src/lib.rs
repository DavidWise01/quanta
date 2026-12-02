// ALCHEMICAL-174R — guarded fixture persistence, never grants operational authority. .dlw
#![cfg(unix)]
use alchemical_169r::{Policy,Anchor,Entry,LIMIT};
use alchemical_171r::{plan,commitment,observe,Class};
use std::{fs::{self,File},io::Read,path::Path,os::unix::fs::MetadataExt};
fn same(a:&fs::Metadata,b:&fs::Metadata)->bool{a.is_file()&&b.is_file()&&a.nlink()==1&&b.nlink()==1&&a.dev()==b.dev()&&a.ino()==b.ino()}
fn read(f:&File)->Result<Vec<u8>,&'static str>{
 let mut b=Vec::new();f.take((LIMIT+1) as u64).read_to_end(&mut b).map_err(|_|"READ_HOLD")?;
 if b.len()>LIMIT{return Err("JOURNAL_LIMIT")}Ok(b)
}
fn matches(path:&Path,f:&File)->Result<(),&'static str>{
 if !same(&fs::symlink_metadata(path).map_err(|_|"IDENTITY_HOLD")?,&f.metadata().map_err(|_|"IDENTITY_HOLD")?){return Err("IDENTITY_HOLD")}Ok(())
}
fn read_sidecar(path:&Path,limit:usize)->Result<Vec<u8>,&'static str>{
 let m=fs::symlink_metadata(path).map_err(|_|"SIDECAR_READ_HOLD")?;
 if !m.is_file()||m.nlink()!=1{return Err("SIDECAR_IDENTITY_HOLD")}
 let f=File::open(path).map_err(|_|"SIDECAR_READ_HOLD")?;
 if !same(&m,&f.metadata().map_err(|_|"SIDECAR_IDENTITY_HOLD")?){return Err("SIDECAR_IDENTITY_HOLD")}
 let mut b=Vec::new();(&f).take((limit+1) as u64).read_to_end(&mut b).map_err(|_|"SIDECAR_READ_HOLD")?;
 if b.len()>limit{return Err("SIDECAR_LIMIT")}matches(path,&f)?;Ok(b)
}

// ALCHEMICAL-174R: read-only, bounded evidence snapshots. .dlw
use serde::{Serialize,Deserialize};
use sha2::{Sha256,Digest};
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Evidence{pub status:String,pub bytes:Option<usize>,pub sha256:Option<String>}
fn evidence(path:&Path,expected:&[u8])->Evidence{
 match fs::symlink_metadata(path){
 Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Evidence{status:"MISSING".into(),bytes:None,sha256:None},
 _=>match read_sidecar(path,8192){
 Ok(b)=>Evidence{status:if b==expected{"EXACT"}else{"UNEXPECTED"}.into(),bytes:Some(b.len()),sha256:Some(hash(&b))},
 Err(_)=>Evidence{status:"UNREADABLE".into(),bytes:None,sha256:None}
 }}
}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Receipt{pub schema:String,pub registry:String,pub intent_pin:String,pub journal_sha256:String,pub journal_bytes:usize,pub classification:String,pub matching_prefix_bytes:Option<usize>,pub intent:Evidence,pub append:Evidence,pub lock:Evidence,pub authority:String,pub mutation_authorized:bool}
pub fn seal(r:&Receipt)->String{hash(serde_json::json!(["ALCHEMICAL-174R:receipt:v1",r]).to_string().as_bytes())}
pub fn issue(root:&Path,before:&[u8],p:&Policy,a:&Anchor,expected:&str,e:&Entry,pin:&str)->Result<Receipt,&'static str>{
 let (i,row)=plan(before,p,a,expected,e)?;
 if commitment(&i)!=pin{return Err("INTENT_PIN_MISMATCH")}
 let mut wire=serde_json::to_vec(&i).map_err(|_|"INTENT_WIRE")?;wire.push(10);
 let jp=root.join("qualification.jsonl");
 let m=fs::symlink_metadata(&jp).map_err(|_|"IDENTITY_HOLD")?;
 let f=File::open(&jp).map_err(|_|"READ_HOLD")?;
 if !same(&m,&f.metadata().map_err(|_|"IDENTITY_HOLD")?){return Err("IDENTITY_HOLD")}
 let observed=read(&f)?;matches(&jp,&f)?;
 let o=observe(&i,pin,before,&row,&observed,p,a)?;
 let (class,matching)=match o.class{Class::Original=>("ORIGINAL",Some(0)),Class::Incomplete{matching_bytes}=>("INCOMPLETE",Some(matching_bytes)),Class::Complete=>("COMPLETE",Some(row.len())),Class::Divergent=>("DIVERGENT",None)};
 Ok(Receipt{schema:"ALCHEMICAL-174R:v1".into(),registry:p.registry.into(),intent_pin:pin.into(),journal_sha256:hash(&observed),journal_bytes:observed.len(),classification:class.into(),matching_prefix_bytes:matching,intent:evidence(&root.join(format!("{pin}.intent.json")),&wire),append:evidence(&root.join(format!("{pin}.append.bin")),&row),lock:evidence(&root.join("qualification.lock"),expected.as_bytes()),authority:"HOLD".into(),mutation_authorized:false})
}
pub fn verify(r:&Receipt,external_seal:&str,root:&Path,before:&[u8],p:&Policy,a:&Anchor,expected:&str,e:&Entry,pin:&str)->Result<(),&'static str>{
 if seal(r)!=external_seal{return Err("RECEIPT_PIN_MISMATCH")}
 if &issue(root,before,p,a,expected,e,pin)?!=r{return Err("OBSERVATION_MISMATCH")}Ok(())
}
