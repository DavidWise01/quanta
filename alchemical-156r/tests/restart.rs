use alchemical_156r::{Anchor,Trust,Historical,evidence_id,prepare,replay};
use alchemical_155r::{Registry,Challenge,Evidence,Proof,issuer_id,issue_message,witness_message};
use alchemical_154r::{Witnesses,ROLES,trust_id as witness_trust,message as witness_message_old};
use alchemical_140r::{Envelope,Policy,Highwater,trust_id,digest,message,prepare_append};
use ed25519_dalek::{SigningKey,Signer,pkcs8::EncodePublicKey};
#[test]
fn restart_replay(){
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
 let bytes=prepare(b"",&t,&genesis,&zero,resolve,&ch,&historical(),&proof).unwrap();
 let recovered=replay(&bytes,&t,&genesis,resolve).unwrap();
 assert_eq!(recovered.sequence(),1);
 let head=recovered.head().to_owned();
 let anchor=Anchor{count:1,head:&head};
 assert_eq!(replay(&bytes,&t,&anchor,resolve).unwrap().head(),head);
 assert_eq!(replay(b"",&t,&anchor,resolve).err(),Some("ROLLBACK_DETECTED"));
 assert_eq!(replay(&bytes,&t,&Anchor{count:1,head:&zero},resolve).err(),Some("ANCHOR_MISMATCH"));
 assert_eq!(replay(&bytes[..bytes.len()-1],&t,&anchor,resolve).err(),Some("TORN_JOURNAL"));
 assert_eq!(replay(&bytes,&t,&anchor,|_|None).err(),Some("EVIDENCE_UNAVAILABLE"));
 assert_eq!(prepare(&bytes,&t,&anchor,&head,resolve,&ch,&historical(),&proof).err(),Some("CHALLENGE_REPLAY"));
 assert_eq!(prepare(&bytes,&t,&anchor,&zero,resolve,&ch,&historical(),&proof).err(),Some("STALE_HEAD"));
 let mut duplicate=bytes.clone();duplicate.extend_from_slice(&bytes);
 assert_eq!(replay(&duplicate,&t,&anchor,resolve).err(),Some("CHALLENGE_REPLAY"));
 ch.sequence=2;ch.previous=head.clone();ch.nonce="46".repeat(32);
 let signed2=issuer.sign(&issue_message(&ch)).to_bytes();
 let fresh2=std::array::from_fn::<_,3,_>(|j|wk[j].sign(&witness_message(&ch,ROLES[j])).to_bytes());
 let proof2=Proof{issuer_signature:&signed2,witnesses:Witnesses{keys:public,signatures,external_trust:&trust},fresh_signatures:[&fresh2[0],&fresh2[1],&fresh2[2]]};
 let second=prepare(&bytes,&t,&anchor,&head,resolve,&ch,&historical(),&proof2).unwrap();
 let mut both=bytes.clone();both.extend_from_slice(&second);
 let r=replay(&both,&t,&anchor,resolve).unwrap();
 assert_eq!(r.sequence(),2);assert_ne!(r.head(),head);
}
