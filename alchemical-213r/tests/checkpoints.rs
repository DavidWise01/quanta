use alchemical_213r::*;
use ed25519_dalek::{SigningKey,Signer};
use std::fs;
#[test]fn thirteen_checkpoints(){
 let witness=SigningKey::from_bytes(&[51;32]);let wk=witness.verifying_key().to_bytes();let trust=witness_pin(wk);
 let custodian=SigningKey::from_bytes(&[61;32]);let ck=custodian.verifying_key().to_bytes();let ct=checkpoint_trust(ck);
 let base=std::env::temp_dir().join(format!("neon213-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir(&base).unwrap();let root=base.join("consumed");let archive=base.join("checkpoints");fs::create_dir(&root).unwrap();fs::create_dir(&archive).unwrap();
 let mut anchors=vec![observe_consumption(&root,wk,&trust).unwrap()];let mut permits=Vec::new();let mut head=checkpoint_genesis(&trust,&ct).unwrap();let mut heads=vec![head.clone()];let mut records=Vec::new();
 for n in 0..=12{
 if n>0{let mut p=Permit{intent:format!("{:064x}",n),snapshot:format!("{:064x}",n+100),generation:(n-1)/4+1,checkpoint:["INTENT_SYNCED","RECEIPT_SYNCED","ENVELOPE_SYNCED","HISTORY_VERIFIED"][(n-1)%4].into(),challenge:format!("{:064x}",n+200),trust:trust.clone(),signature:String::new()};p.signature=hex::encode(witness.sign(&permit_message(&p)).to_bytes());anchors.push(consume_anchored(&root,anchors.last().unwrap(),&p,wk,&p.intent,&p.snapshot,p.generation,&p.checkpoint,&p.challenge).unwrap());permits.push(p);}
 let mut c=Checkpoint{sequence:n,previous:head.head.clone(),inventory:anchors.last().unwrap().clone(),custodian:ct.clone(),signature:String::new()};c.signature=hex::encode(custodian.sign(&checkpoint_message(&c)).to_bytes());
 head=append_checkpoint(&archive,&head,&c,&permits,&anchors,wk,ck).unwrap();heads.push(head.clone());records.push(c);
 assert_eq!(verify_checkpoint_history(&archive,&head,&permits,&anchors,wk,ck),Ok(()));
 for (i,c) in records.iter().enumerate(){assert_eq!(fs::read(archive.join(format!("{i:08}.checkpoint.json"))).unwrap(),checkpoint_wire(c).unwrap())}
 }
 assert_eq!(head.count,13);
 let path=archive.join("00000003.checkpoint.json");let original=fs::read(&path).unwrap();
 fs::remove_file(&path).unwrap();assert_eq!(verify_checkpoint_history(&archive,&head,&permits,&anchors,wk,ck),Err("CHECKPOINT_MISSING"));fs::write(&path,&original).unwrap();
 let mut changed=records[3].clone();changed.previous="0".repeat(64);changed.signature=hex::encode(custodian.sign(&checkpoint_message(&changed)).to_bytes());fs::write(&path,checkpoint_wire(&changed).unwrap()).unwrap();assert_eq!(verify_checkpoint_history(&archive,&head,&permits,&anchors,wk,ck),Err("CHECKPOINT_PREDECESSOR"));fs::write(&path,&original).unwrap();
 let mut changed=records[3].clone();changed.signature="0".repeat(128);fs::write(&path,checkpoint_wire(&changed).unwrap()).unwrap();assert_eq!(verify_checkpoint_history(&archive,&head,&permits,&anchors,wk,ck),Err("CHECKPOINT_SIGNATURE"));fs::write(&path,&original).unwrap();
 assert_eq!(verify_checkpoint_history(&archive,&heads[12],&permits,&anchors,wk,ck),Err("CHECKPOINT_HEAD_MISMATCH"));
 assert_eq!(verify_checkpoint_history(&archive,&head,&permits,&anchors,wk,wk),Err("KEY_SEPARATION"));
 let mut replaced=anchors.clone();replaced[3].head="f".repeat(64);assert_eq!(verify_checkpoint_history(&archive,&head,&permits,&replaced,wk,ck),Err("PREFIX_ANCHOR"));
 assert_eq!(verify_checkpoint_history(&archive,&head,&permits,&anchors,wk,ck),Ok(()));fs::remove_dir_all(base).unwrap();
}
