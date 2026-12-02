use alchemical_201r::*;
use alchemical_187r::{Transition,genesis_anchor,scheduler_trust,epoch_message,encode_transition,observe_epoch_recovery,recovery_seal,WITNESSES};
use ed25519_dalek::{SigningKey,Signer};
use std::fs;
#[test]fn nonempty_chain(){
 let sk=[11,12,13].map(|x|SigningKey::from_bytes(&[x;32]));let keys=sk.each_ref().map(|k|k.verifying_key().to_bytes());
 let identity="a".repeat(64);let trust=scheduler_trust(&identity,keys);let g=genesis_anchor(&identity,keys,&trust).unwrap();
 let mut t=Transition{scheduler:identity.clone(),trust:trust.clone(),previous:g.head.clone(),from:0,to:90,signatures:Default::default()};
 t.signatures=std::array::from_fn(|j|hex::encode(sk[j].sign(&epoch_message(&t,WITNESSES[j])).to_bytes()));
 alchemical_187r::restore_scheduler(&identity,keys,&trust,b"",&g).unwrap();
 let pin=alchemical_187r::intent_pin(&alchemical_187r::plan_epoch(&t).unwrap());
 let registry="b".repeat(64);let wk=[21,22,23].map(|x|SigningKey::from_bytes(&[x;32]));let wkeys=wk.each_ref().map(|k|k.verifying_key().to_bytes());
 let p=WitnessPolicy::new(&registry,wkeys,&trust_pin(&registry,wkeys)).unwrap();
 let signer=SigningKey::from_bytes(&[31;32]);let key=signer.verifying_key().to_bytes();let ct=custodian_pin(key);let c=Custodian::new(key,&ct).unwrap();
 let base=std::env::temp_dir().join(format!("neon201-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
 fs::create_dir(&base).unwrap();let root=base.join("evidence");let custody=base.join("custody");let archive=base.join("archive");
 for d in [&root,&custody,&archive]{fs::create_dir(d).unwrap();}
 let jp=custody.join("registry.jsonl");fs::write(&jp,b"").unwrap();
 let mut a=genesis(&p).unwrap();let mut m=observe_inventory(&custody,&registry).unwrap();let mut z=observe_archive(&archive,&c,&registry).unwrap();
 let row=encode_transition(&t).unwrap();let mut records=Vec::new();let mut publications=Vec::new();
 for (i,n) in [0,row.len()/2,row.len()].into_iter().enumerate(){
 fs::write(root.join("epoch.jsonl"),&row[..n]).unwrap();
 let receipt=observe_epoch_recovery(&root,&identity,keys,&trust,b"",&g,&t,&pin).unwrap();
 let original=fs::read(&jp).unwrap();let mut r=prepare(&p,&original,&a,&format!("{:064x}",i+1),&receipt,&recovery_seal(&receipt),&root,&identity,keys,&trust,b"",&g,&t,&pin).unwrap();
 r.signatures=std::array::from_fn(|j|hex::encode(wk[j].sign(&message(&r,ROLES[j])).to_bytes()));
 let next=consume_conserved(&p,&a,&r,&custody,&m,&root,&identity,keys,&trust,b"",&g,&t,&pin,&c,&archive,&z,&mut |publication|{publications.push(publication.clone());Ok(Acknowledgment{publication:publication.clone(),trust:ct.clone(),signature:hex::encode(signer.sign(&acknowledgment_message(publication,&ct)).to_bytes())})}).unwrap();
 (a,m,z)=next;records.push(r);
 assert_eq!(verify_correspondence(&p,&a,&custody,&archive,&c,&m,&z).unwrap().count,i+1);
 assert!(fs::read(&jp).unwrap().starts_with(&original));
 }
 let mp=custody.join(format!("{}.consumed",records[0].nonce));let original=fs::read(&mp).unwrap();
 let mut marker:Marker=serde_json::from_slice(&original).unwrap();marker.challenge=records[1].challenge.clone();let mut wire=serde_json::to_vec(&marker).unwrap();wire.push(10);fs::write(&mp,wire).unwrap();
 let repin=observe_inventory(&custody,&registry).unwrap();
 assert_eq!(verify_correspondence(&p,&a,&custody,&archive,&c,&repin,&z),Err("MARKER_CORRESPONDENCE"));fs::write(&mp,original).unwrap();
 let ap=archive.join(format!("{}.ack.json",publication_slot(&publications[0]).unwrap()));let original=fs::read(&ap).unwrap();
 let mut publication=publications[0].clone();publication.inventory_after=publications[1].inventory_after.clone();
 let bad=Acknowledgment{publication:publication.clone(),trust:ct.clone(),signature:hex::encode(signer.sign(&acknowledgment_message(&publication,&ct)).to_bytes())};
 let mut wire=serde_json::to_vec(&bad).unwrap();wire.push(10);fs::write(&ap,wire).unwrap();
 let repin=observe_archive(&archive,&c,&registry).unwrap();
 assert_eq!(verify_correspondence(&p,&a,&custody,&archive,&c,&m,&repin),Err("ACK_PUBLICATION_MISMATCH"));fs::write(&ap,original).unwrap();
 assert_eq!(verify_correspondence(&p,&a,&custody,&archive,&c,&m,&z).unwrap().count,3);
 let receipts=base.join("receipts");fs::create_dir(&receipts).unwrap();
 let r=issue(&p,&a,&custody,&archive,&c,&m,&z).unwrap();let seal=r.seal.clone();
 persist(&receipts,&r,&seal,&p,&a,&custody,&archive,&c,&m,&z).unwrap();
 let restarted=Custodian::new(key,&ct).unwrap();let p2=WitnessPolicy::new(&registry,wkeys,&trust_pin(&registry,wkeys)).unwrap();
 assert_eq!(reconstruct(&receipts,&seal,&p2,&a,&custody,&archive,&restarted,&m,&z),Ok(r.clone()));
 assert_eq!(persist(&receipts,&r,&seal,&p2,&a,&custody,&archive,&restarted,&m,&z),Err("RECEIPT_REPLAY"));
 let rp=receipts.join(format!("{seal}.receipt.json"));let bytes=fs::read(&rp).unwrap();
 fs::write(&rp,&bytes[..bytes.len()/2]).unwrap();
 assert_eq!(reconstruct(&receipts,&seal,&p2,&a,&custody,&archive,&restarted,&m,&z),Err("RECEIPT_INVALID"));
 assert_eq!(persist(&receipts,&r,&seal,&p2,&a,&custody,&archive,&restarted,&m,&z),Err("RECEIPT_REPLAY"));
 assert_eq!(fs::read(&rp).unwrap(),bytes[..bytes.len()/2]);
 fs::remove_dir_all(base).unwrap();
}
