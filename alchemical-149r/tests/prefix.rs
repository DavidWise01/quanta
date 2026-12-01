use alchemical_149r::{observe_prefix,observe_disk};
use alchemical_140r::{Envelope,Policy,Highwater,trust_id,digest,message,prepare_append};
use ed25519_dalek::{SigningKey,Signer,pkcs8::EncodePublicKey};
#[test]
fn authenticated_prefixes(){
 let keys=[7,11,12,13,17].map(|n|SigningKey::from_bytes(&[n;32]));
 let ders=keys.iter().map(|k|k.verifying_key().to_public_key_der().unwrap()).collect::<Vec<_>>();
 let journal="ab".repeat(32);let zero="0".repeat(64);
 let p=Policy{journal:&journal,issuer:ders[0].as_bytes(),witnesses:[ders[1].as_bytes(),ders[2].as_bytes(),ders[3].as_bytes()]};
 let pin=Highwater{records:0,head:&zero};
 let mut e=Envelope{sequence:1,previous:zero.clone(),kind:"ISSUE".into(),challenge:"cd".repeat(32),seal:"ef".repeat(32),trust:trust_id(&p),signatures:vec![],digest:String::new()};
 e.signatures=vec![hex::encode(keys[0].sign(&message(&p,&e,"ISSUER")).to_bytes())];e.digest=digest(&p,&e);
 let signer=ders[4].as_bytes();let i=alchemical_144r::prepare(b"",&p,&pin,&zero,&e,signer).unwrap();
 let c=alchemical_144r::commitment(&i);let sig=keys[4].sign(&alchemical_144r::message(&i)).to_bytes();
 let mut retained=serde_json::to_vec(&serde_json::json!(["ALCHEMICAL-145R:retained:v1",i,hex::encode(sig),hex::encode(signer),c])).unwrap();retained.push(10);
 let row=prepare_append(b"",&p,&pin,&zero,&e).unwrap();
 let run=|b:&[u8]|observe_prefix(&retained,&row,b,signer,&c,&p,&pin);
 assert_eq!(run(b"").unwrap().classification,"PRESTATE_MATCH");
 assert_eq!(run(&row).unwrap().classification,"SUCCESSOR_MATCH");
 for n in 1..row.len(){
 let r=run(&row[..n]).unwrap();assert_eq!(r.classification,"PARTIAL_APPEND_MATCH");assert_eq!(r.matching_prefix_bytes,Some(n));assert_eq!(r.authority,"HOLD");
 let mut wrong=row[..n].to_vec();wrong[n-1]^=1;assert_eq!(run(&wrong).unwrap().classification,"DIVERGENT_HISTORY");
 }
 let mut bad=row.clone();bad[0]^=1;
 assert_eq!(observe_prefix(&retained,&bad,b"",signer,&c,&p,&pin),Err("APPEND_EVIDENCE_MISMATCH"));
 let root=std::env::temp_dir().join(format!("neon149-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
 std::fs::create_dir(&root).unwrap();
 std::fs::write(root.join(format!("intent-{c}.json")),&retained).unwrap();
 std::fs::write(root.join("journal.jsonl"),&row[..1]).unwrap();
 assert_eq!(observe_disk(&root,signer,&c,&p,&pin),Err("READ_FAILURE"));
 let ap=root.join(format!("append-{c}.bin"));std::fs::write(&ap,&row).unwrap();
 assert_eq!(observe_disk(&root,signer,&c,&p,&pin).unwrap().classification,"PARTIAL_APPEND_MATCH");
 assert_eq!(std::fs::read(ap).unwrap(),row);assert_eq!(std::fs::read(root.join("journal.jsonl")).unwrap(),row[..1]);
 std::fs::remove_dir_all(root).unwrap();
}
