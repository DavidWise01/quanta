// ALCHEMICAL-131R — resource limits and observed precedence. .dlw
use alchemical_130r::{stream,RECORD_LIMIT,INVENTORY_LIMIT};
use alchemical_129r::{Anchor,LIMIT,admitted};
use ed25519_dalek::{SigningKey,Signer,pkcs8::EncodePublicKey};
use sha2::{Digest,Sha256};
use serde_json::json;
use std::io::{self,Read,BufRead,Cursor};
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
struct Broken{inner:Cursor<Vec<u8>>}
impl Read for Broken{fn read(&mut self,b:&mut[u8])->io::Result<usize>{if self.inner.position() as usize>=self.inner.get_ref().len(){Err(io::Error::new(io::ErrorKind::Other,"injected"))}else{self.inner.read(b)}}}
impl BufRead for Broken{
 fn fill_buf(&mut self)->io::Result<&[u8]>{if self.inner.position() as usize>=self.inner.get_ref().len(){Err(io::Error::new(io::ErrorKind::Other,"injected"))}else{self.inner.fill_buf()}}
 fn consume(&mut self,n:usize){self.inner.consume(n)}
}
#[test]
fn resource_boundaries(){
 let sk=SigningKey::from_bytes(&[7;32]);let der=sk.verifying_key().to_public_key_der().unwrap();
 let journal="ab".repeat(32);let zero="0".repeat(64);let kid=hash(der.as_bytes());
 let msg=json!(["ALCHEMICAL-123R:v1",journal,0,zero,kid]).to_string();
 let a=Anchor{journal_id:journal.clone(),records:0,head:zero.clone(),key_id:kid,signature:hex::encode(sk.sign(msg.as_bytes()).to_bytes())};
 let run=|b:Vec<u8>|stream(Cursor::new(b),&a,der.as_bytes(),&journal,0);
 assert_eq!(run(vec![b'x';RECORD_LIMIT]),Err("NONCANONICAL_BYTES"));
 assert_eq!(run(vec![b'x';RECORD_LIMIT+1]),Err("RECORD_LIMIT"));
 assert_eq!(run(vec![b'x';LIMIT+1]),Err("SNAPSHOT_INVALID"));
 assert_eq!(stream(Broken{inner:Cursor::new(vec![])},&a,der.as_bytes(),&journal,0),Err("READ_FAILURE"));
 assert_eq!(stream(Broken{inner:Cursor::new(b"{".to_vec())},&a,der.as_bytes(),&journal,0),Err("READ_FAILURE"));
 let mut bytes=Vec::new();let mut prev=zero;let trust="cd".repeat(32);let binding="ef".repeat(32);
 for seq in 1..=INVENTORY_LIMIT+1{
 let challenge=format!("{seq:064x}");
 let digest=hash(json!([seq,prev,"ISSUE",challenge,trust,binding]).to_string().as_bytes());
 let row=format!("{{\"seq\":{seq},\"prev\":\"{prev}\",\"kind\":\"ISSUE\",\"challenge\":\"{challenge}\",\"trust\":\"{trust}\",\"binding\":\"{binding}\",\"digest\":\"{digest}\"}}\n");
 assert!(row.len()<=RECORD_LIMIT);bytes.extend_from_slice(row.as_bytes());prev=digest;
 if seq==INVENTORY_LIMIT{
 assert!(bytes.len()<LIMIT);
 let s=run(bytes.clone()).unwrap();assert_eq!(s.records,seq as u64);
 assert_eq!(s,admitted(&bytes,&a,der.as_bytes(),&journal,0).unwrap());
 }
 }
 assert!(bytes.len()<LIMIT);
 assert_eq!(run(bytes.clone()),Err("INVENTORY_LIMIT"));
 assert!(admitted(&bytes,&a,der.as_bytes(),&journal,0).is_ok());
}
