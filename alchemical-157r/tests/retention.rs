#![cfg(unix)]
use alchemical_156r::{Anchor,Trust,Historical,evidence_id,replay};
use alchemical_155r::{Registry,Challenge,Evidence,Proof,issuer_id,issue_message,witness_message};
use alchemical_154r::{Witnesses,ROLES,trust_id as witness_trust,message as witness_message_old};
use alchemical_140r::{Envelope,Policy,Highwater,trust_id,digest,message,prepare_append};
use ed25519_dalek::{SigningKey,Signer,pkcs8::EncodePublicKey};

use alchemical_157r::{Repository,Bundle,object_hash,retain_and_prepare};
struct Temp(std::path::PathBuf);
impl Drop for Temp{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
#[test]
fn retained_history(){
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
 let r=alchemical_153r::issue(&retained,&row,&row[..1],Some(lock),signer,&c,&p,&pin).unwrap();
 let wire=alchemical_153r::encode(&r).unwrap();let seal=alchemical_153r::commitment(&r).unwrap();
 let wk=[21,22,23].map(|n|SigningKey::from_bytes(&[n;32]));
 let wd=wk.iter().map(|k|k.verifying_key().to_public_key_der().unwrap()).collect::<Vec<_>>();
 let public=[wd[0].as_bytes(),wd[1].as_bytes(),wd[2].as_bytes()];
 let trust=witness_trust(public);
 let sigs=std::array::from_fn::<_,3,_>(|j|wk[j].sign(&witness_message_old(&seal,&trust,ROLES[j])).to_bytes());
 let signatures=[sigs[0].as_slice(),sigs[1].as_slice(),sigs[2].as_slice()];

 let issuer=SigningKey::from_bytes(&[31;32]);
 let der=issuer.verifying_key().to_public_key_der().unwrap();
 let identity="34".repeat(32);
 let mut reg=Registry::new(&identity,der.as_bytes()).unwrap();
 let e=Evidence{wire:&wire,receipt_pin:&seal,retained:&retained,append:&row,journal:&row[..1],lock:Some(lock),intent_signer:signer,intent_pin:&c};
 let mut ch=Challenge{registry:identity.clone(),nonce:"45".repeat(32),sequence:1,previous:reg.head().into(),receipt:seal.clone(),witness_trust:trust.clone(),issuer:issuer_id(der.as_bytes()),highwater_records:pin.records,highwater_head:pin.head.into()};
 let signed=issuer.sign(&issue_message(&ch)).to_bytes();
 let fresh=std::array::from_fn::<_,3,_>(|j|wk[j].sign(&witness_message(&ch,ROLES[j])).to_bytes());
 let proof=Proof{issuer_signature:&signed,witnesses:Witnesses{keys:public,signatures,external_trust:&trust},fresh_signatures:[&fresh[0],&fresh[1],&fresh[2]]};

 let t=Trust{identity:&identity,issuer:der.as_bytes(),witness_keys:public,witness_trust:&trust};
 let genesis=Anchor{count:0,head:&zero};
 let historical=||Historical{evidence:Evidence{wire:&wire,receipt_pin:&seal,retained:&retained,append:&row,journal:&row[..1],lock:Some(lock),intent_signer:signer,intent_pin:&c},policy:Policy{journal:&journal,issuer:ders[0].as_bytes(),witnesses:[ders[1].as_bytes(),ders[2].as_bytes(),ders[3].as_bytes()]},highwater:Highwater{records:0,head:&zero}};
 let id=evidence_id(&e);
 let resolve=|s:&str|if s==id{Some(historical())}else{None};

 let root=Temp(std::env::temp_dir().join(format!("neon157-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos())));
 std::fs::create_dir(&root.0).unwrap();
 let repo=Repository::open(&root.0).unwrap();
 let b=Bundle::from_history(&historical());
 let object=object_hash(&b).unwrap();
 let (stored,entry)=retain_and_prepare(&repo,b"",&t,&genesis,&zero,resolve,&ch,&b,&object,&proof).unwrap();
 assert_eq!(stored,id);
 let owned=repo.load(&stored,&object).unwrap();
 assert_eq!(evidence_id(&owned.historical().evidence),stored);
 assert_eq!(repo.retain(&b).unwrap(),stored);
 let path=root.0.join(format!("{stored}.json"));
 let original=std::fs::read(&path).unwrap();
 assert_eq!(repo.load(&stored,&zero).err(),Some("OBJECT_PIN_MISMATCH"));
 let mut conflicting=b.clone();conflicting.highwater_records+=1;
 assert_eq!(repo.retain(&conflicting).err(),Some("OBJECT_CONFLICT"));
 assert_eq!(std::fs::read(&path).unwrap(),original);
 let recovered=replay(&entry,&t,&genesis,|s|if s==stored{Some(owned.historical())}else{None}).unwrap();
 assert_eq!(recovered.sequence(),1);
 let anchor=Anchor{count:1,head:recovered.head()};
 assert_eq!(replay(b"",&t,&anchor,|_|None).err(),Some("ROLLBACK_DETECTED"));
 assert_eq!(retain_and_prepare(&repo,b"",&t,&genesis,&zero,resolve,&ch,&b,&zero,&proof).err(),Some("OBJECT_PIN_MISMATCH"));
 std::fs::write(&path,b"torn").unwrap();
 assert_eq!(repo.retain(&b).err(),Some("OBJECT_CONFLICT"));
 assert_eq!(std::fs::read(&path).unwrap(),b"torn");
 assert_eq!(repo.load(&stored,&object).err(),Some("OBJECT_PIN_MISMATCH"));
}
