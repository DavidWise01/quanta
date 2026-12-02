// ALCHEMICAL-175R: bounded repeatability, not atomic acquisition. .dlw
#![cfg(unix)]
use alchemical_169r::{Policy,Anchor,Entry,LIMIT};
use alchemical_171r::{plan,commitment,observe,Class};
use alchemical_174r::{Receipt,Evidence};
use serde::{Serialize,Deserialize};
use sha2::{Digest,Sha256};
use std::{fs::{self,OpenOptions},io::Read,path::Path,os::unix::fs::{MetadataExt,OpenOptionsExt}};
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Identity{pub device:u64,pub inode:u64,pub length:u64,pub links:u64,pub mode:u32,pub mtime:i64,pub mtime_ns:i64,pub ctime:i64,pub ctime_ns:i64}
fn id(m:&fs::Metadata)->Identity{Identity{device:m.dev(),inode:m.ino(),length:m.len(),links:m.nlink(),mode:m.mode(),mtime:m.mtime(),mtime_ns:m.mtime_nsec(),ctime:m.ctime(),ctime_ns:m.ctime_nsec()}}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stamp{pub identity:Option<Identity>,pub sha256:Option<String>}
fn capture(path:&Path,limit:usize,required:bool)->Result<(Stamp,Option<Vec<u8>>),&'static str>{
 let m=match fs::symlink_metadata(path){Ok(m)=>m,Err(e) if !required&&e.kind()==std::io::ErrorKind::NotFound=>return Ok((Stamp{identity:None,sha256:None},None)),Err(_)=>return Err("ACQUISITION_HOLD")};
 if !m.is_file()||m.nlink()!=1||m.len()>limit as u64{return Err("IDENTITY_HOLD")}
 let initial=id(&m);
 let f=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(path).map_err(|_|"OPEN_HOLD")?;
 if id(&f.metadata().map_err(|_|"IDENTITY_HOLD")?)!=initial{return Err("UNSTABLE_EVIDENCE")}
 let mut b=Vec::new();(&f).take((limit+1) as u64).read_to_end(&mut b).map_err(|_|"READ_HOLD")?;
 if b.len()>limit||b.len() as u64!=initial.length{return Err("UNSTABLE_EVIDENCE")}
 if id(&f.metadata().map_err(|_|"IDENTITY_HOLD")?)!=initial||id(&fs::symlink_metadata(path).map_err(|_|"IDENTITY_HOLD")?)!=initial{return Err("UNSTABLE_EVIDENCE")}
 Ok((Stamp{identity:Some(initial),sha256:Some(hash(&b))},Some(b)))
}
struct Pass{root:Identity,stamps:Vec<Stamp>,bytes:Vec<Option<Vec<u8>>>}
fn pass(root:&Path,pin:&str)->Result<Pass,&'static str>{
 let m=fs::symlink_metadata(root).map_err(|_|"ROOT_HOLD")?;
 if !m.is_dir(){return Err("ROOT_HOLD")}let initial=id(&m);
 let names=["qualification.jsonl".into(),format!("{pin}.intent.json"),format!("{pin}.append.bin"),"qualification.lock".into()];
 let mut stamps=Vec::new();let mut bytes=Vec::new();
 for (j,n) in names.iter().enumerate(){let (s,b)=capture(&root.join(n),if j==0{LIMIT}else{8192},j==0)?;stamps.push(s);bytes.push(b);}
 if id(&fs::symlink_metadata(root).map_err(|_|"ROOT_HOLD")?)!=initial{return Err("UNSTABLE_ROOT")}
 Ok(Pass{root:initial,stamps,bytes})
}
fn evidence(b:&Option<Vec<u8>>,expected:&[u8])->Evidence{match b{None=>Evidence{status:"MISSING".into(),bytes:None,sha256:None},Some(b)=>Evidence{status:if b==expected{"EXACT"}else{"UNEXPECTED"}.into(),bytes:Some(b.len()),sha256:Some(hash(b))}}}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stable{pub schema:String,pub root:Identity,pub inventory:Vec<Stamp>,pub observation:Receipt,pub passes:u8,pub atomic:bool,pub authority:String}
pub fn seal(r:&Stable)->String{hash(serde_json::json!(["ALCHEMICAL-175R:stable:v1",r]).to_string().as_bytes())}
pub fn issue(root:&Path,before:&[u8],p:&Policy,a:&Anchor,expected:&str,e:&Entry,pin:&str,checkpoint:&mut dyn FnMut(u8))->Result<Stable,&'static str>{
 let (i,row)=plan(before,p,a,expected,e)?;if commitment(&i)!=pin{return Err("INTENT_PIN_MISMATCH")}
 let mut wire=serde_json::to_vec(&i).map_err(|_|"INTENT_WIRE")?;wire.push(10);
 let first=pass(root,pin)?;checkpoint(1);
 let middle=pass(root,pin)?;
 if first.root!=middle.root||first.stamps!=middle.stamps||first.bytes!=middle.bytes{return Err("UNSTABLE_EVIDENCE")}
 drop(first);
 let journal=middle.bytes[0].as_ref().ok_or("JOURNAL_MISSING")?;
 let o=observe(&i,pin,before,&row,journal,p,a)?;
 let (class,matching)=match o.class{Class::Original=>("ORIGINAL",Some(0)),Class::Incomplete{matching_bytes}=>("INCOMPLETE",Some(matching_bytes)),Class::Complete=>("COMPLETE",Some(row.len())),Class::Divergent=>("DIVERGENT",None)};
 let observation=Receipt{schema:"ALCHEMICAL-174R:v1".into(),registry:p.registry.into(),intent_pin:pin.into(),journal_sha256:hash(journal),journal_bytes:journal.len(),classification:class.into(),matching_prefix_bytes:matching,intent:evidence(&middle.bytes[1],&wire),append:evidence(&middle.bytes[2],&row),lock:evidence(&middle.bytes[3],expected.as_bytes()),authority:"HOLD".into(),mutation_authorized:false};
 checkpoint(2);let last=pass(root,pin)?;
 if middle.root!=last.root||middle.stamps!=last.stamps||middle.bytes!=last.bytes{return Err("UNSTABLE_EVIDENCE")}
 Ok(Stable{schema:"ALCHEMICAL-175R:v1".into(),root:middle.root,inventory:middle.stamps,observation,passes:3,atomic:false,authority:"HOLD".into()})
}
pub fn verify(r:&Stable,external:&str,root:&Path,before:&[u8],p:&Policy,a:&Anchor,expected:&str,e:&Entry,pin:&str)->Result<(),&'static str>{
 if seal(r)!=external{return Err("RECEIPT_PIN_MISMATCH")}
 if &issue(root,before,p,a,expected,e,pin,&mut |_|{})?!=r{return Err("OBSERVATION_MISMATCH")}Ok(())
}
