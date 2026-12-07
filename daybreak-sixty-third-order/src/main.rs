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
fn validate(r:&[String],count:usize,pin:&str)->bool{
 let e=expected();count>=1&&count<=CAP&&r.len()>=count&&r.len()<=CAP&&r==&e[..r.len()]&&tip(&r[count-1])==pin
}
fn read(dir:&Path)->io::Result<Vec<String>>{
 let mut r=Vec::new();for i in 1..=CAP{let p=dir.join(format!("record-{i}.txt"));if !p.exists(){break}r.push(fs::read_to_string(p)?)}
 for e in fs::read_dir(dir)?{let n=e?.file_name().to_string_lossy().into_owned();if ! (1..=r.len()).any(|i|n==format!("record-{i}.txt")){return Err(err("foreign or interrupted inventory"))}}
 if r!=expected()[..r.len()]{return Err(err("historical substitution"))}Ok(r)
}
fn put(dir:&Path,i:usize,s:&str)->io::Result<()>{
 let dst=dir.join(format!("record-{i}.txt"));let tmp=dir.join(format!("record-{i}.pending"));
 let mut f=fs::OpenOptions::new().create_new(true).write(true).open(&tmp)?;f.write_all(s.as_bytes())?;f.sync_all()?;drop(f);fs::hard_link(&tmp,&dst)?;fs::remove_file(tmp)?;fs::File::open(dir)?.sync_all()
}
fn retain(dir:&Path)->io::Result<()>{
 fs::create_dir_all(dir)?;let r=read(dir)?;let e=expected();
 for i in r.len()..CAP{put(dir,i+1,&e[i])?}
 let actual=read(dir)?;if !validate(&actual,CAP,tip(&e[CAP-1])){return Err(err("terminal highwater mismatch"))}Ok(())
}
fn main()->io::Result<()>{
 let a:Vec<_>=std::env::args().collect();if a.len()!=3{return Err(err("retain DIRECTORY or verify DIRECTORY"))}
 let dir=Path::new(&a[2]);match a[1].as_str(){"retain"=>retain(dir)?,"verify"=>{},"admit"=>return Err(err("fixed registry capacity exhausted")),_=>return Err(err("unknown command"))}
 let r=read(dir)?;let e=expected();if !validate(&r,CAP,tip(&e[1])){return Err(err("retained highwater denied"))}
 println!("PASS DB71 terminal {} archive {}",tip(&r[1]),ARCHIVE);Ok(())
}
#[cfg(test)]mod tests{use super::*;
#[test]fn historical_integrity(){
 let e=expected();let pin=tip(&e[1]);assert!(validate(&e,2,pin));
 assert!(!validate(&e[..1],2,pin));assert!(!validate(&[],2,pin));
 assert!(!validate(&[e[1].clone(),e[0].clone()],2,pin));assert!(!validate(&[e[0].clone(),e[0].clone()],2,pin));
 assert!(!validate(&e,2,&"f".repeat(64)));assert!(!validate(&e,3,pin));
 let mut extra=e.clone();extra.push(e[1].clone());assert!(!validate(&extra,2,pin));
 let mut count=0;for k in 0..2{let mut b=e[k].as_bytes().to_vec();for i in 0..b.len(){for bit in 0..8{b[i]^=1<<bit;let mut r=e.clone();if let Ok(s)=String::from_utf8(b.clone()){r[k]=s;assert!(!validate(&r,2,pin))}b[i]^=1<<bit;count+=1}}}
 println!("PASS seven structural denials and {count} bit mutation candidates");
}
}
