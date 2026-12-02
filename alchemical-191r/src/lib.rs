// ALCHEMICAL-191R: cooperative persistent consumption, no recovery authority. .dlw
#![cfg(target_os="linux")]
pub use alchemical_190r::*;
use alchemical_187r::{EpochAnchor,Transition};
use std::{fs::{self,File,OpenOptions},io::{Read,Write,Seek,SeekFrom},path::Path,os::unix::fs::{OpenOptionsExt,MetadataExt}};
use serde::{Serialize,Deserialize};
use sha2::{Sha256,Digest};
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
fn digest(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Marker{pub registry:String,pub nonce:String,pub challenge:String,pub before:Anchor,pub after:Anchor,pub row_sha256:String,pub authority:String}
fn same(path:&Path,f:&File)->Result<(),&'static str>{
 let a=fs::symlink_metadata(path).map_err(|_|"IDENTITY_HOLD")?;let b=f.metadata().map_err(|_|"IDENTITY_HOLD")?;
 if !a.is_file()||!b.is_file()||a.nlink()!=1||b.nlink()!=1||a.dev()!=b.dev()||a.ino()!=b.ino(){return Err("IDENTITY_HOLD")}Ok(())
}
fn read(f:&mut File)->Result<Vec<u8>,&'static str>{
 f.seek(SeekFrom::Start(0)).map_err(|_|"READ_HOLD")?;
 let mut b=Vec::new();f.take((LIMIT+1)as u64).read_to_end(&mut b).map_err(|_|"READ_HOLD")?;
 if b.len()>LIMIT{return Err("REGISTRY_LIMIT")}Ok(b)
}
fn exclusive(path:&Path,exists:&'static str)->Result<File,&'static str>{
 OpenOptions::new().write(true).create_new(true).mode(0o600).custom_flags(libc::O_NOFOLLOW|libc::O_CLOEXEC).open(path).map_err(|e|if e.kind()==std::io::ErrorKind::AlreadyExists{exists}else{"CREATE_HOLD"})
}
// Cooperating writers must use the same private, stable directory for this registry.
// Marker survives success and every later failure; no automatic repair or retry.
pub fn consume_persistent(p:&WitnessPolicy,starting:&Anchor,r:&Record,custody:&Path,root:&Path,identity:&str,keys:[[u8;32];3],trust:&str,before:&[u8],epoch_anchor:&EpochAnchor,t:&Transition,pin:&str)->Result<Anchor,&'static str>{
 consume_inner(p,starting,r,custody,root,identity,keys,trust,before,epoch_anchor,t,pin,&mut |_|{})
}
fn consume_inner(p:&WitnessPolicy,starting:&Anchor,r:&Record,custody:&Path,root:&Path,identity:&str,keys:[[u8;32];3],trust:&str,before:&[u8],epoch_anchor:&EpochAnchor,t:&Transition,pin:&str,checkpoint:&mut dyn FnMut(&str))->Result<Anchor,&'static str>{
 if !digest(&r.nonce)||!digest(&r.registry){return Err("NONCE_INVALID")}
 let dir=OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW|libc::O_CLOEXEC).open(custody).map_err(|_|"ROOT_HOLD")?;
 let jp=custody.join("registry.jsonl");let lp=custody.join("registry.lock");
 let mp=custody.join(format!("{}.consumed",r.nonce));
 match fs::symlink_metadata(&mp){Ok(_)=>return Err("PERSISTENT_REPLAY"),Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},Err(_)=>return Err("MARKER_HOLD")}
 let mut f=OpenOptions::new().read(true).append(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK|libc::O_CLOEXEC).open(&jp).map_err(|_|"REGISTRY_HOLD")?;
 same(&jp,&f)?;let original=read(&mut f)?;
 let (row,next)=authorize(p,&original,starting,r,root,identity,keys,trust,before,epoch_anchor,t,pin)?;
 let mut lock=exclusive(&lp,"LOCK_HOLD")?;lock.write_all(r.challenge.as_bytes()).map_err(|_|"LOCK_HOLD")?;lock.sync_all().map_err(|_|"SYNC_HOLD")?;dir.sync_all().map_err(|_|"SYNC_HOLD")?;
 same(&jp,&f)?;if read(&mut f)?!=original{return Err("STARTING_INVENTORY_CHANGED")}
 let mut marker=exclusive(&mp,"PERSISTENT_REPLAY")?;
 let m=Marker{registry:r.registry.clone(),nonce:r.nonce.clone(),challenge:r.challenge.clone(),before:starting.clone(),after:next.clone(),row_sha256:hash(&row),authority:"HOLD".into()};
 let mut wire=serde_json::to_vec(&m).map_err(|_|"MARKER_WIRE")?;wire.push(10);
 marker.write_all(&wire).map_err(|_|"MARKER_HOLD")?;marker.sync_all().map_err(|_|"SYNC_HOLD")?;dir.sync_all().map_err(|_|"SYNC_HOLD")?;
 checkpoint("RESERVED");
 same(&jp,&f)?;if read(&mut f)?!=original{return Err("STARTING_INVENTORY_CHANGED")}
 f.write_all(&row).map_err(|_|"APPEND_HOLD")?;f.sync_all().map_err(|_|"SYNC_HOLD")?;
 checkpoint("APPENDED");
 same(&jp,&f)?;let observed=read(&mut f)?;
 if observed.len()!=original.len()+row.len()||!observed.starts_with(&original)||observed[original.len()..]!=row{return Err("READBACK_MISMATCH")}
 replay(p,&observed,&next)?;same(&mp,&marker)?;same(&lp,&lock)?;
 fs::remove_file(&lp).map_err(|_|"RELEASE_HOLD")?;dir.sync_all().map_err(|_|"RELEASE_SYNC_UNCERTAIN")?;
 Ok(next)
}
