use alchemical_125r::{extension,Anchor,LIMIT,AUTHORITY};
use ed25519_dalek::{SigningKey,Signer,pkcs8::EncodePublicKey};
use serde_json::json;
use sha2::{Digest,Sha256};
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
fn record(seq:u64,prev:&str,kind:&str,c:&str)->(String,String){
 let trust="cd".repeat(32);let binding="ef".repeat(32);
 let digest=hash(json!([seq,prev,kind,c,trust,binding]).to_string().as_bytes());
 let line=json!({"seq":seq,"prev":prev,"kind":kind,"challenge":c,"trust":trust,"binding":binding,"digest":digest}).to_string()+"\n";
 (line,digest)
}
#[test]
fn ancestry_cases(){
 let sk=SigningKey::from_bytes(&[7;32]);
 let der=sk.verifying_key().to_public_key_der().unwrap();
 let key_id=hash(der.as_bytes());let journal="ab".repeat(32);let zero="0".repeat(64);let c="11".repeat(32);
 let (first,head)=record(1,&zero,"ISSUE",&c);
 let (second,tip)=record(2,&head,"CONSUME",&c);
 let msg=json!(["ALCHEMICAL-123R:v1",journal,1,head,key_id]).to_string();
 let mut a=Anchor{journal_id:journal.clone(),records:1,head:head.clone(),key_id,signature:hex::encode(sk.sign(msg.as_bytes()).to_bytes())};
 let verify=|b:&[u8],a:&Anchor,min:u64|extension(b,a,der.as_bytes(),&journal,min);
 assert_eq!(verify(first.as_bytes(),&a,1).unwrap().extension,0);
 let both=first.clone()+&second;
 let m=verify(both.as_bytes(),&a,1).unwrap();assert_eq!(m.extension,1);assert_eq!(m.head,tip);assert_eq!(m.snapshot_sha256,hash(both.as_bytes()));
 assert_eq!(verify(b"",&a,1),Err("ROLLBACK_DETECTED"));
 let (fork,_)=record(1,&zero,"ISSUE",&"22".repeat(32));
 assert_eq!(verify(fork.as_bytes(),&a,1),Err("DIVERGENT_PREFIX"));
 assert_eq!(verify(first.as_bytes(),&a,2),Err("ANCHOR_STALE"));
 assert_eq!(verify(first.trim_end().as_bytes(),&a,1),Err("JOURNAL_INVALID"));
 let (dup,_)=record(3,&tip,"CONSUME",&c);
 assert_eq!(verify((both+&dup).as_bytes(),&a,1),Err("JOURNAL_INVALID"));
 assert_eq!(verify(&vec![0;LIMIT+1],&a,1),Err("SNAPSHOT_INVALID"));
 a.signature="00".repeat(64);
 assert_eq!(verify(first.as_bytes(),&a,1),Err("ANCHOR_INVALID"));
 assert_eq!(AUTHORITY,"HOLD");
}
