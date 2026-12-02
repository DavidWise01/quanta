use alchemical_201r::*;
use alchemical_204r::{observe_receipts,persist_generation,verify_generations,verify_order,Generation,Envelope,generation_genesis,generation_trust,generation_message,append_signed,verify_signed_history};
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
 let base=std::env::temp_dir().join(format!("neon204-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
 fs::create_dir(&base).unwrap();let root=base.join("evidence");let custody=base.join("custody");let archive=base.join("archive");
 for d in [&root,&custody,&archive]{fs::create_dir(d).unwrap();}
 let jp=custody.join("registry.jsonl");fs::write(&jp,b"").unwrap();
 let receipts=base.join("receipts");fs::create_dir(&receipts).unwrap();let mut ra=observe_receipts(&receipts,&registry).unwrap();
 let envelopes=base.join("envelopes");fs::create_dir(&envelopes).unwrap();let signer2=SigningKey::from_bytes(&[41;32]);let k2=signer2.verifying_key().to_bytes();let mut gh=generation_genesis(&registry,&generation_trust(k2)).unwrap();
 let mut a=genesis(&p).unwrap();let mut m=observe_inventory(&custody,&registry).unwrap();let mut z=observe_archive(&archive,&c,&registry).unwrap();
 let row=encode_transition(&t).unwrap();let mut records=Vec::new();let mut publications=Vec::new();
 for (i,n) in [0,row.len()/2,row.len()].into_iter().enumerate(){
 fs::write(root.join("epoch.jsonl"),&row[..n]).unwrap();
 let receipt=observe_epoch_recovery(&root,&identity,keys,&trust,b"",&g,&t,&pin).unwrap();
 let original=fs::read(&jp).unwrap();let mut r=prepare(&p,&original,&a,&format!("{:064x}",i+1),&receipt,&recovery_seal(&receipt),&root,&identity,keys,&trust,b"",&g,&t,&pin).unwrap();
 r.signatures=std::array::from_fn(|j|hex::encode(wk[j].sign(&message(&r,ROLES[j])).to_bytes()));
 let next=consume_conserved(&p,&a,&r,&custody,&m,&root,&identity,keys,&trust,b"",&g,&t,&pin,&c,&archive,&z,&mut |publication|{publications.push(publication.clone());Ok(Acknowledgment{publication:publication.clone(),trust:ct.clone(),signature:hex::encode(signer.sign(&acknowledgment_message(publication,&ct)).to_bytes())})}).unwrap();
 (a,m,z)=next;records.push(r);
 let receipt=issue(&p,&a,&custody,&archive,&c,&m,&z).unwrap();ra=persist_generation(&receipts,&ra,&receipt,&receipt.seal,&p,&a,&custody,&archive,&c,&m,&z).unwrap();
 let mut e=Envelope{registry:registry.clone(),trust:gh.trust.clone(),sequence:gh.count+1,previous:gh.head.clone(),receipt:Generation{count:receipt.observation.count,seal:receipt.seal.clone()},signature:String::new()};e.signature=hex::encode(signer2.sign(&generation_message(&e)).to_bytes());
 gh=append_signed(&envelopes,&gh,&e,k2,&receipts,&ra,&p,&a,&custody,&archive,&c,&m,&z).unwrap();
 assert_eq!(verify_signed_history(&envelopes,&gh,k2,&receipts,&ra,&p,&a,&custody,&archive,&c,&m,&z),Ok(()));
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
 let history=verify_generations(&receipts,&ra,&p,&a,&custody,&archive,&c,&m,&z).unwrap();assert_eq!(history.iter().map(|g|g.count).collect::<Vec<_>>(),vec![1,2,3]);
 let mut reversed=history.clone();reversed.reverse();assert_eq!(verify_order(&reversed),Err("GENERATION_ORDER"));
 assert_eq!(gh.count,3);
 let ep=envelopes.join("00000002.generation.json");let eb=fs::read(&ep).unwrap();let mut e:Envelope=serde_json::from_slice(&eb).unwrap();e.previous="0".repeat(64);e.signature=hex::encode(signer2.sign(&generation_message(&e)).to_bytes());let mut ew=serde_json::to_vec(&e).unwrap();ew.push(10);fs::write(&ep,ew).unwrap();
 assert_eq!(verify_signed_history(&envelopes,&gh,k2,&receipts,&ra,&p,&a,&custody,&archive,&c,&m,&z),Err("PREDECESSOR_MISMATCH"));fs::write(&ep,&eb).unwrap();
 assert_eq!(verify_signed_history(&envelopes,&gh,k2,&receipts,&ra,&p,&a,&custody,&archive,&c,&m,&z),Ok(()));
 let first=receipts.join(format!("{}.receipt.json",history[0].seal));let bytes=fs::read(&first).unwrap();let mut bad:SealedCorrespondence=serde_json::from_slice(&bytes).unwrap();bad.observation.registry.head="0".repeat(64);bad.seal=seal(&bad.observation);let mut wire=serde_json::to_vec(&bad).unwrap();wire.push(10);fs::remove_file(&first).unwrap();fs::write(receipts.join(format!("{}.receipt.json",bad.seal)),wire).unwrap();
 let repin=observe_receipts(&receipts,&registry).unwrap();assert_eq!(verify_generations(&receipts,&repin,&p,&a,&custody,&archive,&c,&m,&z),Err("GENERATION_PREFIX_MISMATCH"));
 fs::remove_dir_all(base).unwrap();
}
