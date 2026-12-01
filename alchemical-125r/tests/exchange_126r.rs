use alchemical_125r::{extension,Anchor};
use serde::Deserialize;
use serde_json::{json,Value};
#[derive(Deserialize)]
struct Fixture{synthetic:bool,journal:String,spki_hex:String,cases:Vec<Case>}
#[derive(Deserialize)]
struct Case{name:String,snapshot_hex:String,anchor:Anchor,minimum:u64,expected:Value}
#[test]
fn shared_signed_fixtures(){
 let path=std::env::var("NEON_FIXTURES").expect("NEON_FIXTURES required");
 let f:Fixture=serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
 assert!(f.synthetic);assert_eq!(f.cases.len(),9);
 let spki=hex::decode(f.spki_hex).unwrap();
 for c in f.cases{
 let b=hex::decode(c.snapshot_hex).unwrap();
 let actual=match extension(&b,&c.anchor,&spki,&f.journal,c.minimum){
 Ok(m)=>json!({"status":if m.extension==0{"CHECKPOINT_MATCH_CUSTODY_UNVERIFIED"}else{"EXTENSION_MATCH_CUSTODY_UNVERIFIED"},"detail":{"records":m.records,"head":m.head,"extension":m.extension,"snapshot_sha256":m.snapshot_sha256}}),
 Err(e)=>json!({"status":e,"detail":null})};
 assert_eq!(actual,c.expected,"{}",c.name);
 }
}
