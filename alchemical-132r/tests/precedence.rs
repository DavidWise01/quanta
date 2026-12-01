use alchemical_132r::stream;
use alchemical_129r::{Anchor,LIMIT};
use ed25519_dalek::{SigningKey,Signer,pkcs8::EncodePublicKey};
use sha2::{Digest,Sha256};
use serde_json::json;
use std::io::{BufReader,Cursor};
#[test]
fn first_fault_chunk_independence(){
 let sk=SigningKey::from_bytes(&[7;32]);let der=sk.verifying_key().to_public_key_der().unwrap();
 let journal="ab".repeat(32);let zero="0".repeat(64);let kid=hex::encode(Sha256::digest(der.as_bytes()));
 let msg=json!(["ALCHEMICAL-123R:v1",journal,0,zero,kid]).to_string();
 let a=Anchor{journal_id:journal.clone(),records:0,head:zero,key_id:kid,signature:hex::encode(sk.sign(msg.as_bytes()).to_bytes())};
 let huge=vec![b'x';LIMIT+1];
 let malformed=b"{}\n".to_vec();
 let long=vec![b'x';513];
 let partial=vec![b'x';512];
 for (bytes,expected) in [(&huge,"RECORD_LIMIT"),(&malformed,"NONCANONICAL_BYTES"),(&long,"RECORD_LIMIT"),(&partial,"NONCANONICAL_BYTES")]{
 for cap in [1,7,64,511,512,513,4096]{
 assert_eq!(stream(BufReader::with_capacity(cap,Cursor::new(bytes)),&a,der.as_bytes(),&journal,0),Err(expected),"chunk {cap}");
 }
 assert_eq!(stream(Cursor::new(bytes),&a,der.as_bytes(),&journal,0),Err(expected));
 }
}
