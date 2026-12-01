use alchemical_133r::{stream,Fault};
use alchemical_129r::Anchor;
use ed25519_dalek::{SigningKey,Signer,pkcs8::EncodePublicKey};
use sha2::{Digest,Sha256};
use serde_json::json;
use std::io::{BufReader,Cursor};
#[test]
fn receipt_coordinates(){
 let sk=SigningKey::from_bytes(&[7;32]);let der=sk.verifying_key().to_public_key_der().unwrap();
 let journal="ab".repeat(32);let zero="0".repeat(64);let kid=hex::encode(Sha256::digest(der.as_bytes()));
 let msg=json!(["ALCHEMICAL-123R:v1",journal,0,zero,kid]).to_string();
 let a=Anchor{journal_id:journal.clone(),records:0,head:zero.clone(),key_id:kid,signature:hex::encode(sk.sign(msg.as_bytes()).to_bytes())};
 for (bytes,class,coord,offset) in [(vec![b'x';513],"RECORD_LIMIT","RESOURCE_BYTE",513),(b"{}\n".to_vec(),"NONCANONICAL_BYTES","RECORD_END",3),(vec![b'x';512],"NONCANONICAL_BYTES","EOF",513)]{
 let expected=Fault{classification:class,coordinate:coord,byte_offset:Some(offset),record_sequence:Some(1),preceding_digest:Some(zero.clone()),authority:"HOLD"};
 for cap in [1,7,64,511,512,513,4096]{
 assert_eq!(stream(BufReader::with_capacity(cap,Cursor::new(&bytes)),&a,der.as_bytes(),&journal,0),Err(expected.clone()));
 }
 assert_eq!(stream(Cursor::new(&bytes),&a,der.as_bytes(),&journal,0),Err(expected));
 }
 let pre=stream(Cursor::new(b""),&a,der.as_bytes(),&journal,1).unwrap_err();
 assert_eq!(pre,Fault{classification:"ANCHOR_STALE",coordinate:"PRE_ADMISSION",byte_offset:None,record_sequence:None,preceding_digest:None,authority:"HOLD"});
}
