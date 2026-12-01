use alchemical_145r::{Storage,Authorization,transact};
use alchemical_140r::{Envelope,Policy,Highwater,trust_id,digest,message};
use ed25519_dalek::{SigningKey,Signer,pkcs8::EncodePublicKey};
#[derive(Default)]
struct Mock{journal:Vec<u8>,intent:Vec<u8>,locked:bool,attempts:usize,reads:usize,fail:&'static str}
impl Storage for Mock{
 fn acquire(&mut self)->Result<(),()>{if self.locked{return Err(())}self.locked=true;Ok(())}
 fn journal(&mut self)->Result<Vec<u8>,()>{self.reads+=1;let mut b=self.journal.clone();if self.fail=="diverge"&&self.reads==2{b.push(0)}Ok(b)}
 fn create_intent(&mut self,b:&[u8])->Result<(),()>{if self.fail=="create"||!self.intent.is_empty(){return Err(())}self.intent=b.to_vec();Ok(())}
 fn sync_intent(&mut self)->Result<(),()>{if self.fail=="sync"{Err(())}else{Ok(())}}
 fn read_intent(&mut self)->Result<Vec<u8>,()>{if self.fail=="read"{return Err(())}let mut b=self.intent.clone();if self.fail=="bytes"{b.push(0)}Ok(b)}
 fn append(&mut self,b:&[u8])->Result<(),()>{self.attempts+=1;self.journal.extend_from_slice(b);Ok(())}
 fn sync_journal(&mut self)->Result<(),()>{if self.fail=="journal_sync"{Err(())}else{Ok(())}}
 fn release(&mut self)->Result<(),()>{self.locked=false;Ok(())}
}
#[test]
fn intent_gate(){
 let keys=[7,11,12,13,17].map(|n|SigningKey::from_bytes(&[n;32]));
 let ders=keys.iter().map(|k|k.verifying_key().to_public_key_der().unwrap()).collect::<Vec<_>>();
 let journal="ab".repeat(32);let zero="0".repeat(64);
 let p=Policy{journal:&journal,issuer:ders[0].as_bytes(),witnesses:[ders[1].as_bytes(),ders[2].as_bytes(),ders[3].as_bytes()]};
 let pin=Highwater{records:0,head:&zero};
 let mut e=Envelope{sequence:1,previous:zero.clone(),kind:"ISSUE".into(),challenge:"cd".repeat(32),seal:"ef".repeat(32),trust:trust_id(&p),signatures:vec![],digest:String::new()};
 e.signatures=vec![hex::encode(keys[0].sign(&message(&p,&e,"ISSUER")).to_bytes())];e.digest=digest(&p,&e);
 let signer=ders[4].as_bytes();let i=alchemical_144r::prepare(b"",&p,&pin,&zero,&e,signer).unwrap();
 let c=alchemical_144r::commitment(&i);let sig=keys[4].sign(&alchemical_144r::message(&i)).to_bytes();
 let a=Authorization{intent:&i,signature:&sig,signer,pin:&c};
 for (fail,class) in [("create","INTENT_CREATE_UNCERTAIN_HOLD"),("sync","INTENT_SYNC_UNCERTAIN_HOLD"),("read","INTENT_READ_HOLD"),("bytes","INTENT_BYTES_HOLD"),("diverge","PREAPPEND_DIVERGENCE_HOLD")]{
 let mut s=Mock{fail,..Default::default()};let f=transact(&mut s,&p,&pin,&zero,&e,&a).unwrap_err();
 assert_eq!(f.classification,class);assert!(!f.journal_attempted);assert_eq!(s.attempts,0);assert!(s.journal.is_empty());assert!(s.locked);
 }
 let mut s=Mock{fail:"journal_sync",..Default::default()};let f=transact(&mut s,&p,&pin,&zero,&e,&a).unwrap_err();assert!(f.journal_attempted);assert!(s.locked);assert_eq!(s.attempts,1);
 let mut s=Mock::default();let r=transact(&mut s,&p,&pin,&zero,&e,&a).unwrap();assert_eq!(r.state.head,e.digest);assert_eq!(s.attempts,1);assert!(!s.locked);assert!(!s.intent.is_empty());
}
