use sha2::{Digest,Sha256};
use serde_json::Value;
use std::{fs,io::Write,path::Path};
const FROZEN:&[u8]=include_bytes!("../../daybreak-forty-second-order/registry/db49-succession.json");
const PIN:&str="a8ed72f16235edbe0486ad5250dc7b71612ad10eace5cf8acd2b38a4b3ebc801";
fn h(b:&[u8])->String{format!("{:x}",Sha256::digest(b))}
fn frozen(raw:&[u8])->bool{if raw!=FROZEN{return false}let v:Value=serde_json::from_slice(raw).unwrap();v["receipt"]["hash"].as_str()==Some(PIN)&&h(v["receipt"]["payload"].as_str().unwrap().as_bytes())==PIN}
fn row(i:usize,kind:&str,evidence:&str,prev:&str)->String{let p=format!("DB51-REGISTRY|{i}|{kind}|{evidence}|{prev}");format!("{p}|{}",h(p.as_bytes()))}
fn expected()->Vec<String>{let a=row(1,"DB49-SUCCESSION",PIN,&"0".repeat(64));let b=row(2,"DB50-RETENTION",&h(FROZEN),a.rsplit('|').next().unwrap());vec![a,b]}
fn validate(rows:&[String])->bool{rows==expected()}
fn publish(dir:&Path,rows:&[String]){assert!(validate(rows));fs::create_dir_all(dir).unwrap();for(i,r)in rows.iter().enumerate(){let dest=dir.join(format!("record-{}.txt",i+1));let tmp=dest.with_extension("tmp");if dest.exists(){assert_eq!(fs::read(&dest).unwrap(),r.as_bytes());continue}let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&tmp).unwrap();f.write_all(r.as_bytes()).unwrap();f.sync_all().unwrap();drop(f);fs::hard_link(&tmp,&dest).unwrap();fs::remove_file(tmp).unwrap();fs::File::open(dir).unwrap().sync_all().unwrap();}}
fn main(){assert!(frozen(FROZEN));let rows=expected();let arg=std::env::args().nth(1).expect("output directory");let dir=Path::new(&arg);publish(dir,&rows);let read:Vec<_>=(1..=2).map(|i|fs::read_to_string(dir.join(format!("record-{i}.txt"))).unwrap()).collect();assert!(validate(&read));println!("PASS registry terminal {}",rows[1].rsplit('|').next().unwrap());}
#[cfg(test)]mod tests{use super::*;
#[test]fn canonical(){assert!(frozen(FROZEN));assert!(validate(&expected()))}
#[test]fn prefixes(){for i in 0..FROZEN.len(){assert!(!frozen(&FROZEN[..i]))}}
#[test]fn bits(){let mut b=FROZEN.to_vec();for i in 0..b.len(){for bit in 0..8{b[i]^=1<<bit;assert!(!frozen(&b));b[i]^=1<<bit;}}}
#[test]fn chain(){let r=expected();assert!(!validate(&r[..1]));assert!(!validate(&[]));assert!(!validate(&[r[1].clone(),r[0].clone()]));assert!(!validate(&[r[0].clone(),r[0].clone()]));let bad=row(2,"DB50-RETENTION",&h(FROZEN),&"0".repeat(64));assert!(!validate(&[r[0].clone(),bad]));}
#[test]fn chain_bits(){let r=expected();for i in 0..2{let mut b=r[i].as_bytes().to_vec();for j in 0..b.len(){for bit in 0..8{b[j]^=1<<bit;if let Ok(s)=String::from_utf8(b.clone()){let mut m=r.clone();m[i]=s;assert!(!validate(&m))}b[j]^=1<<bit;}}}}
}
