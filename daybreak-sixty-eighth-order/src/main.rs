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
use fs2::FileExt;
fn lock(d:&Path)->io::Result<fs::File>{
 let f=fs::OpenOptions::new().read(true).write(true).create(true).open(d.join("writer.lock"))?;
 f.try_lock_exclusive()?;Ok(f)
}
fn cut(stop:&str,kind:&str,stage:&str){if stop==format!("{kind}-{stage}"){std::process::exit(91)}}
fn publish(d:&Path,name:&str,raw:&str,stop:&str,kind:&str)->io::Result<()>{
 let tmp=d.join(format!("{name}.pending"));let dst=d.join(name);
 let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
 cut(stop,kind,"opened");f.write_all(raw.as_bytes())?;cut(stop,kind,"written");f.sync_all()?;drop(f);cut(stop,kind,"synced");fs::hard_link(&tmp,&dst)?;cut(stop,kind,"linked");fs::remove_file(tmp)?;cut(stop,kind,"unlinked");fs::File::open(d)?.sync_all()?;cut(stop,kind,"directory-synced");Ok(())
}
fn pin(n:usize)->String{format!("DB72-HIGHWATER|{n}|{}",tip(&canonical()[n-1]))}
fn exact(d:&Path,name:&str,s:&str)->io::Result<()>{if fs::read(d.join(name))?!=s.as_bytes(){return Err(err("canonical mismatch"))}Ok(())}
fn inventory(d:&Path,allowed:&[&str])->io::Result<()>{
 for f in fs::read_dir(d)?{let f=f?;let name=f.file_name();if !f.file_type()?.is_file()||!allowed.iter().any(|x|name==std::ffi::OsStr::new(x)){return Err(err("foreign inventory"))}}Ok(())
}
fn staged(d:&Path,name:&str,raw:&str)->io::Result<bool>{
 let p=d.join(format!("{name}.pending"));if !p.exists(){return Ok(false)}
 let b=fs::read(p)?;if !prefix_gate(raw.as_bytes(),&b,d.join(name).exists()){return Err(err("conflicting staging"))}Ok(true)
}
fn state(d:&Path,j:&Path,recover:bool)->io::Result<usize>{
 let e=canonical();inventory(d,&["writer.lock","record-1.txt","record-2.txt","record-3.txt","record-3.txt.pending"])?;
 inventory(j,&["writer.lock","pin-2.txt","pin-3.txt","pin-3.txt.pending","prepare-3.txt","prepare-3.txt.pending"])?;
 exact(d,"record-1.txt",&e[0])?;exact(d,"record-2.txt",&e[1])?;exact(j,"pin-2.txt",&pin(2))?;
 let p=j.join("prepare-3.txt").exists();let r=d.join("record-3.txt").exists();let h=j.join("pin-3.txt").exists();
 if p{exact(j,"prepare-3.txt",&e[2])?}if r{exact(d,"record-3.txt",&e[2])?}if h{exact(j,"pin-3.txt",&pin(3))?}
 if (r&&!p)||(h&&!r){return Err(err("missing published history"))}
 let ps=staged(j,"prepare-3.txt",&e[2])?;let rs=staged(d,"record-3.txt",&e[2])?;let hs=staged(j,"pin-3.txt",&pin(3))?;
 let pin_bytes=pin(3);let flags=[p,r,h];let staged_flags=[ps,rs,hs];
 let raw=[e[2].as_bytes(),e[2].as_bytes(),pin_bytes.as_bytes()];
 for (i,k) in [(0,1),(1,2),(0,2)]{
 let x=if staged_flags[i]||flags[i]{raw[i]}else{&[]};
 let y=if staged_flags[k]||flags[k]{raw[k]}else{&[]};
 if !paired_gate(raw[i],raw[k],x,y,flags[i],flags[k]){return Err(err("invalid paired staging order"))}
 }
 if (rs&&!p)||(hs&&!r){return Err(err("invalid staging order"))}
 if !recover{if ps||rs||hs||p!=h{return Err(err("interrupted publication"))}return Ok(if h{3}else{2})}
 for (base,name,yes) in [(j,"prepare-3.txt.pending",ps),(d,"record-3.txt.pending",rs),(j,"pin-3.txt.pending",hs)]{if yes{fs::remove_file(base.join(name))?;fs::File::open(base)?.sync_all()?}}
 if p&&!r{publish(d,"record-3.txt",&e[2],"","record")?}
 if p&&!h{publish(j,"pin-3.txt",&pin(3),"","pin")?}
 state(d,j,false)
}
fn main()->io::Result<()>{
 let a:Vec<_>=std::env::args().collect();if a.len()<4{return Err(err("initialize|verify|admit|reconcile REGISTRY WITNESS [stop]"))}
 let d=Path::new(&a[2]);let j=Path::new(&a[3]);let cmd=&a[1];let stop=a.get(4).map(String::as_str).unwrap_or("");
 if cmd=="initialize"{fs::create_dir(d)?;fs::create_dir(j)?;}
 let dc=fs::canonicalize(d)?;let jc=fs::canonicalize(j)?;if dc.starts_with(&jc)||jc.starts_with(&dc){return Err(err("overlapping domains"))}
 let _a=lock(d)?;let _b=lock(j)?;
 match cmd.as_str(){
 "initialize"=>{for(i,s)in expected().iter().enumerate(){publish(d,&format!("record-{}.txt",i+1),s,"","genesis")?}publish(j,"pin-2.txt",&pin(2),"","genesis")?;},
 "verify"=>{},
 "admit"=>{if state(d,j,false)?!=2{return Err(err("duplicate admission"))}let e=canonical();publish(j,"prepare-3.txt",&e[2],stop,"prepare")?;publish(d,"record-3.txt",&e[2],stop,"record")?;publish(j,"pin-3.txt",&pin(3),stop,"pin")?;},
 "reconcile"=>{state(d,j,true)?;},
 _=>return Err(err("unknown command"))
 }
 let n=state(d,j,false)?;println!("{n}|{}",tip(&canonical()[n-1]));Ok(())
}

