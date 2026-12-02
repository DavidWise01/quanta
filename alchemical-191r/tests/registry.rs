use alchemical_191r::*;
use alchemical_187r::{Transition,genesis_anchor,scheduler_trust,epoch_message,observe_epoch_recovery,recovery_seal,WITNESSES};
use ed25519_dalek::{SigningKey,Signer};
use std::{fs,path::Path,process::Command};
fn attempt(base:&Path)->Result<Anchor,&'static str>{
 let sk=[11,12,13].map(|x|SigningKey::from_bytes(&[x;32]));
 let keys=sk.each_ref().map(|k|k.verifying_key().to_bytes());
 let identity="a".repeat(64);let trust=scheduler_trust(&identity,keys);
 let g=genesis_anchor(&identity,keys,&trust).unwrap();
 let mut t=Transition{scheduler:identity.clone(),trust:trust.clone(),previous:g.head.clone(),from:0,to:90,signatures:Default::default()};
 t.signatures=std::array::from_fn(|j|hex::encode(sk[j].sign(&epoch_message(&t,WITNESSES[j])).to_bytes()));
 alchemical_187r::restore_scheduler(&identity,keys,&trust,b"",&g).unwrap();
 let pin=alchemical_187r::intent_pin(&alchemical_187r::plan_epoch(&t).unwrap());
 let root=base.join("evidence");let custody=base.join("custody");
 let registry="b".repeat(64);let wk=[21,22,23].map(|x|SigningKey::from_bytes(&[x;32]));let wkeys=wk.each_ref().map(|k|k.verifying_key().to_bytes());let wt=trust_pin(&registry,wkeys);
 let p=WitnessPolicy::new(&registry,wkeys,&wt).unwrap();let a=genesis(&p).unwrap();
 let r=observe_epoch_recovery(&root,&identity,keys,&trust,b"",&g,&t,&pin).unwrap();
 let mut proposal=prepare(&p,b"",&a,&"1".repeat(64),&r,&recovery_seal(&r),&root,&identity,keys,&trust,b"",&g,&t,&pin).unwrap();
 proposal.signatures=std::array::from_fn(|j|hex::encode(wk[j].sign(&message(&proposal,ROLES[j])).to_bytes()));
 consume_persistent(&p,&a,&proposal,&custody,&root,&identity,keys,&trust,b"",&g,&t,&pin)
}
#[test]fn child(){
 let Ok(base)=std::env::var("NEON191_ROOT")else{return};
 let result=attempt(Path::new(&base));
 let outcome=match result{Ok(_)=>"ACCEPT",Err(e)=>e};
 fs::write(Path::new(&base).join(std::env::var("NEON191_RESULT").unwrap()),outcome).unwrap();
}
#[test]fn cross_process(){
 let base=std::env::temp_dir().join(format!("neon191-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
 fs::create_dir(&base).unwrap();fs::create_dir(base.join("evidence")).unwrap();fs::create_dir(base.join("custody")).unwrap();
 fs::write(base.join("evidence/epoch.jsonl"),b"").unwrap();let journal=base.join("custody/registry.jsonl");fs::write(&journal,b"").unwrap();
 let spawn=|name:&str|Command::new(std::env::current_exe().unwrap()).args(["--exact","child","--nocapture"]).env("NEON191_ROOT",&base).env("NEON191_RESULT",name).spawn().unwrap();
 let mut a=spawn("a");let mut b=spawn("b");assert!(a.wait().unwrap().success());assert!(b.wait().unwrap().success());
 let results=[fs::read_to_string(base.join("a")).unwrap(),fs::read_to_string(base.join("b")).unwrap()];
 assert_eq!(results.iter().filter(|s|s.as_str()=="ACCEPT").count(),1);
 assert!(results.iter().all(|s|matches!(s.as_str(),"ACCEPT"|"PERSISTENT_REPLAY"|"LOCK_HOLD"|"ANCHOR_MISMATCH"|"STARTING_INVENTORY_CHANGED")));
 let bytes=fs::read(&journal).unwrap();assert_eq!(bytes.iter().filter(|b|**b==10).count(),1);
 let marker=base.join("custody").join(format!("{}.consumed","1".repeat(64)));assert!(marker.exists());let retained=fs::read(&marker).unwrap();
 // Deliberate fixture rollback, never production repair.
 fs::write(&journal,b"").unwrap();let mut c=spawn("c");assert!(c.wait().unwrap().success());
 assert_eq!(fs::read_to_string(base.join("c")).unwrap(),"PERSISTENT_REPLAY");
 assert_eq!(fs::read(&marker).unwrap(),retained);assert!(fs::read(&journal).unwrap().is_empty());fs::remove_dir_all(base).unwrap();
}
