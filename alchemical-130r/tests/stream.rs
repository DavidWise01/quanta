use alchemical_130r::{stream,RECORD_LIMIT,AUTHORITY};
use alchemical_129r::{admitted,Anchor};
use ed25519_dalek::{SigningKey,Signer,pkcs8::EncodePublicKey};
use sha2::{Digest,Sha256};
use serde_json::json;
use std::io::{BufReader,Cursor};
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
fn row(seq:u64,prev:&str,kind:&str,c:&str)->(String,String){
 let t="cd".repeat(32);let b="ef".repeat(32);
 let d=hash(json!([seq,prev,kind,c,t,b]).to_string().as_bytes());
 (format!("{{\"seq\":{seq},\"prev\":\"{prev}\",\"kind\":\"{kind}\",\"challenge\":\"{c}\",\"trust\":\"{t}\",\"binding\":\"{b}\",\"digest\":\"{d}\"}}\n"),d)
}
#[test]
fn chunk_parity(){
 let sk=SigningKey::from_bytes(&[7;32]);let der=sk.verifying_key().to_public_key_der().unwrap();
 let journal="ab".repeat(32);let kid=hash(der.as_bytes());let zero="0".repeat(64);let c="11".repeat(32);
 let (r1,h1)=row(1,&zero,"ISSUE",&c);let (r2,h2)=row(2,&h1,"CONSUME",&c);
 let msg=json!(["ALCHEMICAL-123R:v1",journal,1,h1,kid]).to_string();
 let a=Anchor{journal_id:journal.clone(),records:1,head:h1,key_id:kid,signature:hex::encode(sk.sign(msg.as_bytes()).to_bytes())};
 let full=r1.clone()+&r2;
 let expected=admitted(full.as_bytes(),&a,der.as_bytes(),&journal,1).unwrap();
 for capacity in [1,2,7,31,64,127,512,4096]{
 let actual=stream(BufReader::with_capacity(capacity,Cursor::new(full.as_bytes())),&a,der.as_bytes(),&journal,1).unwrap();
 assert_eq!(actual,expected,"chunk {capacity}");
 }
 let (dup,_)=row(3,&h2,"CONSUME",&c);
 let replay=full.clone()+&dup;
 assert_eq!(stream(Cursor::new(replay.as_bytes()),&a,der.as_bytes(),&journal,1),Err("JOURNAL_INVALID"));
 assert_eq!(stream(Cursor::new(full.trim_end().as_bytes()),&a,der.as_bytes(),&journal,1),Err("NONCANONICAL_BYTES"));
 assert_eq!(stream(Cursor::new(vec![b'x';RECORD_LIMIT+1]),&a,der.as_bytes(),&journal,1),Err("RECORD_LIMIT"));
 assert_eq!(stream(Cursor::new(b""),&a,der.as_bytes(),&journal,1),Err("ROLLBACK_DETECTED"));
 assert_eq!(AUTHORITY,"HOLD");
}
