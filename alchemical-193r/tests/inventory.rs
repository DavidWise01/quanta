use alchemical_193r::*;
use std::fs;
#[test]fn anchored_inventory(){
 let root=std::env::temp_dir().join(format!("neon193-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir(&root).unwrap();
 let registry="a".repeat(64);let jp=root.join("registry.jsonl");fs::write(&jp,b"").unwrap();
 let empty=observe_inventory(&root,&registry).unwrap();assert_eq!(empty.count,0);
 let make=|nonce:&str|Marker{registry:registry.clone(),nonce:nonce.into(),challenge:"b".repeat(64),before:Anchor{count:0,head:"c".repeat(64)},after:Anchor{count:1,head:"d".repeat(64)},row_sha256:"e".repeat(64),authority:"HOLD".into()};
 let write=|m:&Marker|{let mut b=serde_json::to_vec(m).unwrap();b.push(10);fs::write(root.join(format!("{}.consumed",m.nonce)),b).unwrap();};
 let m=make(&"1".repeat(64));let n=make(&"2".repeat(64));write(&n);write(&m);
 let full=observe_inventory(&root,&registry).unwrap();assert_eq!(full.count,2);assert_eq!(verify_inventory(&root,&registry,&full),Ok(()));
 let mp=root.join(format!("{}.consumed",m.nonce));let np=root.join(format!("{}.consumed",n.nonce));
 fs::remove_file(&mp).unwrap();assert_eq!(verify_inventory(&root,&registry,&full),Err("INVENTORY_ANCHOR_MISMATCH"));write(&m);
 let mut altered=m.clone();altered.row_sha256="f".repeat(64);write(&altered);assert_eq!(verify_inventory(&root,&registry,&full),Err("INVENTORY_ANCHOR_MISMATCH"));write(&m);
 assert_eq!(verify_inventory(&root,&registry,&full),Ok(()));
 fs::write(&mp,b"invalid").unwrap();assert_eq!(verify_inventory(&root,&registry,&full),Err("MARKER_INVALID"));write(&m);
 fs::write(root.join("unexpected"),b"").unwrap();assert_eq!(verify_inventory(&root,&registry,&full),Err("UNEXPECTED_ENTRY"));fs::remove_file(root.join("unexpected")).unwrap();
 fs::write(&jp,b"").unwrap();fs::remove_file(&mp).unwrap();fs::remove_file(&np).unwrap();
 assert_eq!(verify_inventory(&root,&registry,&full),Err("INVENTORY_ANCHOR_MISMATCH"));
 assert_eq!(verify_inventory(&root,&registry,&empty),Ok(())); // coordinated external rollback remains outside scope
 fs::remove_dir_all(root).unwrap();
}
