use alchemical_212r::*;
use ed25519_dalek::{SigningKey,Signer};
use std::{fs,collections::BTreeMap};
#[test]fn twelve_consumptions(){
 let signer=SigningKey::from_bytes(&[51;32]);let key=signer.verifying_key().to_bytes();let trust=witness_pin(key);
 let root=std::env::temp_dir().join(format!("neon212-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir(&root).unwrap();
 let mut anchors=vec![observe_consumption(&root,key,&trust).unwrap()];let mut permits=Vec::new();let mut retained=BTreeMap::new();
 let stages=["INTENT_SYNCED","RECEIPT_SYNCED","ENVELOPE_SYNCED","HISTORY_VERIFIED"];
 for n in 0..12{
 let mut p=Permit{intent:format!("{:064x}",n+1),snapshot:format!("{:064x}",n+101),generation:n/4+1,checkpoint:stages[n%4].into(),challenge:format!("{:064x}",n+201),trust:trust.clone(),signature:String::new()};
 p.signature=hex::encode(signer.sign(&permit_message(&p)).to_bytes());
 let before=anchors.last().unwrap().clone();
 let next=consume_anchored(&root,&before,&p,key,&p.intent,&p.snapshot,p.generation,&p.checkpoint,&p.challenge).unwrap();
 let path=root.join(format!("{}.consumed.json",consumption_slot(&trust,&p.challenge)));let bytes=canonical_permit(&p).unwrap();
 retained.insert(path.clone(),bytes.clone());for (f,b) in &retained{assert_eq!(fs::read(f).unwrap(),*b)}
 permits.push(p.clone());anchors.push(next.clone());assert_eq!(next.count,n+1);assert_eq!(verify_prefixes(&permits,&anchors,key,&trust),Ok(()));assert_eq!(verify_consumption(&root,key,&next),Ok(()));
 // Challenge an actual prior marker whenever one exists, not only the newest.
 let first=&permits[0];let victim=root.join(format!("{}.consumed.json",consumption_slot(&trust,&first.challenge)));let original=fs::read(&victim).unwrap();
 fs::remove_file(&victim).unwrap();
 assert_eq!(consume_anchored(&root,&next,first,key,&first.intent,&first.snapshot,first.generation,&first.checkpoint,&first.challenge),Err("INVENTORY_ANCHOR_MISMATCH"));assert!(!victim.exists());
 fs::write(&victim,&original).unwrap();
 let mut alternate=first.clone();alternate.snapshot="f".repeat(64);alternate.signature=hex::encode(signer.sign(&permit_message(&alternate)).to_bytes());fs::write(&victim,canonical_permit(&alternate).unwrap()).unwrap();
 assert_eq!(verify_consumption(&root,key,&next),Err("INVENTORY_ANCHOR_MISMATCH"));fs::write(&victim,&original).unwrap();
 assert_eq!(verify_consumption(&root,key,&before),Err("INVENTORY_ANCHOR_MISMATCH"));
 assert_eq!(consume_anchored(&root,&next,&p,key,&p.intent,&p.snapshot,p.generation,&p.checkpoint,&p.challenge),Err("PERMIT_REPLAY"));
 assert_eq!(verify_consumption(&root,key,&next),Ok(()));
 for (f,b) in &retained{assert_eq!(fs::read(f).unwrap(),*b)}
 println!("prefix {}: four adversarial checks; {} markers conserved",n+1,retained.len());
 }
 let mut altered=anchors.clone();altered[3].head="0".repeat(64);assert_eq!(verify_prefixes(&permits,&altered,key,&trust),Err("PREFIX_ANCHOR"));
 let mut reversed=permits.clone();reversed.reverse();assert_eq!(verify_prefixes(&reversed,&anchors,key,&trust),Err("PREFIX_ANCHOR"));
 fs::remove_dir_all(root).unwrap();
}
