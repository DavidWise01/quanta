use sha2::{Sha256,Digest};
use std::{fs,io,path::Path,io::Write};
const RAW:&[u8]=include_bytes!("../registry/db69-succession.json");
const PIN:&str="d80080dab51f0d343c2d5310899595b3e2305b26c25866963e0aa83091e46e4b";
fn h(b:&[u8])->String{format!("{:x}",Sha256::digest(b))}
fn verify(b:&[u8])->bool{
 if b!=RAW{return false}
 let Ok(v)=serde_json::from_slice::<serde_json::Value>(b)else{return false};
 let Some(p)=v["payload"].as_str()else{return false};
 v["digest"].as_str()==Some(PIN)&&h(p.as_bytes())==PIN
}
fn publish(dir:&Path,b:&[u8])->io::Result<()>{
 if !verify(b){return Err(io::Error::new(io::ErrorKind::InvalidData,"invalid frozen receipt"))}
 fs::create_dir_all(dir)?;
 let dst=dir.join("db69-succession.json");
 if dst.exists(){return if fs::read(&dst)?==b{Ok(())}else{Err(io::Error::new(io::ErrorKind::AlreadyExists,"conflicting historical receipt"))}}
 let tmp=dir.join("db69-succession.pending");
 let mut f=fs::OpenOptions::new().create_new(true).write(true).open(&tmp)?;
 f.write_all(b)?;f.sync_all()?;drop(f);
 fs::hard_link(&tmp,&dst)?;fs::remove_file(tmp)?;fs::File::open(dir)?.sync_all()
}
fn main()->io::Result<()>{
 let a:Vec<String>=std::env::args().collect();
 if a.len()!=3{return Err(io::Error::new(io::ErrorKind::InvalidInput,"verify FILE or retain DIRECTORY"))}
 match a[1].as_str(){
 "verify"=>{if !verify(&fs::read(&a[2])?){return Err(io::Error::new(io::ErrorKind::InvalidData,"historical receipt mismatch"))}},
 "retain"=>publish(Path::new(&a[2]),RAW)?,
 _=>return Err(io::Error::new(io::ErrorKind::InvalidInput,"unknown command"))
 }println!("PASS frozen DB69 receipt {PIN}");Ok(())
}
#[cfg(test)]mod tests{use super::*;
#[test]fn exact_bytes(){
 assert!(verify(RAW));assert_eq!(RAW.len(),365);
 for i in 0..RAW.len(){assert!(!verify(&RAW[..i]));}
 let mut b=RAW.to_vec();for i in 0..b.len(){for bit in 0..8{b[i]^=1<<bit;assert!(!verify(&b));b[i]^=1<<bit;}}
 let mut b=RAW.to_vec();b.push(10);assert!(!verify(&b));
 println!("PASS 365 prefixes, 2920 bit mutations, 1 trailing-byte rejection");
}
}
