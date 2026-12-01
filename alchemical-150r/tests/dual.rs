#![cfg(unix)]
// Native dual evidence qualification. .dlw
use alchemical_140r::{Envelope,Policy,Highwater,trust_id,digest,message,prepare_append};
use alchemical_145r::Authorization;
use ed25519_dalek::{SigningKey,Signer,pkcs8::EncodePublicKey};
use std::{fs,path::PathBuf};
struct Temp(PathBuf);
impl Drop for Temp{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
#[test]
fn dual_retention(){
 let keys=[7,11,12,13,17].map(|n|SigningKey::from_bytes(&[n;32]));
 let ders=keys.iter().map(|k|k.verifying_key().to_public_key_der().unwrap()).collect::<Vec<_>>();
 let journal="ab".repeat(32);let zero="0".repeat(64);
 let p=Policy{journal:&journal,issuer:ders[0].as_bytes(),witnesses:[ders[1].as_bytes(),ders[2].as_bytes(),ders[3].as_bytes()]};
 let pin=Highwater{records:0,head:&zero};
 let mut e=Envelope{sequence:1,previous:zero.clone(),kind:"ISSUE".into(),challenge:"cd".repeat(32),seal:"ef".repeat(32),trust:trust_id(&p),signatures:vec![],digest:String::new()};
 e.signatures=vec![hex::encode(keys[0].sign(&message(&p,&e,"ISSUER")).to_bytes())];e.digest=digest(&p,&e);
 let signer=ders[4].as_bytes();let i=alchemical_144r::prepare(b"",&p,&pin,&zero,&e,signer).unwrap();
 let c=alchemical_144r::commitment(&i);let sig=keys[4].sign(&alchemical_144r::message(&i)).to_bytes();
 let a=Authorization{intent:&i,signature:&sig,signer,pin:&c};
 let row=prepare_append(b"",&p,&pin,&zero,&e).unwrap();
 for mode in ["clean","sidecar_exists","intent_exists"]{
 let root=Temp(std::env::temp_dir().join(format!("neon150-{}-{mode}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos())));
 fs::create_dir(&root.0).unwrap();let jp=root.0.join("journal.jsonl");fs::write(&jp,b"").unwrap();
 let ap=root.0.join(format!("append-{c}.bin"));let ip=root.0.join(format!("intent-{c}.json"));
 if mode=="sidecar_exists"{fs::write(&ap,b"retained").unwrap()}
 if mode=="intent_exists"{fs::write(&ip,b"retained").unwrap()}
 let r=alchemical_150r::transact(&root.0,b"",&p,&pin,&zero,&e,&a);
 if mode=="clean"{
 let receipt=r.unwrap();assert_eq!(receipt.state.head,e.digest);assert_eq!(fs::read(&jp).unwrap(),row);
 assert_eq!(fs::read(&ap).unwrap(),row);assert!(ip.exists());assert!(!root.0.join("transaction.lock").exists());
 let obs=alchemical_150r::observe_disk(&root.0,signer,&c,&p,&pin).unwrap();assert_eq!(obs.classification,"SUCCESSOR_MATCH");assert_eq!(obs.authority,"HOLD");
 }else{
 let f=r.unwrap_err();assert!(!f.journal_attempted);assert!(fs::read(&jp).unwrap().is_empty());assert!(root.0.join("transaction.lock").exists());
 assert_eq!(fs::read(if mode=="sidecar_exists"{&ap}else{&ip}).unwrap(),b"retained");
 }
 }
}
