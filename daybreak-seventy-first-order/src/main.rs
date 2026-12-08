use sha2::{Digest,Sha256};
use fs2::FileExt;
use std::{fs,io,path::Path,io::Write};
const ARCHIVE:&str="ac6782c6caa0733aaf39f3bc3843ee6a767be428d7272b472895e20c032fddc0";
fn h(b:&[u8])->String{format!("{:x}",Sha256::digest(b))}
fn err(s:&str)->io::Error{io::Error::new(io::ErrorKind::InvalidData,s)}
fn receipt()->String{format!("DB79-CONSUMED|48071689032|16171498606|{ARCHIVE}")}
fn lock(d:&Path)->io::Result<fs::File>{
 let f=fs::OpenOptions::new().read(true).write(true).create(true).open(d.join("writer.lock"))?;
 f.try_lock_exclusive()?;Ok(f)
}
fn publish(d:&Path,n:&str,b:&[u8])->io::Result<()>{
 let tmp=d.join(format!("{n}.pending"));let dst=d.join(n);
 let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
 f.write_all(b)?;f.sync_all()?;drop(f);fs::hard_link(&tmp,&dst)?;fs::remove_file(tmp)?;fs::File::open(d)?.sync_all()
}
fn external(c:&Path)->io::Result<()>{
 if fs::read(c.join("consumed.txt"))?!=receipt().as_bytes(){return Err(err("consumption mismatch"))}
 for e in fs::read_dir(c)?{let e=e?;if !e.file_type()?.is_file()||!(e.file_name()=="writer.lock"||e.file_name()=="consumed.txt"){return Err(err("foreign consumption inventory"))}}
 Ok(())
}
fn verify(d:&Path,j:&Path,c:&Path)->io::Result<()>{
 external(c)?;
 if fs::read(d.join("successor.txt"))?!=format!("DB79-SUCCESSOR|71|{}",h(receipt().as_bytes())).as_bytes(){return Err(err("successor mismatch"))}
 if fs::read(j.join("highwater.txt"))?!=receipt().as_bytes(){return Err(err("highwater mismatch"))}
 Ok(())
}
fn main()->io::Result<()>{
 let a:Vec<_>=std::env::args().collect();if a.len()!=6{return Err(err("initialize|verify REGISTRY WITNESS CONSUMPTION ARCHIVE"))}
 let d=Path::new(&a[2]);let j=Path::new(&a[3]);let c=Path::new(&a[4]);let archive=Path::new(&a[5]);
 if h(&fs::read(archive)?)!=ARCHIVE{return Err(err("archive digest mismatch"))}
 // All retention paths must be direct children of existing directories.
 let resolve=|p:&Path|->io::Result<std::path::PathBuf>{
 if p.exists(){return fs::canonicalize(p)}
 let base=p.parent().filter(|x|!x.as_os_str().is_empty()).unwrap_or(Path::new("."));
 Ok(fs::canonicalize(base)?.join(p.file_name().ok_or_else(||err("invalid path"))?))
 };
 let paths=[resolve(d)?,resolve(j)?,resolve(c)?];
 for i in 0..3{for k in i+1..3{if paths[i].starts_with(&paths[k])||paths[k].starts_with(&paths[i]){return Err(err("overlapping domains"))}}}
 let ac=fs::canonicalize(archive)?;if paths.iter().any(|p|ac.starts_with(p)){return Err(err("archive inside retention domain"))}
 let _c=lock(c)?;
 match a[1].as_str(){
 "initialize"=>{
  for e in fs::read_dir(c)?{if e?.file_name()!="writer.lock"{return Err(err("enrollment consumed or interrupted"))}}
  if d.exists()||j.exists(){return Err(err("local history already exists"))}
  // Consume before local writes: interrupted initialization fails closed.
  publish(c,"consumed.txt",receipt().as_bytes())?;
  fs::create_dir(d)?;fs::create_dir(j)?;
  publish(d,"successor.txt",format!("DB79-SUCCESSOR|71|{}",h(receipt().as_bytes())).as_bytes())?;
  publish(j,"highwater.txt",receipt().as_bytes())?;
 },
 "verify"=>{},
 _=>return Err(err("unknown command"))
 }
 verify(d,j,c)?;println!("PASS DB79 {}",h(receipt().as_bytes()));Ok(())
}
