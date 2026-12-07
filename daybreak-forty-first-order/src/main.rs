use primitive_types::U256;
use serde::{Serialize,Deserialize};
use sha2::{Digest,Sha256};
const CAP:usize=1024;
fn limit()->U256{U256::from_dec_str("48519278097689642681155855396759336072749841943521979872827").unwrap()}
#[derive(Clone,Serialize,Deserialize)]struct Receipt{ordinal:usize,id:String,be:String,phase:u8,#[serde(with="canonical_path")]path:[u8;41],state:i8,prev:String,hash:String}
#[derive(Clone,Serialize,Deserialize)]struct Snapshot{records:Vec<Receipt>,count:usize,head:String}
fn observe(mut id:U256,t:u8)->Option<([u8;41],i8)>{if id>=limit()||t>2{return None}let mut p=[0;41];let mut s=t as u32;for j in (0..41).rev(){let q=(id%U256::from(27)).low_u32();id/=U256::from(27);p[j]=q as u8;s+=q%3+q/3%3+q/9;}Some((p,(s%3)as i8-1))}
fn be(id:U256)->String{let mut b=[0;32];id.to_big_endian(&mut b);b.iter().map(|x|format!("{:02x}",x)).collect()}
fn payload(r:&Receipt)->String{let p=r.path.iter().map(|x|format!("{:02}",x)).collect::<Vec<_>>().join(",");format!("DB49|{}|{}|{}|{}|{}|{}|{}",r.ordinal,r.id,r.be,r.phase,p,r.state,r.prev)}
fn digest(r:&Receipt)->String{format!("{:x}",Sha256::digest(payload(r).as_bytes()))}
fn verify(s:&Snapshot)->bool{if s.records.len()>CAP||s.count!=s.records.len(){return false}let mut prev="0".repeat(64);for(i,r)in s.records.iter().enumerate(){let Ok(id)=U256::from_dec_str(&r.id)else{return false};if id.to_string()!=r.id||be(id)!=r.be||r.ordinal!=i+1||r.prev!=prev||observe(id,r.phase)!=Some((r.path,r.state))||digest(r)!=r.hash{return false}prev=r.hash.clone()}prev==s.head}
fn main(){let s=Snapshot{records:vec![],count:0,head:"0".repeat(64)};println!("{}",verify(&s));}
#[test]fn reference(){let s:Snapshot=serde_json::from_str(include_str!("../parity.json")).unwrap();assert_eq!(s.count,9);assert!(verify(&s));for i in 0..s.count{for f in 0..8{let mut m=s.clone();let r=&mut m.records[i];match f{0=>r.ordinal+=1,1=>r.id=format!("0{}",r.id),2=>r.be=if r.be.starts_with("f"){format!("0{}",&r.be[1..])}else{format!("f{}",&r.be[1..])},3=>r.phase=(r.phase+1)%3,4=>r.path[0]=(r.path[0]+1)%27,5=>r.state=9,6=>r.prev="f".repeat(64),_=>r.hash="f".repeat(64)}assert!(!verify(&m));}let mut m=s.clone();m.records[i].be=m.records[(i+1)%9].be.clone();m.records[i].hash=digest(&m.records[i]);assert!(!verify(&m));}}
#[test]fn binary_boundaries(){let b=U256::one()<<128;for id in [b-U256::one(),b,b+U256::one(),limit()-U256::one()]{let(p,_)=observe(id,0).unwrap();assert_eq!(p.iter().fold(U256::zero(),|a,&q|a*U256::from(27)+U256::from(q)),id);assert_eq!(U256::from_dec_str(&id.to_string()).unwrap(),id);}assert!(observe(limit(),0).is_none());assert!(U256::from_dec_str("115792089237316195423570985008687907853269984665640564039457584007913129639936").is_err());}

mod canonical_path {
 use serde::{Serializer,Deserializer,Serialize,Deserialize,de::Error};
 pub fn serialize<S:Serializer>(p:&[u8;41],s:S)->Result<S::Ok,S::Error>{
  if p.iter().any(|&q|q>=27){return Err(serde::ser::Error::custom("invalid base-27 digit"))}
  p.as_slice().serialize(s)
 }
 pub fn deserialize<'de,D:Deserializer<'de>>(d:D)->Result<[u8;41],D::Error>{
  let p=Vec::<u8>::deserialize(d)?;
  if p.len()!=41||p.iter().any(|&q|q>=27){return Err(D::Error::custom("invalid canonical path"))}
  p.try_into().map_err(|_|D::Error::custom("invalid path length"))
 }
}
#[test]fn path_adapter(){
 let s:Snapshot=serde_json::from_str(include_str!("../parity.json")).unwrap();
 let raw=serde_json::to_value(&s).unwrap();
 assert!(verify(&serde_json::from_value(raw.clone()).unwrap()));
 for i in 0..9{
  for len in [0,40,42]{let mut m=raw.clone();m["records"][i]["path"]=serde_json::json!(vec![0u8;len]);assert!(serde_json::from_value::<Snapshot>(m).is_err());}
  for digit in [27,255,256,-1]{let mut m=raw.clone();m["records"][i]["path"][0]=serde_json::json!(digit);assert!(serde_json::from_value::<Snapshot>(m).is_err());}
  let mut bad=s.clone();bad.records[i].path[0]=27;assert!(serde_json::to_string(&bad).is_err());
 }
}
