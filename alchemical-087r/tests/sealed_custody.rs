// ALCHEMICAL-089R: fixed reference, read-only qualification. .dlw
use neon_reconcile::canonical_hash;
use sha2::{Digest,Sha256};
use serde::Deserialize;
const SEAL:&str="f374158028fe6c85ac06f5fabde065b6ff494beef9fc9c1f8cb0ec6f63cd08bb";
const HEAD:&str="b06dc1f917879d5200dc65de04364ef90da30803513a5a4bb84ac0914ae3ba32";
#[derive(Deserialize)]
struct Vector { sequence:usize, previous:String, hash:String }
fn verify(bytes:&[u8])->Result<(),String>{
 if bytes.len()!=197552 || format!("{:x}",Sha256::digest(bytes))!=SEAL{return Err("artifact seal mismatch".into())}
 let rows:Vec<Vector>=serde_json::from_slice(bytes).map_err(|e|e.to_string())?;
 if rows.len()!=1024{return Err("capacity mismatch".into())}
 let mut prev="0".repeat(64);
 for (i,r) in rows.iter().enumerate(){
  if r.sequence!=i+1||r.previous!=prev||canonical_hash(i+1,&prev)!=r.hash{return Err(format!("divergence at {}",i+1))}
  prev=r.hash.clone();
 }
 if prev!=HEAD{return Err("terminal mismatch".into())}
 Ok(())
}
#[test]
fn sealed_custody(){
 let bytes=std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"),"/../alchemical-088r/vectors.json")).expect("sealed artifact required");
 verify(&bytes).unwrap();
 let mut altered=bytes.clone();altered[0]^=1;
 assert!(verify(&altered).is_err());
 assert!(verify(&bytes[..bytes.len()-1]).is_err());
 let mut extended=bytes.clone();extended.push(10);
 assert!(verify(&extended).is_err());
 println!("1024 canonical digests; fixed artifact seal; HOLD");
}
