// Synthetic read-only recovery qualification. .dlw
use alchemical_143r::{observe,read_observed};
use alchemical_140r::{Envelope,Policy,Highwater,message,digest,trust_id,prepare_append};
use ed25519_dalek::{SigningKey,Signer,pkcs8::EncodePublicKey};
#[test]
fn recovery_matrix(){
 let keys=[7,11,12,13].map(|n|SigningKey::from_bytes(&[n;32]));
 let ders=keys.iter().map(|k|k.verifying_key().to_public_key_der().unwrap()).collect::<Vec<_>>();
 let journal="ab".repeat(32);let zero="0".repeat(64);
 let p=Policy{journal:&journal,issuer:ders[0].as_bytes(),witnesses:[ders[1].as_bytes(),ders[2].as_bytes(),ders[3].as_bytes()]};
 let pin=Highwater{records:0,head:&zero};
 let mut e=Envelope{sequence:1,previous:zero.clone(),kind:"ISSUE".into(),challenge:"cd".repeat(32),seal:"ef".repeat(32),trust:trust_id(&p),signatures:vec![],digest:String::new()};
 e.signatures=vec![hex::encode(keys[0].sign(&message(&p,&e,"ISSUER")).to_bytes())];e.digest=digest(&p,&e);
 let row=prepare_append(b"",&p,&pin,&zero,&e).unwrap();
 let run=|b:Option<&[u8]>|observe(b"",b,&p,&pin,&zero,&e);
 assert_eq!(run(Some(b"")).classification,"PRESTATE_MATCH");
 let full=run(Some(&row));assert_eq!(full.classification,"SUCCESSOR_MATCH");assert_eq!(full.matching_append_bytes,Some(row.len()));
 for i in 1..row.len(){let r=run(Some(&row[..i]));assert_eq!(r.classification,"PARTIAL_APPEND_MATCH");assert_eq!(r.matching_append_bytes,Some(i));assert_eq!(r.authority,"HOLD");}
 let mut bad=row.clone();bad[0]^=1;assert_eq!(run(Some(&bad)).classification,"DIVERGENT_HISTORY");
 let mut extra=row.clone();extra.push(10);assert_eq!(run(Some(&extra)).classification,"DIVERGENT_HISTORY");
 assert_eq!(run(None).classification,"INSUFFICIENT_OBSERVATION");
 let mut invalid=e.clone();invalid.signatures.clear();assert_eq!(observe(b"",Some(&row),&p,&pin,&zero,&invalid).classification,"INSUFFICIENT_INTENT_EVIDENCE");
 let path=std::env::temp_dir().join(format!("neon143-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
 std::fs::write(&path,&row).unwrap();let observed=read_observed(&path).unwrap();assert_eq!(observed,row);assert_eq!(run(Some(&observed)).classification,"SUCCESSOR_MATCH");assert_eq!(std::fs::read(&path).unwrap(),row);std::fs::remove_file(path).unwrap();
}
