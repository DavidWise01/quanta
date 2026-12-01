use alchemical_125r::{extension,Anchor};
use serde::Deserialize;
use serde_json::{json,Value};
#[derive(Deserialize)]
struct Fixture{synthetic:bool,journal:String,spki_hex:String,cases:Vec<Case>}
#[derive(Deserialize)]
struct Case{name:String,snapshot_hex:String,anchor:Anchor,minimum:u64,js_status:String,js_detail:Value}
#[test]
fn differential_observation(){
 let f:Fixture=serde_json::from_slice(&std::fs::read(std::env::var("NEON_DIFFERENTIAL").expect("fixture path")).unwrap()).unwrap();
 assert!(f.synthetic);assert_eq!(f.cases.len(),13);
 let spki=hex::decode(f.spki_hex).unwrap();
 let mut differences=0;
 for c in f.cases{
 let bytes=hex::decode(c.snapshot_hex).unwrap();
 let (status,detail)=match extension(&bytes,&c.anchor,&spki,&f.journal,c.minimum){
 Ok(m)=>(if m.extension==0{"CHECKPOINT_MATCH_CUSTODY_UNVERIFIED"}else{"EXTENSION_MATCH_CUSTODY_UNVERIFIED"},json!({"records":m.records,"head":m.head,"extension":m.extension,"snapshot_sha256":m.snapshot_sha256})),
 Err(e)=>(e,Value::Null)};
 let equal=status==c.js_status&&detail==c.js_detail;
 if !equal{differences+=1;}
 if c.name=="canonical"{assert!(equal);assert_eq!(status,"CHECKPOINT_MATCH_CUSTODY_UNVERIFIED");}
 println!("{}",json!({"case":c.name,"js":c.js_status,"rust":status,"equal":equal,"authority":"HOLD"}));
 }
 println!("{}",json!({"cases":13,"differences":differences,"authority":"HOLD"}));
 // Observation, not a parity gate: differences are retained rather than hidden.
}
