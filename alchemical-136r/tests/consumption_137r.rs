// ALCHEMICAL-137R — authenticated consumption and replay. .dlw
use alchemical_136r::Ledger;
use alchemical_135r::{message,TrustedKey,Witness,ROLES};
use alchemical_134r::{stream,seal_fault};
use alchemical_129r::Anchor;
use ed25519_dalek::{SigningKey,Signer,pkcs8::EncodePublicKey};
use sha2::{Digest,Sha256};
use serde_json::json;
use std::io::Cursor;
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
#[test]
fn signed_consumption(){
 let sk=SigningKey::from_bytes(&[7;32]);
 let der=sk.verifying_key().to_public_key_der().unwrap();
 let journal="ab".repeat(32);let zero="0".repeat(64);let kid=hash(der.as_bytes());
 let msg=json!(["ALCHEMICAL-123R:v1",journal,0,zero,kid]).to_string();
 let a=Anchor{journal_id:journal.clone(),records:0,head:zero,key_id:kid,signature:hex::encode(sk.sign(msg.as_bytes()).to_bytes())};
 let f=stream(Cursor::new(vec![b'x';513]),&a,der.as_bytes(),&journal,0).unwrap_err();
 let seal=seal_fault(&f,&a,der.as_bytes(),&journal,0);
 let challenge="ef".repeat(32);
 let keys=[SigningKey::from_bytes(&[11;32]),SigningKey::from_bytes(&[12;32]),SigningKey::from_bytes(&[13;32])];
 let ders=keys.iter().map(|k|k.verifying_key().to_public_key_der().unwrap()).collect::<Vec<_>>();
 let ids=ders.iter().map(|d|hash(d.as_bytes())).collect::<Vec<_>>();
 let sigs=(0..3).map(|i|keys[i].sign(&message(ROLES[i],&seal,&challenge,&ids[i])).to_bytes()).collect::<Vec<_>>();
 let trust=(0..3).map(|i|TrustedKey{role:ROLES[i],spki:ders[i].as_bytes()}).collect::<Vec<_>>();
 let mut ws=(0..3).map(|i|Witness{role:ROLES[i],key_id:&ids[i],signature:&sigs[i]}).collect::<Vec<_>>();
 let mut l=Ledger::default();let genesis=l.head().to_owned();
 assert_eq!(l.consume(&genesis,&f,&a,der.as_bytes(),&journal,0,&challenge,&trust,&ws),Err("CHALLENGE_UNKNOWN"));
 let issue=l.issue(&genesis,&challenge,&seal,&trust).unwrap();
 let h=l.head().to_owned();let before=l.entries().to_vec();
 assert_eq!(l.consume(&genesis,&f,&a,der.as_bytes(),&journal,0,&challenge,&trust,&ws),Err("STALE_HEAD"));
 let replacement=[TrustedKey{role:ROLES[0],spki:der.as_bytes()},TrustedKey{role:ROLES[1],spki:ders[1].as_bytes()},TrustedKey{role:ROLES[2],spki:ders[2].as_bytes()}];
 assert_eq!(l.consume(&h,&f,&a,der.as_bytes(),&journal,0,&challenge,&replacement,&ws),Err("ISSUANCE_MISMATCH"));
 let mut changed=f.clone();changed.observed_bytes+=1;
 assert_eq!(l.consume(&h,&changed,&a,der.as_bytes(),&journal,0,&challenge,&trust,&ws),Err("ISSUANCE_MISMATCH"));
 assert_eq!(l.consume(&h,&f,&a,der.as_bytes(),&journal,0,&challenge,&trust,&ws[..2]),Err("WITNESS_COUNT"));
 ws[1].signature=&sigs[0];
 assert_eq!(l.consume(&h,&f,&a,der.as_bytes(),&journal,0,&challenge,&trust,&ws),Err("SIGNATURE_INVALID"));
 ws[1].signature=&sigs[1];
 assert_eq!(l.entries(),before.as_slice());assert_eq!(l.head(),h);
 let e=l.consume(&h,&f,&a,der.as_bytes(),&journal,0,&challenge,&trust,&ws).unwrap();
 assert_eq!(e.sequence,2);assert_eq!(e.previous,issue.digest);assert_eq!(e.kind,"CONSUME");
 assert_eq!(e.seal,issue.seal);assert_eq!(e.trust,issue.trust);
 assert_eq!(e.digest,hash(json!(["ALCHEMICAL-136R:entry:v1",2,e.previous,e.kind,e.challenge,e.seal,e.trust]).to_string().as_bytes()));
 let tip=l.head().to_owned();let committed=l.entries().to_vec();
 assert_eq!(l.consume(&tip,&f,&a,der.as_bytes(),&journal,0,&challenge,&trust,&ws),Err("CHALLENGE_CONSUMED"));
 assert_eq!(l.issue(&tip,&challenge,&seal,&trust),Err("CHALLENGE_REUSE"));
 assert_eq!(l.entries(),committed.as_slice());assert_eq!(l.head(),tip);
}
