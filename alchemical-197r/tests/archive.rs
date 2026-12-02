use alchemical_197r::*;
use ed25519_dalek::{SigningKey,Signer};
use std::fs;
#[test]fn archive_conservation(){
 let sk=SigningKey::from_bytes(&[31;32]);let key=sk.verifying_key().to_bytes();let trust=custodian_pin(key);let c=Custodian::new(key,&trust).unwrap();
 let registry="a".repeat(64);
 let make=|challenge:String|Publication{registry:registry.clone(),challenge,registry_before:Anchor{count:0,head:"c".repeat(64)},registry_after:Anchor{count:1,head:"d".repeat(64)},inventory_before:InventoryAnchor{registry:registry.clone(),count:0,head:"e".repeat(64)},inventory_after:InventoryAnchor{registry:registry.clone(),count:1,head:"f".repeat(64)}};
 let p=make("1".repeat(64));let q=make("2".repeat(64));
 let sign=|p:&Publication|Acknowledgment{publication:p.clone(),trust:trust.clone(),signature:hex::encode(sk.sign(&acknowledgment_message(p,&trust)).to_bytes())};
 let root=std::env::temp_dir().join(format!("neon197-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir(&root).unwrap();
 let empty=observe_archive(&root,&c,&registry).unwrap();assert_eq!(empty.count,0);
 let path=|p:&Publication|root.join(format!("{}.ack.json",publication_slot(p).unwrap()));
 let wire=|p:&Publication|{let mut b=serde_json::to_vec(&sign(p)).unwrap();b.push(10);b};
 // Synthetic historical fixture; not operational publication.
 fs::write(path(&q),wire(&q)).unwrap();fs::write(path(&p),wire(&p)).unwrap();
 let full=observe_archive(&root,&c,&registry).unwrap();assert_eq!(full.count,2);assert_eq!(verify_archive(&root,&c,&registry,&full),Ok(()));
 fs::remove_file(path(&p)).unwrap();assert_eq!(verify_archive(&root,&c,&registry,&full),Err("ARCHIVE_ANCHOR_MISMATCH"));fs::write(path(&p),wire(&p)).unwrap();
 let mut changed=p.clone();changed.registry_after.head="0".repeat(64);
 fs::write(path(&p),wire(&changed)).unwrap();assert_eq!(verify_archive(&root,&c,&registry,&full),Err("ARCHIVE_ANCHOR_MISMATCH"));fs::write(path(&p),wire(&p)).unwrap();
 fs::write(path(&p),wire(&q)).unwrap();assert_eq!(verify_archive(&root,&c,&registry,&full),Err("ARCHIVE_SLOT_MISMATCH"));fs::write(path(&p),wire(&p)).unwrap();
 let mut bad=sign(&p);bad.signature=hex::encode(SigningKey::from_bytes(&[32;32]).sign(&acknowledgment_message(&p,&trust)).to_bytes());
 let mut b=serde_json::to_vec(&bad).unwrap();b.push(10);fs::write(path(&p),b).unwrap();assert_eq!(verify_archive(&root,&c,&registry,&full),Err("ACK_SIGNATURE_INVALID"));fs::write(path(&p),wire(&p)).unwrap();
 fs::write(root.join("unexpected"),b"").unwrap();assert_eq!(verify_archive(&root,&c,&registry,&full),Err("ARCHIVE_ENTRY"));fs::remove_file(root.join("unexpected")).unwrap();
 assert_eq!(verify_archive(&root,&c,&registry,&full),Ok(()));
 fs::remove_file(path(&p)).unwrap();fs::remove_file(path(&q)).unwrap();
 assert_eq!(verify_archive(&root,&c,&registry,&full),Err("ARCHIVE_ANCHOR_MISMATCH"));assert_eq!(verify_archive(&root,&c,&registry,&empty),Ok(()));
 fs::remove_dir_all(root).unwrap();
}
