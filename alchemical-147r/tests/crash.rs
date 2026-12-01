#![cfg(unix)]
// ALCHEMICAL-147R — real subprocess termination, not power loss. .dlw
use alchemical_146r::Native;
use alchemical_145r::{Storage,Authorization,transact};
use alchemical_140r::{Envelope,Policy,Highwater,trust_id,digest,message,prepare_append};
use ed25519_dalek::{SigningKey,Signer,pkcs8::EncodePublicKey};
use std::{fs,path::PathBuf,process::{Command,Stdio},io::{BufRead,BufReader,Write},time::Duration};
struct Cut{inner:Native,at:String}
impl Cut{
 fn checkpoint(&self,name:&str){
 if self.at==name{
 println!("CUT:{name}");std::io::stdout().flush().unwrap();
 loop{std::thread::park();}
 }
 }
}
impl Storage for Cut{
 fn acquire(&mut self)->Result<(),()>{self.inner.acquire()?;self.checkpoint("lock");Ok(())}
 fn journal(&mut self)->Result<Vec<u8>,()>{self.inner.journal()}
 fn create_intent(&mut self,b:&[u8])->Result<(),()>{self.inner.create_intent(b)?;self.checkpoint("intent");Ok(())}
 fn sync_intent(&mut self)->Result<(),()>{self.inner.sync_intent()?;self.checkpoint("intent_sync");Ok(())}
 fn read_intent(&mut self)->Result<Vec<u8>,()>{self.inner.read_intent()}
 fn append(&mut self,b:&[u8])->Result<(),()>{self.inner.append(b)?;self.checkpoint("append");Ok(())}
 fn sync_journal(&mut self)->Result<(),()>{self.inner.sync_journal()?;self.checkpoint("journal_sync");Ok(())}
 fn release(&mut self)->Result<(),()>{self.inner.release()}
}
fn fixture(f:impl FnOnce(&Policy,&Highwater,&Envelope,&Authorization)){
 let keys=[7,11,12,13,17].map(|n|SigningKey::from_bytes(&[n;32]));
 let ders=keys.iter().map(|k|k.verifying_key().to_public_key_der().unwrap()).collect::<Vec<_>>();
 let journal="ab".repeat(32);let zero="0".repeat(64);
 let p=Policy{journal:&journal,issuer:ders[0].as_bytes(),witnesses:[ders[1].as_bytes(),ders[2].as_bytes(),ders[3].as_bytes()]};
 let pin=Highwater{records:0,head:&zero};
 let mut e=Envelope{sequence:1,previous:zero.clone(),kind:"ISSUE".into(),challenge:"cd".repeat(32),seal:"ef".repeat(32),trust:trust_id(&p),signatures:vec![],digest:String::new()};
 e.signatures=vec![hex::encode(keys[0].sign(&message(&p,&e,"ISSUER")).to_bytes())];e.digest=digest(&p,&e);
 let signer=ders[4].as_bytes();let i=alchemical_144r::prepare(b"",&p,&pin,&zero,&e,signer).unwrap();
 let c=alchemical_144r::commitment(&i);let sig=keys[4].sign(&alchemical_144r::message(&i)).to_bytes();
 f(&p,&pin,&e,&Authorization{intent:&i,signature:&sig,signer,pin:&c});
}
#[test]
fn crash_child(){
 let Ok(root)=std::env::var("NEON147_ROOT") else{return};
 let at=std::env::var("NEON147_CUT").unwrap();
 fixture(|p,pin,e,a|{
 let mut s=Cut{inner:Native::new(&PathBuf::from(root),a.pin).unwrap(),at};
 transact(&mut s,p,pin,pin.head,e,a).unwrap();
 });
}
struct Temp(PathBuf);
impl Drop for Temp{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
#[test]
fn process_crash_matrix(){
 for at in ["lock","intent","intent_sync","append","journal_sync"]{
 let root=Temp(std::env::temp_dir().join(format!("neon147-{}-{at}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos())));
 fs::create_dir(&root.0).unwrap();fs::write(root.0.join("journal.jsonl"),b"").unwrap();
 let mut child=Command::new(std::env::current_exe().unwrap()).args(["--exact","crash_child","--nocapture"]).env("NEON147_ROOT",&root.0).env("NEON147_CUT",at).stdout(Stdio::piped()).spawn().unwrap();
 let stdout=child.stdout.take().unwrap();let (tx,rx)=std::sync::mpsc::channel();
 let reader=std::thread::spawn(move||{for line in BufReader::new(stdout).lines().map_while(Result::ok){if let Some(c)=line.find("CUT:"){let _=tx.send(line[c..].to_owned());break}}});
 let marker=rx.recv_timeout(Duration::from_secs(20));
 let killed=child.kill();let status=child.wait().unwrap();reader.join().unwrap();
 assert_eq!(marker.unwrap(),format!("CUT:{at}"));assert!(killed.is_ok());assert!(!status.success());
 fixture(|p,pin,e,a|{
 let b=fs::read(root.0.join("journal.jsonl")).unwrap();
 let row=prepare_append(b"",p,pin,pin.head,e).unwrap();
 assert!(root.0.join("transaction.lock").exists());
 let mut retry=Native::new(&root.0,a.pin).unwrap();assert!(retry.acquire().is_err());
 let intent=root.0.join(format!("intent-{}.json",a.pin));
 assert_eq!(intent.exists(),at!="lock");
 let obs=alchemical_144r::reconcile(a.intent,a.signature,a.signer,a.pin,b"",Some(&b),p,pin,pin.head,e).unwrap();
 if at=="append"||at=="journal_sync"{assert_eq!(b,row);assert_eq!(obs.classification,"SUCCESSOR_MATCH");}
 else{assert!(b.is_empty());assert_eq!(obs.classification,"PRESTATE_MATCH");}
 assert_eq!(obs.authority,"HOLD");
 });
 }
}
