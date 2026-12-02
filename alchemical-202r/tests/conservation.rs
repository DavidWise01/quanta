use alchemical_202r::*;
use ed25519_dalek::SigningKey;
use std::fs;
#[test]fn conserved_archive(){
 let registry="a".repeat(64);let keys=[21,22,23].map(|x|SigningKey::from_bytes(&[x;32]).verifying_key().to_bytes());
 let p=WitnessPolicy::new(&registry,keys,&alchemical_201r::trust_pin(&registry,keys)).unwrap();
 let g=alchemical_201r::genesis(&p).unwrap();let k=SigningKey::from_bytes(&[31;32]).verifying_key().to_bytes();let c=Custodian::new(k,&alchemical_201r::custodian_pin(k)).unwrap();
 let root=std::env::temp_dir().join(format!("neon202-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir(&root).unwrap();
 let custody=root.join("custody");let archive=root.join("archive");let receipts=root.join("receipts");for d in [&custody,&archive,&receipts]{fs::create_dir(d).unwrap()}fs::write(custody.join("registry.jsonl"),b"").unwrap();
 let m=alchemical_201r::observe_inventory(&custody,&registry).unwrap();let a=alchemical_201r::observe_archive(&archive,&c,&registry).unwrap();
 let r=issue(&p,&g,&custody,&archive,&c,&m,&a).unwrap();let empty=observe_receipts(&receipts,&registry).unwrap();
 let next=persist_conserved(&receipts,&empty,&r,&r.seal,&p,&g,&custody,&archive,&c,&m,&a).unwrap();assert_eq!(next.count,1);assert_eq!(verify_receipts(&receipts,&next),Ok(()));
 assert_eq!(verify_receipts(&receipts,&empty),Err("ARCHIVE_ANCHOR_MISMATCH"));
 let path=receipts.join(format!("{}.receipt.json",r.seal));let bytes=fs::read(&path).unwrap();fs::remove_file(&path).unwrap();assert_eq!(verify_receipts(&receipts,&next),Err("ARCHIVE_ANCHOR_MISMATCH"));
 fs::write(&path,&bytes).unwrap();assert_eq!(verify_receipts(&receipts,&next),Ok(()));
 fs::write(&path,b"bad").unwrap();assert_eq!(verify_receipts(&receipts,&next),Err("RECEIPT_INVALID"));fs::write(&path,&bytes).unwrap();
 assert_eq!(persist_conserved(&receipts,&next,&r,&r.seal,&p,&g,&custody,&archive,&c,&m,&a),Err("RECEIPT_REPLAY"));assert!(receipts.join("receipt.lock").exists());assert_eq!(fs::read(&path).unwrap(),bytes);
 fs::remove_dir_all(root).unwrap();
}
