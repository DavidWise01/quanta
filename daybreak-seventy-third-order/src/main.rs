use sha2::{Digest,Sha256};
use fs2::FileExt;
use std::{fs,io,path::Path,io::Write};
const ARCHIVE:&str="88bf21fb88cf241dccc60e4fa66125002dca2f0393681f088f170ebff6aba722";
fn h(b:&[u8])->String{format!("{:x}",Sha256::digest(b))}
fn err(s:&str)->io::Error{io::Error::new(io::ErrorKind::InvalidData,s)}
fn receipt()->String{format!("DB81-CONSUMED|48094085692|16182469210|{ARCHIVE}")}
fn row()->String{format!("DB81-SUCCESSOR|73|{}",h(receipt().as_bytes()))}
fn pin()->String{format!("DB81-HIGHWATER|73|{}",h(row().as_bytes()))}
fn complete()->String{format!("DB81-COMPLETE|{}|{}|{}",h(receipt().as_bytes()),h(row().as_bytes()),h(pin().as_bytes()))}
fn cut(stop:&str,stage:&str){if stop==stage{std::process::exit(91)}}
fn publish(d:&Path,n:&str,b:&[u8],stop:&str)->io::Result<()>{
 let tmp=d.join(format!("{n}.pending"));let dst=d.join(n);
 let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
 cut(stop,&format!("{n}-opened"));f.write_all(b)?;cut(stop,&format!("{n}-written"));f.sync_all()?;drop(f);cut(stop,&format!("{n}-synced"));fs::hard_link(&tmp,&dst)?;cut(stop,&format!("{n}-linked"));fs::remove_file(tmp)?;cut(stop,&format!("{n}-unlinked"));fs::File::open(d)?.sync_all()?;cut(stop,&format!("{n}-directory-synced"));Ok(())
}
fn check(d:&Path,n:&str,b:&[u8])->io::Result<bool>{
 if !d.exists(){return Ok(false)}
 let p=d.join(n);
 match fs::symlink_metadata(&p){Ok(m)=>{if !m.file_type().is_file()||fs::read(p)?!=b{return Err(err("conflicting retained record"))}Ok(true)},Err(e) if e.kind()==io::ErrorKind::NotFound=>Ok(false),Err(e)=>Err(e)}
}
fn inventory(d:&Path,allowed:&[&str])->io::Result<()>{
 if !d.exists(){return Ok(())}
 for e in fs::read_dir(d)?{let e=e?;if !e.file_type()?.is_file()||!allowed.iter().any(|n|e.file_name()==std::ffi::OsStr::new(n)){return Err(err("foreign or interrupted staging inventory"))}}Ok(())
}
fn state(d:&Path,j:&Path,c:&Path)->io::Result<(bool,bool,bool,bool)>{
 inventory(c,&["writer.lock","consumed.txt","complete.txt"])?;
 inventory(d,&["successor.txt"])?;inventory(j,&["highwater.txt"])?;
 let a=check(c,"consumed.txt",receipt().as_bytes())?;
 let b=check(d,"successor.txt",row().as_bytes())?;
 let p=check(j,"highwater.txt",pin().as_bytes())?;
 let z=check(c,"complete.txt",complete().as_bytes())?;
 if (b&&!a)||(p&&!b)||(z&&!(a&&b&&p)){return Err(err("missing published ancestry"))}
 Ok((a,b,p,z))
}
fn lock(c:&Path)->io::Result<fs::File>{
 let f=fs::OpenOptions::new().read(true).write(true).create(true).open(c.join("writer.lock"))?;
 f.try_lock_exclusive()?;Ok(f)
}
fn recover_staging(d:&Path,j:&Path,c:&Path)->io::Result<()>{
 let records=[(c,"consumed.txt",receipt()),(d,"successor.txt",row()),(j,"highwater.txt",pin()),(c,"complete.txt",complete())];
 let mut flags=[false;4];let mut pending=[false;4];
 inventory(c,&["writer.lock","consumed.txt","complete.txt","consumed.txt.pending","complete.txt.pending"])?;
 inventory(d,&["successor.txt","successor.txt.pending"])?;
 inventory(j,&["highwater.txt","highwater.txt.pending"])?;
 for (i,(base,name,raw)) in records.iter().enumerate(){
  flags[i]=check(base,name,raw.as_bytes())?;
  let path=base.join(format!("{name}.pending"));
  if path.exists(){
   let bytes=fs::read(&path)?;
   if !raw.as_bytes().starts_with(&bytes)||(flags[i]&&bytes!=raw.as_bytes()){return Err(err("conflicting staging"))}
   pending[i]=true;
  }
  if i>0&&(flags[i]||pending[i])&&!flags[i-1]{return Err(err("missing staged predecessor"))}
 }
 if pending.iter().filter(|&&x|x).count()>1{return Err(err("multiple interrupted publications"))}
 if flags[3]&&!(flags[0]&&flags[1]&&flags[2]){return Err(err("completed history missing"))}
 // An unpublished consumption fragment is not authorization; require explicit initialization again.
 for (i,(base,name,_)) in records.iter().enumerate(){
  if pending[i]{fs::remove_file(base.join(format!("{name}.pending")))?;fs::File::open(base)?.sync_all()?;}
 }
 Ok(())
}
fn finish(d:&Path,j:&Path,c:&Path,stop:&str)->io::Result<()>{
 let (a,b,p,z)=state(d,j,c)?;
 if !a{return Err(err("original consumption required"))}
 if z{return Ok(())}
 if !d.exists(){fs::create_dir(d)?;fs::File::open(d.parent().filter(|p|!p.as_os_str().is_empty()).unwrap_or(Path::new(".")))?.sync_all()?}
 cut(stop,"registry-created");
 if !b{publish(d,"successor.txt",row().as_bytes(),stop)?}
 cut(stop,"registry-published");
 if !j.exists(){fs::create_dir(j)?;fs::File::open(j.parent().filter(|p|!p.as_os_str().is_empty()).unwrap_or(Path::new(".")))?.sync_all()?}
 cut(stop,"witness-created");
 if !p{publish(j,"highwater.txt",pin().as_bytes(),stop)?}
 cut(stop,"witness-published");
 publish(c,"complete.txt",complete().as_bytes(),stop)?;
 cut(stop,"completion-published");Ok(())
}
fn main()->io::Result<()>{
 let a:Vec<_>=std::env::args().collect();if a.len()<6||a.len()>7{return Err(err("initialize|verify|reconcile REGISTRY WITNESS CONSUMPTION ARCHIVE [stop]"))}
 let d=Path::new(&a[2]);let j=Path::new(&a[3]);let c=Path::new(&a[4]);let archive=Path::new(&a[5]);let stop=a.get(6).map(String::as_str).unwrap_or("");
 if h(&fs::read(archive)?)!=ARCHIVE{return Err(err("archive digest mismatch"))}
 let resolve=|p:&Path|->io::Result<std::path::PathBuf>{if p.exists(){return fs::canonicalize(p)}let base=p.parent().filter(|x|!x.as_os_str().is_empty()).unwrap_or(Path::new("."));Ok(fs::canonicalize(base)?.join(p.file_name().ok_or_else(||err("invalid path"))?))};
 let paths=[resolve(d)?,resolve(j)?,resolve(c)?];
 for i in 0..3{for k in i+1..3{if paths[i].starts_with(&paths[k])||paths[k].starts_with(&paths[i]){return Err(err("overlapping domains"))}}}
 let ac=fs::canonicalize(archive)?;if paths.iter().any(|p|ac.starts_with(p)){return Err(err("archive inside retention domain"))}
 if !c.is_dir(){return Err(err("retained consumption authority absent"))}
 let _c=lock(c)?;
 match a[1].as_str(){
 "initialize"=>{if state(d,j,c)?!=(false,false,false,false)||d.exists()||j.exists(){return Err(err("enrollment already consumed or local history exists"))}publish(c,"consumed.txt",receipt().as_bytes(),stop)?;cut(stop,"consumed");finish(d,j,c,stop)?;},
 "reconcile"=>{recover_staging(d,j,c)?;finish(d,j,c,stop)?;},
 "verify"=>{},
 _=>return Err(err("unknown command"))
 }
 if state(d,j,c)?!=(true,true,true,true){return Err(err("incomplete original enrollment"))}
 println!("PASS DB81 {}",h(complete().as_bytes()));Ok(())
}
