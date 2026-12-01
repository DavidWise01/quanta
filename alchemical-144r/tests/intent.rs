// Synthetic authenticated intent and substitution qualification. .dlw
use alchemical_144r::{prepare,commitment,message,verify,reconcile};
use alchemical_140r::{Envelope,Policy,Highwater,trust_id,digest,prepare_append};
use ed25519_dalek::{SigningKey,Signer,pkcs8::EncodePublicKey};
#[test]
fn intent_binding(){
 let keys=[7,11,12,13,17].map(|n|SigningKey::from_bytes(&[n;32]));
 let ders=keys.iter().map(|k|k.verifying_key().to_public_key_der().unwrap()).collect::<Vec<_>>();
 let journal="ab".repeat(32);let zero="0".repeat(64);
 let p=Policy{journal:&journal,issuer:ders[0].as_bytes(),witnesses:[ders[1].as_bytes(),ders[2].as_bytes(),ders[3].as_bytes()]};
 let pin=Highwater{records:0,head:&zero};
 let mut e=Envelope{sequence:1,previous:zero.clone(),kind:"ISSUE".into(),challenge:"cd".repeat(32),seal:"ef".repeat(32),trust:trust_id(&p),signatures:vec![],digest:String::new()};
 e.signatures=vec![hex::encode(keys[0].sign(&alchemical_140r::message(&p,&e,"ISSUER")).to_bytes())];e.digest=digest(&p,&e);
 let signer=ders[4].as_bytes();
 let i=prepare(b"",&p,&pin,&zero,&e,signer).unwrap();
 let c=commitment(&i);let sig=keys[4].sign(&message(&i)).to_bytes();
 assert_eq!(verify(&i,&sig,signer,&c,b"",&p,&pin,&zero,&e),Ok(()));
 assert_eq!(verify(&i,&sig,signer,&zero,b"",&p,&pin,&zero,&e),Err("INTENT_PIN_MISMATCH"));
 assert_eq!(verify(&i,&[0;64],signer,&c,b"",&p,&pin,&zero,&e),Err("INTENT_SIGNATURE_INVALID"));
 assert_eq!(prepare(b"",&p,&pin,&zero,&e,ders[0].as_bytes()),Err("INTENT_KEY_REUSE"));
 let mut changed=i.clone();changed.append_bytes+=1;
 assert_eq!(verify(&changed,&sig,signer,&c,b"",&p,&pin,&zero,&e),Err("INTENT_MISMATCH"));
 let row=prepare_append(b"",&p,&pin,&zero,&e).unwrap();
 for (b,expected) in [(Some(&row[..0]),"PRESTATE_MATCH"),(Some(&row[..1]),"PARTIAL_APPEND_MATCH"),(Some(row.as_slice()),"SUCCESSOR_MATCH"),(None,"INSUFFICIENT_OBSERVATION")]{
 let r=reconcile(&i,&sig,signer,&c,b"",b,&p,&pin,&zero,&e).unwrap();
 assert_eq!(r.classification,expected);assert_eq!(r.authority,"HOLD");
 }
}
