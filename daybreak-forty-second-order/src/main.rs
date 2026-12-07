use sha2::{Sha256,Digest};
use serde_json::Value;
const PIN:&str="a8ed72f16235edbe0486ad5250dc7b71612ad10eace5cf8acd2b38a4b3ebc801";
const FROZEN:&str=include_str!("../registry/db49-succession.json");
fn hash(s:&str)->String{format!("{:x}",Sha256::digest(s.as_bytes()))}
fn verify(raw:&[u8])->bool{
 let Ok(v)=serde_json::from_slice::<Value>(raw) else{return false};
 let Some(p)=v["receipt"]["payload"].as_str() else{return false};
 let f:Vec<_>=p.split('|').collect();
 if f.len()!=11 || f[0]!="DB49-SUCCESSION" || f[5]!="DB48-PROOF" || f[6]!="9" || f[8]!="DB49-PROOF" || f[9]!="9" {return false}
 let expected:Value=serde_json::from_str(FROZEN).unwrap();
 v==expected && v["receipt"]["hash"].as_str()==Some(PIN) && hash(p)==PIN
}
fn main(){let p=std::env::args().nth(1).expect("receipt path");assert!(verify(&std::fs::read(p).unwrap()));println!("PASS retained DB49 succession {}",PIN)}
#[cfg(test)]mod tests{use super::*;
#[test]fn canonical(){assert!(verify(FROZEN.as_bytes()))}
#[test]fn prefixes(){for i in 0..FROZEN.len(){assert!(!verify(&FROZEN.as_bytes()[..i]))}}
#[test]fn fields(){let v:Value=serde_json::from_str(FROZEN).unwrap();let p=v["receipt"]["payload"].as_str().unwrap();for i in 0..11{let mut f:Vec<_>=p.split('|').collect();f[i]="substituted";let p=f.join("|");let r=serde_json::json!({"receipt":{"payload":p,"hash":hash(&p)},"rejected":19});assert!(!verify(&serde_json::to_vec(&r).unwrap()))}}
#[test]fn bits(){let mut b=FROZEN.as_bytes().to_vec();for i in 0..b.len(){for bit in 0..8{b[i]^=1<<bit;let accepted=verify(&b);if accepted{assert_eq!(serde_json::from_slice::<Value>(&b).unwrap(),serde_json::from_str::<Value>(FROZEN).unwrap())}else{}b[i]^=1<<bit;}}}
#[test]fn report_count(){let mut v:Value=serde_json::from_str(FROZEN).unwrap();v["rejected"]=18.into();assert!(!verify(&serde_json::to_vec(&v).unwrap()))}
}
