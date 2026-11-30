use neon_reconcile::canonical_hash;
use serde::Deserialize;
#[derive(Deserialize)]
struct Vector {sequence:usize,previous:String,hash:String}
#[test]
fn frozen_vectors(){
 let path=concat!(env!("CARGO_MANIFEST_DIR"),"/../alchemical-088r/vectors.json");
 let rows:Vec<Vector>=serde_json::from_str(&std::fs::read_to_string(path).expect("freeze required")).unwrap();
 assert_eq!(rows.len(),1024);
 let mut prev="0".repeat(64);
 for (i,r) in rows.iter().enumerate(){
 assert_eq!(r.sequence,i+1);
 assert_eq!(r.previous,prev);
 assert_eq!(canonical_hash(r.sequence,&prev),r.hash);
 prev=r.hash.clone();
 }
}
