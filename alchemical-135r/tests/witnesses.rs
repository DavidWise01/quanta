// Synthetic three-witness fault authentication. .dlw
use alchemical_135r::{verify,message,TrustedKey,Witness,ROLES};
use alchemical_134r::{stream,seal_fault};
use alchemical_129r::Anchor;
use ed25519_dalek::{SigningKey,Signer,pkcs8::EncodePublicKey};
use sha2::{Digest,Sha256};
use serde_json::json;
use std::io::Cursor;
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
#[test]
fn triadic_fault(){
 let checkpoint=SigningKey::from_bytes(&[7;32]);
 let der=checkpoint.verifying_key().to_public_key_der().unwrap();
 let journal="ab".repeat(32);let zero="0".repeat(64);let kid=hash(der.as_bytes());
 let msg=json!(["ALCHEMICAL-123R:v1",journal,0,zero,kid]).to_string();
 let a=Anchor{journal_id:journal.clone(),records:0,head:zero,key_id:kid,signature:hex::encode(checkpoint.sign(msg.as_bytes()).to_bytes())};
 let mut f=stream(Cursor::new(vec![b'x';513]),&a,der.as_bytes(),&journal,0).unwrap_err();
 let challenge="ef".repeat(32);
 let seal=seal_fault(&f,&a,der.as_bytes(),&journal,0);
 let keys=[SigningKey::from_bytes(&[11;32]),SigningKey::from_bytes(&[12;32]),SigningKey::from_bytes(&[13;32])];
 let ders=keys.iter().map(|k|k.verifying_key().to_public_key_der().unwrap()).collect::<Vec<_>>();
 let ids=ders.iter().map(|d|hash(d.as_bytes())).collect::<Vec<_>>();
 let sigs=(0..3).map(|i|keys[i].sign(&message(ROLES[i],&seal,&challenge,&ids[i])).to_bytes()).collect::<Vec<_>>();
 let trust=(0..3).map(|i|TrustedKey{role:ROLES[i],spki:ders[i].as_bytes()}).collect::<Vec<_>>();
 let mut ws=(0..3).map(|i|Witness{role:ROLES[i],key_id:&ids[i],signature:&sigs[i]}).collect::<Vec<_>>();
 let run=|f:&alchemical_134r::Fault,c:&str,t:&[TrustedKey],w:&[Witness]|verify(f,&a,der.as_bytes(),&journal,0,c,t,w);
 let ok=run(&f,&challenge,&trust,&ws).unwrap();
 assert_eq!(ok.status,"THREE_SIGNATURES_VALID_CUSTODY_UNVERIFIED");
 assert_eq!(ok.seal,seal);assert_eq!(ok.authority,"HOLD");
 ws.swap(0,2);assert!(run(&f,&challenge,&trust,&ws).is_ok());ws.swap(0,2);
 assert_eq!(run(&f,&challenge,&trust,&ws[..2]),Err("WITNESS_COUNT"));
 assert_eq!(run(&f,&"cd".repeat(32),&trust,&ws),Err("SIGNATURE_INVALID"));
 assert_eq!(run(&f,"bad",&trust,&ws),Err("CONTEXT_INVALID"));
 ws[1].role="SOURCE";assert_eq!(run(&f,&challenge,&trust,&ws),Err("ROLE_INVALID"));ws[1].role="EXECUTION";
 ws[1].key_id=&ids[0];assert_eq!(run(&f,&challenge,&trust,&ws),Err("KEY_MISMATCH"));ws[1].key_id=&ids[1];
 ws[1].signature=&sigs[0];assert_eq!(run(&f,&challenge,&trust,&ws),Err("SIGNATURE_INVALID"));ws[1].signature=&sigs[1];
 let reused=[TrustedKey{role:ROLES[0],spki:ders[0].as_bytes()},TrustedKey{role:ROLES[1],spki:ders[0].as_bytes()},TrustedKey{role:ROLES[2],spki:ders[2].as_bytes()}];
 assert_eq!(run(&f,&challenge,&reused,&ws),Err("KEY_REUSE"));
 f.observed_bytes+=1;assert_eq!(run(&f,&challenge,&trust,&ws),Err("SIGNATURE_INVALID"));f.observed_bytes-=1;
 f.authority="PASS";assert_eq!(run(&f,&challenge,&trust,&ws),Err("CONTEXT_INVALID"));
}
