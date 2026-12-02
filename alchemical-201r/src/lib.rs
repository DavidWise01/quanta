// ALCHEMICAL-201R — cooperative create-only receipt custody. .dlw
pub use alchemical_200r::*;
use std::{fs::{File,OpenOptions},io::{Read,Write},path::{Path,PathBuf},os::unix::fs::{OpenOptionsExt,MetadataExt}};
pub const RECEIPT_LIMIT:usize=8192;
fn path(root:&Path,pin:&str)->Result<PathBuf,&'static str>{
 if pin.len()!=64||!pin.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b)){return Err("SEAL_WIRE")}
 Ok(root.join(format!("{pin}.receipt.json")))
}
fn wire(r:&SealedCorrespondence)->Result<Vec<u8>,&'static str>{
 let mut b=serde_json::to_vec(r).map_err(|_|"RECEIPT_WIRE")?;b.push(10);if b.len()>RECEIPT_LIMIT{return Err("RECEIPT_LIMIT")}Ok(b)
}
fn same(p:&Path,f:&File)->Result<(),&'static str>{
 let a=std::fs::symlink_metadata(p).map_err(|_|"IDENTITY_HOLD")?;let b=f.metadata().map_err(|_|"IDENTITY_HOLD")?;
 if !a.is_file()||!b.is_file()||a.nlink()!=1||b.nlink()!=1||a.dev()!=b.dev()||a.ino()!=b.ino(){return Err("IDENTITY_HOLD")}Ok(())
}
pub fn reconstruct(root:&Path,pin:&str,p:&WitnessPolicy,terminal:&Anchor,custody:&Path,archive:&Path,c:&Custodian,m:&InventoryAnchor,a:&ArchiveAnchor)->Result<SealedCorrespondence,&'static str>{
 let location=path(root,pin)?;
 let f=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(&location).map_err(|_|"RECEIPT_READ_HOLD")?;
 same(&location,&f)?;let mut b=Vec::new();(&f).take((RECEIPT_LIMIT+1)as u64).read_to_end(&mut b).map_err(|_|"RECEIPT_READ_HOLD")?;
 if b.len()>RECEIPT_LIMIT{return Err("RECEIPT_LIMIT")}
 same(&location,&f)?;
 let r:SealedCorrespondence=serde_json::from_slice(&b).map_err(|_|"RECEIPT_INVALID")?;
 if wire(&r)?!=b{return Err("RECEIPT_NONCANONICAL")}
 verify(&r,pin,p,terminal,custody,archive,c,m,a)?;Ok(r)
}
pub fn persist(root:&Path,r:&SealedCorrespondence,pin:&str,p:&WitnessPolicy,terminal:&Anchor,custody:&Path,archive:&Path,c:&Custodian,m:&InventoryAnchor,a:&ArchiveAnchor)->Result<(),&'static str>{
 verify(r,pin,p,terminal,custody,archive,c,m,a)?;
 let location=path(root,pin)?;let bytes=wire(r)?;
 let dir=OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW).open(root).map_err(|_|"ROOT_HOLD")?;
 let mut f=OpenOptions::new().write(true).create_new(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(&location).map_err(|e|if e.kind()==std::io::ErrorKind::AlreadyExists{"RECEIPT_REPLAY"}else{"CREATE_HOLD"})?;
 f.write_all(&bytes).map_err(|_|"WRITE_HOLD")?;f.sync_all().map_err(|_|"SYNC_HOLD")?;dir.sync_all().map_err(|_|"SYNC_HOLD")?;
 same(&location,&f)?;
 if reconstruct(root,pin,p,terminal,custody,archive,c,m,a)?!=*r{return Err("READBACK_MISMATCH")}Ok(())
}
