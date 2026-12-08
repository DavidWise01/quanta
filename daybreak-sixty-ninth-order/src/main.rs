use sha2::{Digest,Sha256};
use fs2::FileExt;
use std::{fs,io,path::Path};
const PARENT_RUN:u64=47981060694;
const PARENT_COMMIT:&str="e5e9c7b6ffb9936433c62e9cc1ba6cf4bfce1dbe";
const ORDER:u64=69;
fn h(b:&[u8])->String{format!("{:x}",Sha256::digest(b))}
fn predecessor()->String{format!("DB76-PREDECESSOR|{PARENT_RUN}|{PARENT_COMMIT}|PASS")}
fn predecessor_hash()->String{h(predecessor().as_bytes())}
fn witness()->String{format!("DB77-RETAINED-HIGHWATER|LXXVI|{PARENT_RUN}|{}|{}",PARENT_COMMIT,predecessor_hash())}
fn witness_hash()->String{h(witness().as_bytes())}
fn successor()->String{format!("DB77-SUCCESSOR|{ORDER}|{}|{}",predecessor_hash(),witness_hash())}
fn verify_pair(record:&str,witness_record:&str,prior:&str,ordinal:u64)->bool{
 if prior!=predecessor(){return false}
 if witness_record!=witness()||record!=successor()||ordinal!=ORDER{return false}
 let f:Vec<_>=record.split('|').collect();
 f.len()==4&&f[0]=="DB77-SUCCESSOR"&&f[1]=="69"&&f[2]==h(prior.as_bytes())&&f[3]==h(witness_record.as_bytes())
}
fn verify_pair_bytes(r:&[u8],w:&[u8],p:&[u8],ordinal:u64)->bool{
 match (std::str::from_utf8(r),std::str::from_utf8(w),std::str::from_utf8(p)){
  (Ok(r),Ok(w),Ok(p))=>verify_pair(r,w,p,ordinal),_=>false
 }
}
fn lock(dir:&Path)->io::Result<fs::File>{
 fs::create_dir_all(dir)?;
 let f=fs::OpenOptions::new().read(true).write(true).create(true).open(dir.join("writer.lock"))?;
 f.try_lock_exclusive()?;Ok(f)
}
fn publish(dir:&Path,name:&str,raw:&str)->io::Result<()>{
 let dst=dir.join(name);
 if dst.exists(){if fs::read(&dst)?==raw.as_bytes(){return Ok(())}return Err(io::Error::new(io::ErrorKind::AlreadyExists,"append-only conflict"))}
 let tmp=dir.join(format!("{name}.pending"));
 let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
 use std::io::Write;f.write_all(raw.as_bytes())?;f.sync_all()?;drop(f);
 fs::hard_link(&tmp,&dst)?;fs::remove_file(tmp)?;fs::File::open(dir)?.sync_all()
}
fn main()->io::Result<()>{
 let a:Vec<String>=std::env::args().collect();
 if a.len()!=3{return Err(io::Error::new(io::ErrorKind::InvalidInput,"retain|verify DIRECTORY"))}
 let dir=Path::new(&a[2]);let _l=lock(dir)?;
 match a[1].as_str(){
 "retain"=>{if !verify_pair(&successor(),&witness(),&predecessor(),ORDER){return Err(io::Error::new(io::ErrorKind::InvalidData,"cross-pair denied"))}
 publish(dir,"predecessor.txt",&predecessor())?;
 publish(dir,"witness.txt",&witness())?;
 publish(dir,"successor.txt",&successor())?;
 },
 "verify"=>{},
 _=>return Err(io::Error::new(io::ErrorKind::InvalidInput,"unknown command"))
 }
 let p=fs::read(dir.join("predecessor.txt"))?;
 let w=fs::read(dir.join("witness.txt"))?;
 let r=fs::read(dir.join("successor.txt"))?;
 if !verify_pair_bytes(&r,&w,&p,ORDER){return Err(io::Error::new(io::ErrorKind::InvalidData,"retained cross-pair mismatch"))}
 println!("PASS LXXVI ancestry, retained highwater binding and LXXVII successor");
 Ok(())
}
#[cfg(test)]mod tests{use super::*;
#[test]fn exact_cross_pair(){assert!(verify_pair(&successor(),&witness(),&predecessor(),69));}
#[test]fn swapped_or_stale_witnesses(){
 let w=format!("{}x",witness());assert!(!verify_pair(&successor(),&w,&predecessor(),69));
 let p=format!("{}x",predecessor());assert!(!verify_pair(&successor(),&witness(),&p,69));
 assert!(!verify_pair(&successor(),&witness(),&predecessor(),68));
 let wrong=format!("DB77-RETAINED-HIGHWATER|LXXV|{PARENT_RUN}|{PARENT_COMMIT}|{}",predecessor_hash());
 assert!(!verify_pair(&successor(),&wrong,&predecessor(),69));
}
#[test]fn every_digest_bit_is_bound(){
 let prior=predecessor();let wit=witness();
 let digests=[Sha256::digest(prior.as_bytes()),Sha256::digest(wit.as_bytes())];
 let hashes=[predecessor_hash(),witness_hash()];
 let mut binary=0;let mut encoding=0;
 for side in 0..2{
  let mut raw=digests[side];
  for i in 0..32{for bit in 0..8{
   raw[i]^=1<<bit;
   let changed=format!("{:x}",raw);
   let mut pair=hashes.clone();pair[side]=changed;
   let candidate=format!("DB77-SUCCESSOR|69|{}|{}",pair[0],pair[1]);
   assert!(!verify_pair_bytes(candidate.as_bytes(),wit.as_bytes(),prior.as_bytes(),69));
   raw[i]^=1<<bit;binary+=1;
  }}
  let mut bytes=hashes[side].as_bytes().to_vec();
  for i in 0..64{for bit in 0..8{
   bytes[i]^=1<<bit;
   let mut candidate=b"DB77-SUCCESSOR|69|".to_vec();
   if side==0{candidate.extend_from_slice(&bytes);candidate.push(b'|');candidate.extend_from_slice(hashes[1].as_bytes());}
   else{candidate.extend_from_slice(hashes[0].as_bytes());candidate.push(b'|');candidate.extend_from_slice(&bytes);}
   assert!(!verify_pair_bytes(&candidate,wit.as_bytes(),prior.as_bytes(),69));
   bytes[i]^=1<<bit;encoding+=1;
  }}
 }
 assert_eq!(binary,512);assert_eq!(encoding,1024);
 println!("PASS {binary} binary digest mutations and {encoding} encoded bit mutations");
}
#[test]fn register_is_append_only_and_idempotent(){
 let dir=std::env::temp_dir().join(format!("db77-{}",std::process::id()));
 let _=fs::remove_dir_all(&dir);
 {let _l=lock(&dir).unwrap();publish(&dir,"predecessor.txt",&predecessor()).unwrap();publish(&dir,"witness.txt",&witness()).unwrap();publish(&dir,"successor.txt",&successor()).unwrap();}
 {let _l=lock(&dir).unwrap();publish(&dir,"successor.txt",&successor()).unwrap();assert!(publish(&dir,"successor.txt","substitute").is_err());}
 assert_eq!(fs::read_to_string(dir.join("successor.txt")).unwrap(),successor());
 fs::remove_dir_all(dir).unwrap();
}
}
