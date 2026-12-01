use alchemical_169r::*;
use alchemical_171r::{plan,commitment,Class};
use alchemical_173r::{append_fixture,inspect,Evidence};
use ed25519_dalek::{SigningKey,Signer};
use std::{fs,path::Path,process::Command};
fn fixture()->(Entry,[[u8;32];3],String,String,String){
 let sk=[1,2,3].map(|x|SigningKey::from_bytes(&[x;32]));
 let keys=sk.each_ref().map(|k|k.verifying_key().to_bytes());
 let t=trust(keys);let reg="b".repeat(64);let zero="0".repeat(64);let z="a".repeat(64);
 let r=Receipt{schema:"ALCHEMICAL-168R:v1".into(),native_verifier:z.clone(),statistical_verifier:z.clone(),runtime_context:z.clone(),report:"c".repeat(64),baseline:z.clone(),observed:z.clone(),source:z.clone(),workload:z.clone(),anchor:z.clone(),trust:z,samples:288,contrasts:48,status:"RECONSTRUCTED_AND_SIGNATURES_VERIFIED".into(),authority:"HOLD".into(),mutation_authorized:false,independent_custody:"NOT_ESTABLISHED".into()};
 let mut e=Entry{registry:reg.clone(),sequence:1,previous:zero.clone(),sealed:Sealed{seal:seal(&r),receipt:r},witness_trust:t.clone(),signatures:Default::default(),head:String::new()};
 e.signatures=std::array::from_fn(|j|hex::encode(sk[j].sign(&message(&e,ROLES[j])).to_bytes()));e.head=head(&e);
 (e,keys,t,reg,zero)
}
#[test]
fn child(){
 let Ok(root)=std::env::var("NEON173_ROOT")else{return};
 let stop=std::env::var("NEON173_STOP").unwrap();
 let (e,keys,t,reg,zero)=fixture();
 let p=Policy{registry:&reg,keys,external_trust:&t};let a=Anchor{count:0,head:&zero};
 let (i,_)=plan(b"",&p,&a,&zero,&e).unwrap();
 append_fixture(Path::new(&root),&p,&a,&zero,&e,&commitment(&i),&mut |stage|{if stage==stop{std::process::exit(73)}}).unwrap();
 panic!("checkpoint not reached")
}
#[test]
fn process_boundaries(){
 let (e,keys,t,reg,zero)=fixture();
 let p=Policy{registry:&reg,keys,external_trust:&t};let a=Anchor{count:0,head:&zero};
 let (i,row)=plan(b"",&p,&a,&zero,&e).unwrap();let pin=commitment(&i);
 let root=std::env::temp_dir().join(format!("neon173-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
 fs::create_dir(&root).unwrap();
 let stages=["LOCK","INTENT","SIDECARS","PREWRITE","PARTIAL","WRITTEN","SYNCED","REPLAYED","UNLINKED","RELEASED"];
 for (j,stage) in stages.iter().enumerate(){
 let dir=root.join(stage);fs::create_dir(&dir).unwrap();fs::write(dir.join("qualification.jsonl"),b"").unwrap();
 let status=Command::new(std::env::current_exe().unwrap()).args(["--exact","child","--nocapture"]).env("NEON173_ROOT",&dir).env("NEON173_STOP",stage).status().unwrap();
 assert_eq!(status.code(),Some(73));
 let o=inspect(&dir,b"",&p,&a,&zero,&e,&pin).unwrap();
 assert_eq!(o.journal,if j<4{Class::Original}else if j==4{Class::Incomplete{matching_bytes:row.len()/2}}else{Class::Complete});
 assert_eq!(o.intent,if j==0{Evidence::Missing}else{Evidence::Exact});
 assert_eq!(o.append,if j<2{Evidence::Missing}else{Evidence::Exact});
 assert_eq!(o.lock,if j<8{Evidence::Exact}else{Evidence::Missing});
 assert_eq!(o.authority,"HOLD");
 }
 fs::remove_dir_all(root).unwrap();
}
