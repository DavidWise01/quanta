use alchemical_148r::{decode,observe,observe_disk};
use alchemical_140r::{Envelope,Policy,Highwater,trust_id,digest,message,prepare_append};
use ed25519_dalek::{SigningKey,Signer,pkcs8::EncodePublicKey};
#[test]
fn retained_reconstruction(){
 let keys=[7,11,12,13,17].map(|n|SigningKey::from_bytes(&[n;32]));
 let ders=keys.iter().map(|k|k.verifying_key().to_public_key_der().unwrap()).collect::<Vec<_>>();
 let journal="ab".repeat(32);let zero="0".repeat(64);
 let p=Policy{journal:&journal,issuer:ders[0].as_bytes(),witnesses:[ders[1].as_bytes(),ders[2].as_bytes(),ders[3].as_bytes()]};
 let pin=Highwater{records:0,head:&zero};
 let mut e=Envelope{sequence:1,previous:zero.clone(),kind:"ISSUE".into(),challenge:"cd".repeat(32),seal:"ef".repeat(32),trust:trust_id(&p),signatures:vec![],digest:String::new()};
 e.signatures=vec![hex::encode(keys[0].sign(&message(&p,&e,"ISSUER")).to_bytes())];e.digest=digest(&p,&e);
 let signer=ders[4].as_bytes();
 let i=alchemical_144r::prepare(b"",&p,&pin,&zero,&e,signer).unwrap();
 let c=alchemical_144r::commitment(&i);let sig=keys[4].sign(&alchemical_144r::message(&i)).to_bytes();
 let mut retained=serde_json::to_vec(&serde_json::json!(["ALCHEMICAL-145R:retained:v1",i,hex::encode(sig),hex::encode(signer),c])).unwrap();retained.push(10);
 let row=prepare_append(b"",&p,&pin,&zero,&e).unwrap();
 assert_eq!(decode(&retained,signer,&c,&p,&pin).unwrap(),i);
 assert_eq!(decode(&retained,signer,&zero,&p,&pin),Err("INTENT_PIN_MISMATCH"));
 let mut torn=retained.clone();torn.pop();assert_eq!(decode(&torn,signer,&c,&p,&pin),Err("INTENT_WIRE_INVALID"));
 assert_eq!(observe(&retained,b"",signer,&c,&p,&pin).unwrap().classification,"PRESTATE_MATCH");
 assert_eq!(observe(&retained,&row,signer,&c,&p,&pin).unwrap().classification,"SUCCESSOR_MATCH");
 assert_eq!(observe(&retained,&row[..1],signer,&c,&p,&pin).unwrap().classification,"PARTIAL_SUFFIX_UNVERIFIED");
 assert_eq!(observe(&retained,b"x",signer,&c,&p,&pin).unwrap().classification,"PARTIAL_SUFFIX_UNVERIFIED");
 let mut bad=row.clone();bad[0]^=1;assert_eq!(observe(&retained,&bad,signer,&c,&p,&pin).unwrap().classification,"DIVERGENT_HISTORY");
 let root=std::env::temp_dir().join(format!("neon148-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
 std::fs::create_dir(&root).unwrap();
 let ip=root.join(format!("intent-{c}.json"));let jp=root.join("journal.jsonl");
 std::fs::write(&ip,&retained).unwrap();std::fs::write(&jp,&row).unwrap();std::fs::write(root.join("transaction.lock"),b"HOLD").unwrap();
 let r=observe_disk(&root,signer,&c,&p,&pin).unwrap();
 assert_eq!(r.classification,"SUCCESSOR_MATCH");assert_eq!(r.authority,"HOLD");
 assert_eq!(std::fs::read(ip).unwrap(),retained);assert_eq!(std::fs::read(jp).unwrap(),row);
 assert_eq!(std::fs::read(root.join("transaction.lock")).unwrap(),b"HOLD");
 std::fs::remove_dir_all(root).unwrap();
}
