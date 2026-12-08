use sha2::{Sha256,Digest};
use std::{fs,io,path::Path,io::Write};
const RAW:&[u8]=include_bytes!("../../daybreak-sixty-second-order/registry/db69-succession.json");
const PIN:&str="d80080dab51f0d343c2d5310899595b3e2305b26c25866963e0aa83091e46e4b";
const ARCHIVE:&str="e2f353483da466db8f8187cab8a3ad6195d56618b7b37ba02f0f0f78f1f99fb1";
const CAP:usize=2;
fn h(b:&[u8])->String{format!("{:x}",Sha256::digest(b))}
fn err(s:&str)->io::Error{io::Error::new(io::ErrorKind::InvalidData,s)}
fn tip(s:&str)->&str{s.rsplit('|').next().unwrap()}
fn row(i:usize,kind:&str,evidence:&str,prev:&str)->String{
 let p=format!("DB71-REGISTRY|{i}|{kind}|{evidence}|{prev}");
 format!("{p}|{}",h(p.as_bytes()))
}
fn expected()->Vec<String>{
 let a=row(1,"DB69-SUCCESSION",PIN,&"0".repeat(64));
 let b=row(2,"DB70-FROZEN-RETENTION",&h(RAW),tip(&a));
 vec![a,b]
}
fn canonical()->Vec<String>{
 let mut e=expected();let p=tip(&e[1]).to_owned();
 e.push(row(3,"DB72-ARCHIVE-ACQUISITION",ARCHIVE,&p));e
}
fn publish(dir:&Path,name:&str,raw:&str)->io::Result<()>{
 let tmp=dir.join(format!("{name}.pending"));let dst=dir.join(name);
 let mut f=fs::OpenOptions::new().create_new(true).write(true).open(&tmp)?;
 f.write_all(raw.as_bytes())?;f.sync_all()?;drop(f);fs::hard_link(&tmp,&dst)?;fs::remove_file(tmp)?;fs::File::open(dir)?.sync_all()
}
fn read_exact(dir:&Path,n:usize)->io::Result<()>{
 let e=canonical();
 for i in 1..=n{if fs::read(dir.join(format!("record-{i}.txt")))?!=e[i-1].as_bytes(){return Err(err("historical substitution"))}}
 for f in fs::read_dir(dir)?{let name=f?.file_name();if !(1..=n).any(|i|name==std::ffi::OsString::from(format!("record-{i}.txt"))){return Err(err("foreign inventory"))}}
 Ok(())
}
fn pin(j:&Path,n:usize)->io::Result<()>{
 let e=canonical();let raw=format!("DB72-HIGHWATER|{n}|{}",tip(&e[n-1]));
 publish(j,&format!("pin-{n}.txt"),&raw)
}
fn check(j:&Path,n:usize)->io::Result<()>{
 let e=canonical();let raw=format!("DB72-HIGHWATER|{n}|{}",tip(&e[n-1]));
 if fs::read(j.join(format!("pin-{n}.txt")))?!=raw.as_bytes(){return Err(err("highwater mismatch"))}Ok(())
}
fn verify(dir:&Path,j:&Path)->io::Result<usize>{
 if fs::canonicalize(dir)?==fs::canonicalize(j)?{return Err(err("shared directory"))}
 check(j,2)?;let n=if j.join("pin-3.txt").exists(){check(j,3)?;3}else{2};
 for f in fs::read_dir(j)?{let name=f?.file_name();if name!="pin-2.txt"&&(n!=3||name!="pin-3.txt"){return Err(err("foreign witness inventory"))}}
 read_exact(dir,n)?;Ok(n)
}
fn main()->io::Result<()>{
 let a:Vec<_>=std::env::args().collect();if a.len()<4{return Err(err("initialize|verify|admit REGISTRY WITNESS [stop]"))}
 let d=Path::new(&a[2]);let j=Path::new(&a[3]);
 match a[1].as_str(){
 "initialize"=>{fs::create_dir(d)?;fs::create_dir(j)?;for (i,s) in expected().iter().enumerate(){publish(d,&format!("record-{}.txt",i+1),s)?}pin(j,2)?;},
 "verify"=>{},
 "admit"=>{if verify(d,j)?!=2{return Err(err("duplicate or capacity"))}publish(d,"record-3.txt",&canonical()[2])?;if a.get(4).map(String::as_str)==Some("published"){std::process::exit(91)}pin(j,3)?;},
 "reconcile"=>{check(j,2)?;if j.join("pin-3.txt").exists(){verify(d,j)?;}else{for f in fs::read_dir(j)?{if f?.file_name()!="pin-2.txt"{return Err(err("foreign witness inventory"))}}read_exact(d,3)?;pin(j,3)?;}},
 _=>return Err(err("unknown command"))
 }
 let n=verify(d,j)?;println!("{n}|{}",tip(&canonical()[n-1]));Ok(())
}
