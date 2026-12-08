use sha2::{Digest,Sha256};
use fs2::FileExt;
use std::{fs,io,path::Path,io::Write};
const RUN:&str="48067327056";
const COMMIT:&str="f74909229315b67b613799fe0c15eeb1e4a21869";
fn h(b:&[u8])->String{format!("{:x}",Sha256::digest(b))}
fn err(s:&str)->io::Error{io::Error::new(io::ErrorKind::InvalidData,s)}
fn parent()->String{format!("DB77-HOSTED|{RUN}|{COMMIT}|completed|success")}
fn successor(p:&[u8])->String{format!("DB78-SUCCESSOR|70|{}",h(p))}
fn highwater(p:&[u8])->String{format!("DB78-HIGHWATER|70|{}|{}",h(p),h(successor(p).as_bytes()))}
fn publish(d:&Path,n:&str,b:&[u8])->io::Result<()>{
 let dst=d.join(n);let tmp=d.join(format!("{n}.pending"));
 if dst.exists(){return Err(err("existing publication"))}
 let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
 f.write_all(b)?;f.sync_all()?;drop(f);fs::hard_link(&tmp,&dst)?;fs::remove_file(tmp)?;fs::File::open(d)?.sync_all()
}
fn exact(d:&Path,n:&str,b:&[u8])->io::Result<()>{if fs::read(d.join(n))?!=b{return Err(err("retained evidence mismatch"))}Ok(())}
fn lock(d:&Path)->io::Result<fs::File>{
 let f=fs::OpenOptions::new().read(true).write(true).create(true).open(d.join("writer.lock"))?;
 f.try_lock_exclusive()?;Ok(f)
}
fn verify(d:&Path,j:&Path,p:&[u8])->io::Result<()>{
 exact(j,"parent.txt",p)?;
 exact(j,"highwater.txt",highwater(p).as_bytes())?;
 exact(d,"successor.txt",successor(p).as_bytes())?;
 for (base,names) in [(d,vec!["writer.lock","successor.txt"]),(j,vec!["writer.lock","parent.txt","highwater.txt"])]{
  for e in fs::read_dir(base)?{let e=e?;if !e.file_type()?.is_file()||!names.iter().any(|n|e.file_name()==std::ffi::OsStr::new(n)){return Err(err("foreign or interrupted inventory"))}}
 }Ok(())
}
fn main()->io::Result<()>{
 let a:Vec<_>=std::env::args().collect();if a.len()!=5{return Err(err("initialize|verify REGISTRY WITNESS EXTERNAL_PARENT"))}
 let d=Path::new(&a[2]);let j=Path::new(&a[3]);let external=Path::new(&a[4]);
 let p=fs::read(external)?;if p!=parent().as_bytes(){return Err(err("external parent commitment mismatch"))}
 if a[1]=="initialize"{fs::create_dir(d)?;fs::create_dir(j)?;}
 let dc=fs::canonicalize(d)?;let jc=fs::canonicalize(j)?;let ec=fs::canonicalize(external)?;
 if dc.starts_with(&jc)||jc.starts_with(&dc)||ec.starts_with(&dc)||ec.starts_with(&jc){return Err(err("overlapping retention domains"))}
 let _d=lock(d)?;let _j=lock(j)?;
 match a[1].as_str(){
 "initialize"=>{publish(j,"parent.txt",&p)?;publish(d,"successor.txt",successor(&p).as_bytes())?;publish(j,"highwater.txt",highwater(&p).as_bytes())?;},
 "verify"=>{},
 _=>return Err(err("unknown command"))
 }
 verify(d,j,&p)?;println!("PASS DB78 {}",highwater(&p));Ok(())
}
#[cfg(test)]mod tests{use super::*;
 #[test]fn exact_external_parent(){let p=parent();assert_eq!(p,"DB77-HOSTED|48067327056|f74909229315b67b613799fe0c15eeb1e4a21869|completed|success");assert!(highwater(p.as_bytes()).contains(&h(successor(p.as_bytes()).as_bytes())));}
}
