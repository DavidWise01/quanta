use alchemical_200r::*;
use ed25519_dalek::SigningKey;
use std::fs;
#[test]fn sealed_genesis(){
 let registry="a".repeat(64);let sk=[21,22,23].map(|x|SigningKey::from_bytes(&[x;32]));let keys=sk.each_ref().map(|k|k.verifying_key().to_bytes());
 let p=WitnessPolicy::new(&registry,keys,&trust_pin(&registry,keys)).unwrap();let g=genesis(&p).unwrap();
 let k=SigningKey::from_bytes(&[31;32]).verifying_key().to_bytes();let c=Custodian::new(k,&custodian_pin(k)).unwrap();
 let root=std::env::temp_dir().join(format!("neon200-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir(&root).unwrap();
 let custody=root.join("custody");let archive=root.join("archive");fs::create_dir(&custody).unwrap();fs::create_dir(&archive).unwrap();fs::write(custody.join("registry.jsonl"),b"").unwrap();
 let m=observe_inventory(&custody,&registry).unwrap();let a=observe_archive(&archive,&c,&registry).unwrap();
 let r=issue(&p,&g,&custody,&archive,&c,&m,&a).unwrap();let check=|r:&SealedCorrespondence,s:&str|verify(r,s,&p,&g,&custody,&archive,&c,&m,&a);
 assert_eq!(check(&r,&r.seal),Ok(()));
 let mut bad=r.clone();bad.observation.count=1;assert_eq!(check(&bad,&r.seal),Err("CORRESPONDENCE_SEAL_MISMATCH"));
 bad.seal=seal(&bad.observation);assert_eq!(check(&bad,&bad.seal),Err("CORRESPONDENCE_RECEIPT_MISMATCH"));
 let mut bad=r.clone();bad.observation.mutation_authorized=true;bad.seal=seal(&bad.observation);assert_eq!(check(&bad,&bad.seal),Err("AUTHORITY_HOLD"));
 fs::write(archive.join("unexpected"),b"").unwrap();assert_eq!(check(&r,&r.seal),Err("ARCHIVE_ENTRY"));
 assert!(fs::read(custody.join("registry.jsonl")).unwrap().is_empty());fs::remove_dir_all(root).unwrap();
}
