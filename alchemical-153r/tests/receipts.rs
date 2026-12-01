use alchemical_153r::{issue,encode,commitment,verify};
use alchemical_140r::{Envelope,Policy,Highwater,trust_id,digest,message,prepare_append};
use ed25519_dalek::{SigningKey,Signer,pkcs8::EncodePublicKey};
#[test]
fn receipt_binding(){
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

 let lock=b"HOLD";
 let r=issue(&retained,&row,&row[..1],Some(lock),signer,&c,&p,&pin).unwrap();
 let wire=encode(&r).unwrap();let seal=commitment(&r).unwrap();
 assert_eq!(r.classification,"PARTIAL_APPEND_MATCH");
 assert_eq!(r.matching_prefix_bytes,Some(1));
 assert_eq!(r.authority,"HOLD");
 assert!(!r.mutation_authorized);
 assert_eq!(r.lock_observation,"BYTES_SUPPLIED");
 assert_eq!(verify(&wire,&seal,&retained,&row,&row[..1],Some(lock),signer,&c,&p,&pin).unwrap(),r);
 assert_eq!(verify(&wire,&zero,&retained,&row,&row[..1],Some(lock),signer,&c,&p,&pin),Err("RECEIPT_PIN_MISMATCH"));
 let mut noncanonical=wire.clone();noncanonical.push(10);
 assert_eq!(verify(&noncanonical,&seal,&retained,&row,&row[..1],Some(lock),signer,&c,&p,&pin),Err("RECEIPT_WIRE_INVALID"));
 assert_eq!(verify(&wire,&seal,&retained,&row,&row[..1],None,signer,&c,&p,&pin),Err("RECEIPT_EVIDENCE_MISMATCH"));
 assert_eq!(verify(&wire,&seal,&retained,&row,&row[..2],Some(lock),signer,&c,&p,&pin),Err("RECEIPT_EVIDENCE_MISMATCH"));
 let mut forged=r.clone();forged.mutation_authorized=true;
 let forged_wire=encode(&forged).unwrap();let forged_pin=commitment(&forged).unwrap();
 assert_eq!(verify(&forged_wire,&forged_pin,&retained,&row,&row[..1],Some(lock),signer,&c,&p,&pin),Err("RECEIPT_EVIDENCE_MISMATCH"));
 let absent=issue(&retained,&row,b"",None,signer,&c,&p,&pin).unwrap();
 assert_eq!(absent.lock_observation,"UNOBSERVED");
 assert_eq!(absent.lock_sha256,None);
 assert_eq!(absent.classification,"PRESTATE_MATCH");
}
