// Synthetic context-bound receipt qualification. .dlw
use alchemical_134r::{stream,canonical_fault,seal_fault};
use alchemical_129r::Anchor;
use ed25519_dalek::{SigningKey,Signer,pkcs8::EncodePublicKey};
use sha2::{Digest,Sha256};
use serde_json::json;
use std::io::{BufReader,Cursor};
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
#[test]
fn canonical_seals(){
 let sk=SigningKey::from_bytes(&[7;32]);let der=sk.verifying_key().to_public_key_der().unwrap();
 let journal="ab".repeat(32);let zero="0".repeat(64);let kid=hash(der.as_bytes());
 let msg=json!(["ALCHEMICAL-123R:v1",journal,0,zero,kid]).to_string();
 let mut a=Anchor{journal_id:journal.clone(),records:0,head:zero,key_id:kid,signature:hex::encode(sk.sign(msg.as_bytes()).to_bytes())};
 let b=vec![b'x';600];
 let f=stream(Cursor::new(&b),&a,der.as_bytes(),&journal,0).unwrap_err();
 assert_eq!(f.observed_bytes,513);
 assert_eq!(f.observed_sha256,hash(&b[..513]));
 let seal=seal_fault(&f,&a,der.as_bytes(),&journal,0);
 assert_eq!(seal,hash(&canonical_fault(&f,&a,der.as_bytes(),&journal,0)));
 for cap in [1,7,64,511,512,513,4096]{
 let g=stream(BufReader::with_capacity(cap,Cursor::new(&b)),&a,der.as_bytes(),&journal,0).unwrap_err();
 assert_eq!(g,f);assert_eq!(seal_fault(&g,&a,der.as_bytes(),&journal,0),seal);
 }
 let mut changed=b.clone();changed[512]=b'y';
 let g=stream(Cursor::new(&changed),&a,der.as_bytes(),&journal,0).unwrap_err();
 assert_ne!(seal_fault(&g,&a,der.as_bytes(),&journal,0),seal);
 changed=b.clone();changed[599]=b'y';
 let g=stream(Cursor::new(&changed),&a,der.as_bytes(),&journal,0).unwrap_err();
 assert_eq!(seal_fault(&g,&a,der.as_bytes(),&journal,0),seal);
 assert_ne!(seal_fault(&f,&a,der.as_bytes(),&journal,1),seal);
 assert_ne!(seal_fault(&f,&a,der.as_bytes(),&"ef".repeat(32),0),seal);
 assert_ne!(seal_fault(&f,&a,b"other key",&journal,0),seal);
 a.signature="00".repeat(64);
 assert_ne!(seal_fault(&f,&a,der.as_bytes(),&journal,0),seal);
 let pre=stream(Cursor::new(&b),&a,der.as_bytes(),&journal,0).unwrap_err();
 assert_eq!(pre.observed_bytes,0);assert_eq!(pre.observed_sha256,hash(b""));
}
