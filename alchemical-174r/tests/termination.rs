use alchemical_169r::*;
use alchemical_171r::{plan,commitment};
use alchemical_173r::append_fixture;
use alchemical_174r::{issue,seal as recovery_seal,verify};
use std::os::unix::process::ExitStatusExt;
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
 let Ok(root)=std::env::var("NEON174_ROOT")else{return};
 let stop=std::env::var("NEON174_STOP").unwrap();
 let (e,keys,t,reg,zero)=fixture();
 let p=Policy{registry:&reg,keys,external_trust:&t};let a=Anchor{count:0,head:&zero};
 let (i,_)=plan(b"",&p,&a,&zero,&e).unwrap();
 append_fixture(Path::new(&root),&p,&a,&zero,&e,&commitment(&i),&mut |stage|{if stage==stop{fs::write(Path::new(&root).join("ready"),stage.as_bytes()).unwrap();loop{std::thread::park()}}}).unwrap();
 panic!("checkpoint not reached")
}
#[test]
fn process_boundaries(){
 let (e,keys,t,reg,zero)=fixture();
 let p=Policy{registry:&reg,keys,external_trust:&t};let a=Anchor{count:0,head:&zero};
 let (i,row)=plan(b"",&p,&a,&zero,&e).unwrap();let pin=commitment(&i);
 let root=std::env::temp_dir().join(format!("neon174-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
 fs::create_dir(&root).unwrap();
 let stages=["LOCK","INTENT","SIDECARS","PREWRITE","PARTIAL","WRITTEN","SYNCED","REPLAYED","UNLINKED","RELEASED"];
 for (j,stage) in stages.iter().enumerate(){
 let dir=root.join(stage);fs::create_dir(&dir).unwrap();fs::write(dir.join("qualification.jsonl"),b"").unwrap();
 let mut child=Command::new(std::env::current_exe().unwrap()).args(["--exact","child","--nocapture"]).env("NEON174_ROOT",&dir).env("NEON174_STOP",stage).spawn().unwrap();
 let deadline=std::time::Instant::now()+std::time::Duration::from_secs(30);
 loop{
 if fs::read(dir.join("ready")).is_ok_and(|b|b==stage.as_bytes()){break}
 if child.try_wait().unwrap().is_some(){panic!("child exited before checkpoint")}
 if std::time::Instant::now()>deadline{let _=child.kill();let _=child.wait();panic!("checkpoint timeout")}
 std::thread::sleep(std::time::Duration::from_millis(5));
 }
 child.kill().unwrap();assert_eq!(child.wait().unwrap().signal(),Some(9));
 let o=issue(&dir,b"",&p,&a,&zero,&e,&pin).unwrap();
 assert_eq!(o.classification,if j<4{"ORIGINAL"}else if j==4{"INCOMPLETE"}else{"COMPLETE"});
 assert_eq!(o.matching_prefix_bytes,Some(if j<4{0}else if j==4{row.len()/2}else{row.len()}));
 assert_eq!(o.intent.status,if j==0{"MISSING"}else{"EXACT"});
 assert_eq!(o.append.status,if j<2{"MISSING"}else{"EXACT"});
 assert_eq!(o.lock.status,if j<8{"EXACT"}else{"MISSING"});
 assert_eq!(o.authority,"HOLD");assert!(!o.mutation_authorized);
 let seal=recovery_seal(&o);
 verify(&o,&seal,&dir,b"",&p,&a,&zero,&e,&pin).unwrap();
 let mut forged=o.clone();forged.mutation_authorized=true;
 assert_eq!(verify(&forged,&seal,&dir,b"",&p,&a,&zero,&e,&pin),Err("RECEIPT_PIN_MISMATCH"));
 assert_eq!(verify(&forged,&recovery_seal(&forged),&dir,b"",&p,&a,&zero,&e,&pin),Err("OBSERVATION_MISMATCH"));
 }
 fs::remove_dir_all(root).unwrap();
}
