// ALCHEMICAL-167R native detached custody gate. .dlw
use alchemical_166r::{Manifest,verify,hash};
use serde::Deserialize;
use std::io::{Read,Write};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope{manifest:Manifest,keys:[String;3],signatures:[String;3]}
fn read(path:&str,limit:usize)->Result<Vec<u8>,String>{
 let mut b=Vec::new();std::fs::File::open(path).map_err(|e|e.to_string())?.take((limit+1) as u64).read_to_end(&mut b).map_err(|e|e.to_string())?;
 if b.len()>limit{return Err("LIMIT".into())}Ok(b)
}
fn decode<const N:usize>(s:&str)->Result<[u8;N],String>{
 let b=hex::decode(s).map_err(|_|"HEX_INVALID")?;
 if hex::encode(&b)!=s{return Err("HEX_NONCANONICAL".into())}
 b.try_into().map_err(|_|"LENGTH_INVALID".into())
}
fn run()->Result<(),String>{
 let a:Vec<String>=std::env::args().collect();if a.len()!=6{return Err("usage: custody envelope baseline observed anchor trust; report on stdin".into())}
 let e:Envelope=serde_json::from_slice(&read(&a[1],16384)?).map_err(|e|e.to_string())?;
 let mut report=Vec::new();std::io::stdin().take(32*1024*1024+1).read_to_end(&mut report).map_err(|e|e.to_string())?;
 let baseline=read(&a[2],128*1024*1024)?;let observed=read(&a[3],128*1024*1024)?;
 let keys=[decode(&e.keys[0])?,decode(&e.keys[1])?,decode(&e.keys[2])?];
 let sigs=[decode(&e.signatures[0])?,decode(&e.signatures[1])?,decode(&e.signatures[2])?];
 verify(&e.manifest,&report,&baseline,&observed,keys,sigs,&a[4],&a[5]).map_err(str::to_string)?;
 let m=e.manifest;
 let out=serde_json::json!({"status":"SIGNATURES_VERIFIED","report":hash(&report),"baseline":m.baseline,"observed":m.observed,"source":m.source,"workload":m.workload,"anchor":a[4],"trust":a[5],"authority":"HOLD"});
 std::io::stdout().write_all(out.to_string().as_bytes()).map_err(|e|e.to_string())?;Ok(())
}
fn main(){if let Err(e)=run(){eprintln!("REJECT: {e}");std::process::exit(1)}}
