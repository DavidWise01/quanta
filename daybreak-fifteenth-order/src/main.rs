use sha2::{Digest,Sha256};
use serde::{Serialize,Deserialize};
const N:u128=2954312706550833698643;const CAP:usize=1024;
#[derive(Serialize,Deserialize,Clone,Debug,PartialEq,Eq)]struct Receipt{ordinal:usize,id:String,phase:u8,path:[u8;15],state:i8,prev:String,hash:String}
#[derive(Serialize,Deserialize,Clone)]struct Snapshot{records:Vec<Receipt>,count:usize,head:String}
fn observe(mut id:u128,t:u8)->Option<([u8;15],i8)>{if id>=N||t>2{return None}let mut p=[0;15];let mut s=t as u128;for j in (0..15).rev(){let q=id%27;id/=27;p[j]=q as u8;s+=q%3+q/3%3+q/9;}Some((p,(s%3)as i8-1))}
fn digest(r:&Receipt)->String{let p=r.path.iter().map(|x|format!("{:02}",x)).collect::<Vec<_>>().join(",");format!("{:x}",Sha256::digest(format!("DB23|{}|{}|{}|{}|{}|{}",r.ordinal,r.id,r.phase,p,r.state,r.prev).as_bytes()))}
fn verify(s:&Snapshot)->bool{if s.records.len()>CAP||s.count!=s.records.len(){return false}let mut prev="0".repeat(64);for(i,r)in s.records.iter().enumerate(){let Ok(id)=r.id.parse::<u128>()else{return false};if id.to_string()!=r.id||r.ordinal!=i+1||r.prev!=prev||observe(id,r.phase)!=Some((r.path,r.state))||digest(r)!=r.hash{return false}prev=r.hash.clone()}prev==s.head}
fn main(){let s=Snapshot{records:vec![],count:0,head:"0".repeat(64)};println!("{}",verify(&s));}
#[test]fn recovery(){let mut s=Snapshot{records:vec![],count:0,head:"0".repeat(64)};for i in 0..CAP{let(p,v)=observe(i as u128,0).unwrap();let mut r=Receipt{ordinal:i+1,id:i.to_string(),phase:0,path:p,state:v,prev:s.head.clone(),hash:String::new()};r.hash=digest(&r);s.head=r.hash.clone();s.records.push(r);s.count+=1;}let raw=serde_json::to_string(&s).unwrap();let mut recovered:Snapshot=serde_json::from_str(&raw).unwrap();assert!(verify(&recovered));recovered.records.pop();assert!(!verify(&recovered));}

#[test]fn extended(){for id in [0,1,9007199254740991,9007199254740992,9007199254740993,N-2,N-1]{let(p,_)=observe(id,0).unwrap();assert_eq!(p.iter().fold(0u128,|a,&b|a*27+b as u128),id);assert_eq!(id.to_string().parse::<u128>().unwrap(),id);}assert!(observe(N,0).is_none());}

#[test]fn beyond_u64(){for id in [(1u128<<64)-1,1u128<<64,(1u128<<64)+1,N-1]{let(p,_)=observe(id,0).unwrap();assert_eq!(p.iter().fold(0u128,|a,&b|a*27+b as u128),id);assert_eq!(id.to_string().parse::<u128>().unwrap(),id);}}

#[test]fn canonical_parity(){let raw=std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"),"/parity.json")).unwrap();let s:Snapshot=serde_json::from_str(&raw).unwrap();assert_eq!(s.count,9);assert!(verify(&s));}
