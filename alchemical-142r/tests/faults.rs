// Synthetic storage failure qualification. .dlw
use alchemical_142r::{Storage,transact};
use alchemical_140r::{Envelope,Policy,Highwater,message,digest,trust_id};
use ed25519_dalek::{SigningKey,Signer,pkcs8::EncodePublicKey};
#[derive(Default)]
struct Mock{bytes:Vec<u8>,locked:bool,reads:usize,releases:usize,fail:&'static str}
impl Storage for Mock{
 fn acquire(&mut self)->Result<(),()>{if self.locked||self.fail=="acquire"{return Err(())}self.locked=true;Ok(())}
 fn snapshot(&mut self)->Result<Vec<u8>,()>{self.reads+=1;if (self.reads==1&&self.fail=="pre")||(self.reads==2&&self.fail=="post"){return Err(())}let mut b=self.bytes.clone();if self.reads==2&&self.fail=="bytes"{b.push(0)}Ok(b)}
 fn append(&mut self,b:&[u8])->Result<(),()>{if self.fail=="write"{self.bytes.extend_from_slice(&b[..b.len()/2]);return Err(())}self.bytes.extend_from_slice(b);Ok(())}
 fn sync(&mut self)->Result<(),()>{if self.fail=="sync"{Err(())}else{Ok(())}}
 fn named_snapshot(&mut self)->Result<Vec<u8>,()>{if self.fail=="named"{return Err(())}let mut b=self.bytes.clone();if self.fail=="replacement"{b.push(0)}Ok(b)}
 fn release(&mut self)->Result<(),()>{self.releases+=1;if self.fail=="release"{return Err(())}self.locked=false;Ok(())}
}
#[test]
fn quarantine_matrix(){
 let keys=[7,11,12,13].map(|n|SigningKey::from_bytes(&[n;32]));
 let ders=keys.iter().map(|k|k.verifying_key().to_public_key_der().unwrap()).collect::<Vec<_>>();
 let journal="ab".repeat(32);let zero="0".repeat(64);
 let p=Policy{journal:&journal,issuer:ders[0].as_bytes(),witnesses:[ders[1].as_bytes(),ders[2].as_bytes(),ders[3].as_bytes()]};
 let pin=Highwater{records:0,head:&zero};
 let mut e=Envelope{sequence:1,previous:zero.clone(),kind:"ISSUE".into(),challenge:"cd".repeat(32),seal:"ef".repeat(32),trust:trust_id(&p),signatures:vec![],digest:String::new()};
 e.signatures=vec![hex::encode(keys[0].sign(&message(&p,&e,"ISSUER")).to_bytes())];e.digest=digest(&p,&e);
 for (fail,class) in [("pre","PREWRITE_READ_HOLD"),("write","WRITE_UNCERTAIN_HOLD"),("sync","SYNC_UNCERTAIN_HOLD"),("post","POSTWRITE_READ_HOLD"),("bytes","POSTWRITE_BYTES_HOLD"),("named","POSTWRITE_PATH_HOLD"),("replacement","POSTWRITE_PATH_HOLD")]{
 let mut s=Mock{fail,..Default::default()};
 let f=transact(&mut s,&p,&pin,&zero,&e).unwrap_err();
 assert_eq!(f.classification,class);assert_eq!(f.lock,"RETAIN_REQUIRED");assert!(s.locked);assert_eq!(s.releases,0);
 assert_eq!(transact(&mut s,&p,&pin,&zero,&e).unwrap_err().classification,"LOCK_HOLD");
 }
 let mut s=Mock{fail:"release",..Default::default()};
 let f=transact(&mut s,&p,&pin,&zero,&e).unwrap_err();assert_eq!(f.lock,"UNKNOWN");assert_eq!(f.classification,"UNLOCK_UNCERTAIN_HOLD");assert_eq!(s.releases,1);
 let mut s=Mock::default();let f=transact(&mut s,&p,&pin,"stale",&e).unwrap_err();assert_eq!(f.classification,"STALE_HEAD");assert!(!s.locked);assert!(s.bytes.is_empty());
 let r=transact(&mut s,&p,&pin,&zero,&e).unwrap();assert_eq!(r.state.head,e.digest);assert!(!s.locked);assert_eq!(r.authority,"HOLD");
}