fn prefix_gate(expected:&[u8],observed:&[u8],published:bool)->bool{
 if published{observed==expected}else{expected.starts_with(observed)}
}
#[cfg(test)]mod staging_tests{use super::*;
 #[test]fn exhaustive(){
 let e=canonical();let p=pin(3);let mut prefixes=0u64;let mut mutations=0u64;
 for raw in [e[2].as_bytes(),e[2].as_bytes(),p.as_bytes()]{
 for l in 0..=raw.len(){
 assert!(prefix_gate(raw,&raw[..l],false));
 assert_eq!(prefix_gate(raw,&raw[..l],true),l==raw.len());
 if l<raw.len(){prefixes+=1}
 let mut b=raw[..l].to_vec();
 for i in 0..l{for bit in 0..8{b[i]^=1<<bit;
 assert!(!prefix_gate(raw,&b,false));assert!(!prefix_gate(raw,&b,true));
 b[i]^=1<<bit;mutations+=1;}}
 }
 }
 assert_eq!(prefixes,551);assert_eq!(mutations,470248);
 println!("PASS {prefixes} proper prefixes and {mutations} bit mutation candidates");
 }
}

fn paired_gate(a:&[u8],b:&[u8],x:&[u8],y:&[u8],ap:bool,bp:bool)->bool{
 if !ap&&(bp||!y.is_empty()){return false}
 prefix_gate(a,x,ap)&&prefix_gate(b,y,bp)
}
#[cfg(test)]mod paired_tests{use super::*;
 #[test]fn exhaustive_pairs(){
 let e=canonical();let p=pin(3);let a=e[2].as_bytes();let b=p.as_bytes();
 let mut total=0u64;let mut accepted=0u64;
 for (x,y) in [(a,a),(a,b),(a,b)]{
 for i in 0..=x.len(){for j in 0..=y.len(){
 for ap in [false,true]{for bp in [false,true]{
 let actual=paired_gate(x,y,&x[..i],&y[..j],ap,bp);
 let expected=match(ap,bp){(false,false)=>j==0,(false,true)=>false,(true,false)=>i==x.len(),(true,true)=>i==x.len()&&j==y.len()};
 assert_eq!(actual,expected);total+=1;if actual{accepted+=1}
 }}}}
 }
 assert_eq!(total,377600);assert_eq!(accepted,1111);
 println!("PASS {total} paired cases, {accepted} accepted, {} rejected",total-accepted);
 }
}

#[cfg(test)]mod paired_bitwise_tests{use super::*;
 #[test]fn exhaustive_paired_prefix_bit_mutations(){
 let e=canonical();let high=pin(3);
 let pairs:[(&[u8],&[u8]);3]=[(e[2].as_bytes(),e[2].as_bytes()),(e[2].as_bytes(),high.as_bytes()),(e[2].as_bytes(),high.as_bytes())];
 let mut prefix_pairs=0u64;let mut mutation_assertions=0u64;let mut accepted_controls=0u64;
 for (left,right) in pairs{
  for i in 0..=left.len(){for j in 0..=right.len(){
   prefix_pairs+=1;let x=&left[..i];let y=&right[..j];
   for ap in [false,true]{for bp in [false,true]{
    let baseline=paired_gate(left,right,x,y,ap,bp);
    let want=match(ap,bp){(false,false)=>j==0,(false,true)=>false,(true,false)=>i==left.len(),(true,true)=>i==left.len()&&j==right.len()};
    assert_eq!(baseline,want);if baseline{accepted_controls+=1;}
    if (ap,bp)==(false,false)||(ap,bp)==(true,true) {
     let mut mx=x.to_vec();
     for k in 0..mx.len(){for bit in 0..8{mx[k]^=1<<bit;assert!(!paired_gate(left,right,&mx,y,ap,bp));mx[k]^=1<<bit;mutation_assertions+=1;}}
     let mut my=y.to_vec();
     for k in 0..my.len(){for bit in 0..8{my[k]^=1<<bit;assert!(!paired_gate(left,right,x,&my,ap,bp));my[k]^=1<<bit;mutation_assertions+=1;}}
    }
   }}
  }}
 }
 assert_eq!(prefix_pairs,94400);
 assert_eq!(mutation_assertions,307260672);
 assert_eq!(accepted_controls,1111);
 println!("PASS {prefix_pairs} prefix pairs; {mutation_assertions} paired bit assertions across two mutation states plus four-state controls; {accepted_controls} canonical accepts");
 }
}
