use alchemical_154r::{verify,trust_id as witness_trust,message as witness_message,Witnesses,ROLES};
use alchemical_140r::{Envelope,Policy,Highwater,trust_id,digest,message,prepare_append};
use ed25519_dalek::{SigningKey,Signer,pkcs8::EncodePublicKey};
#[test]
fn triadic_witnesses(){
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
 let sigs=std::array::from_fn::<_,3,_>(|j|wk[j].sign(&witness_message(&seal,&trust,ROLES[j])).to_bytes());
 let signatures=[sigs[0].as_slice(),sigs[1].as_slice(),sigs[2].as_slice()];
 let run=|w:&Witnesses|verify(&wire,&seal,&retained,&row,&row[..1],Some(lock),signer,&c,&p,&pin,w);
 let w=Witnesses{keys:public,signatures,external_trust:&trust};
 let result=run(&w).unwrap();
 assert_eq!(result.receipt,r);assert_eq!(result.authority,"HOLD");assert!(!result.receipt.mutation_authorized);assert_eq!(result.witness_commitment.len(),64);
 assert_eq!(run(&Witnesses{keys:public,signatures,external_trust:&zero}),Err("WITNESS_TRUST_MISMATCH"));
 for j in 0..3{
 let mut swapped=signatures;swapped[j]=signatures[(j+1)%3];
 assert_eq!(run(&Witnesses{keys:public,signatures:swapped,external_trust:&trust}),Err("WITNESS_SIGNATURE_INVALID"));
 }
 let duplicate=[public[0],public[0],public[2]];let dt=witness_trust(duplicate);
 let ds=wk[0].sign(&witness_message(&seal,&dt,ROLES[0])).to_bytes();
 assert_eq!(run(&Witnesses{keys:duplicate,signatures:[&ds,&ds,signatures[2]],external_trust:&dt}),Err("KEY_REUSE"));
 let reused=[p.issuer,public[1],public[2]];let rt=witness_trust(reused);
 assert_eq!(run(&Witnesses{keys:reused,signatures,external_trust:&rt}),Err("KEY_REUSE"));
 assert_eq!(verify(&wire,&seal,&retained,&row,&row[..2],Some(lock),signer,&c,&p,&pin,&w),Err("RECEIPT_EVIDENCE_MISMATCH"));
}
