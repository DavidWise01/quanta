use alchemical_196r::*;
use ed25519_dalek::{SigningKey,Signer};
use std::fs;
#[test]fn persistent_acknowledgment(){
 let sk=SigningKey::from_bytes(&[31;32]);let key=sk.verifying_key().to_bytes();let trust=custodian_pin(key);let c=Custodian::new(key,&trust).unwrap();
 let registry="a".repeat(64);
 let p=Publication{registry:registry.clone(),challenge:"b".repeat(64),registry_before:Anchor{count:0,head:"c".repeat(64)},registry_after:Anchor{count:1,head:"d".repeat(64)},inventory_before:InventoryAnchor{registry:registry.clone(),count:0,head:"e".repeat(64)},inventory_after:InventoryAnchor{registry,count:1,head:"f".repeat(64)}};
 let sign=|p:&Publication|Acknowledgment{publication:p.clone(),trust:trust.clone(),signature:hex::encode(sk.sign(&acknowledgment_message(p,&trust)).to_bytes())};
 let ack=sign(&p);
 let root=std::env::temp_dir().join(format!("neon196-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir(&root).unwrap();
 assert_eq!(read_archived_ack(&root,&c,&p),Err("ACK_ARCHIVE_MISSING"));
 let seal=persist_ack(&root,&c,&p,&ack).unwrap();assert_eq!(seal.len(),64);
 let path=root.join(format!("{}.ack.json",publication_slot(&p).unwrap()));let retained=fs::read(&path).unwrap();
 let restarted=Custodian::new(key,&trust).unwrap();
 assert_eq!(read_archived_ack(&root,&restarted,&p),Ok(ack.clone()));
 assert_eq!(persist_ack(&root,&restarted,&p,&ack),Err("PUBLICATION_REPLAY"));
 let mut changed=p.clone();changed.registry_after.head="0".repeat(64);
 assert_ne!(publication_id(&p),publication_id(&changed));
 assert_eq!(publication_slot(&p),publication_slot(&changed));
 assert_eq!(persist_ack(&root,&c,&changed,&sign(&changed)),Err("PUBLICATION_REPLAY"));
 assert_eq!(read_archived_ack(&root,&c,&changed),Err("ACK_PUBLICATION_MISMATCH"));
 assert_eq!(fs::read(&path).unwrap(),retained);
 fs::write(&path,&retained[..retained.len()/2]).unwrap();
 assert_eq!(read_archived_ack(&root,&c,&p),Err("ACK_ARCHIVE_INVALID"));
 assert_eq!(persist_ack(&root,&c,&p,&ack),Err("PUBLICATION_REPLAY"));
 let mut noncanonical=vec![32];noncanonical.extend(&retained);fs::write(&path,noncanonical).unwrap();
 assert_eq!(read_archived_ack(&root,&c,&p),Err("ACK_ARCHIVE_NONCANONICAL"));
 fs::remove_dir_all(root).unwrap();
}
