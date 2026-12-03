use alchemical_216r::*;
use ed25519_dalek::{SigningKey,Signer};
use sha2::{Digest,Sha256};
use std::{fs,collections::BTreeMap};
#[test]fn reservation_succession(){
 let w=SigningKey::from_bytes(&[51;32]);let wk=w.verifying_key().to_bytes();let trust=witness_pin(wk);
 let c=SigningKey::from_bytes(&[61;32]);let ck=c.verifying_key().to_bytes();let ct=checkpoint_trust(ck);
 let base=std::env::temp_dir().join(format!("neon216-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir(&base).unwrap();
 let root=base.join("reservations");let consumed=base.join("consumed");let archive=base.join("checkpoints");for d in [&root,&consumed,&archive]{fs::create_dir(d).unwrap()}
 let initial=observe_consumption(&consumed,wk,&trust).unwrap();let mut aa=vec![initial.clone()];let mut ps=Vec::new();let mut h=checkpoint_genesis(&trust,&ct).unwrap();
 let mut g=Checkpoint{sequence:0,previous:h.head.clone(),inventory:initial,custodian:ct.clone(),signature:String::new()};g.signature=hex::encode(c.sign(&checkpoint_message(&g)).to_bytes());h=append_checkpoint(&archive,&h,&g,&ps,&aa,wk,ck).unwrap();
 let mut entries=BTreeMap::new();
 for n in 1..=12{
 let mut p=Permit{intent:format!("{:064x}",n),snapshot:format!("{:064x}",n+100),generation:(n-1)/4+1,checkpoint:["INTENT_SYNCED","RECEIPT_SYNCED","ENVELOPE_SYNCED","HISTORY_VERIFIED"][(n-1)%4].into(),challenge:format!("{:064x}",n+200),trust:trust.clone(),signature:String::new()};
 p.signature=hex::encode(w.sign(&permit_message(&p)).to_bytes());let slot=consumption_slot(&trust,&p.challenge);let mb=canonical_permit(&p).unwrap();entries.insert(slot.clone(),hex::encode(Sha256::digest(&mb)));
 let successor=ConsumptionAnchor{trust:trust.clone(),count:n,head:hex::encode(Sha256::digest(serde_json::json!(["ALCHEMICAL-211R:inventory:v1",&trust,&entries]).to_string().as_bytes()))};
 let mut cp=Checkpoint{sequence:n,previous:h.head.clone(),inventory:successor.clone(),custodian:ct.clone(),signature:String::new()};cp.signature=hex::encode(c.sign(&checkpoint_message(&cp)).to_bytes());
 let r=Reservation{before:aa.last().unwrap().clone(),checkpoint_before:h.clone(),permit:p.clone(),checkpoint:cp};let pin=reservation_pin(&r);
 let (a,next)=transact_custody(&root,&consumed,&archive,&r,&pin,wk,ck,&ps,&aa).unwrap();assert_eq!(a,successor);
 let obs=||reconcile_custody(&root,&consumed,&archive,&r,&pin,wk,ck,&ps,&aa).unwrap();
 assert_eq!(obs().class,CustodyClass::Complete);
 let mp=consumed.join(format!("{slot}.consumed.json"));let path=archive.join(format!("{n:08}.checkpoint.json"));let cb=fs::read(&path).unwrap();
 fs::remove_file(&path).unwrap();assert_eq!(obs().class,CustodyClass::ConsumedOnly);
 fs::remove_file(&mp).unwrap();assert_eq!(obs().class,CustodyClass::Reserved);
 fs::write(&path,&cb).unwrap();assert_eq!(obs().class,CustodyClass::CheckpointOnly);
 fs::write(&mp,b"partial").unwrap();assert_eq!(obs().class,CustodyClass::Divergent);
 fs::write(&mp,&mb).unwrap();let o=obs();assert_eq!(o.class,CustodyClass::Complete);assert!(!o.retry_authorized);assert!(!o.mutation_authorized);
 assert!(transact_custody(&root,&consumed,&archive,&r,&pin,wk,ck,&ps,&aa).is_err());
 ps.push(p);aa.push(a);h=next;assert_eq!(verify_checkpoint_history(&archive,&h,&ps,&aa,wk,ck),Ok(()));
 }
 fs::remove_dir_all(base).unwrap();
}
