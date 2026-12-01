#![cfg(unix)]
// ALCHEMICAL-151R — dual evidence process termination. .dlw
use alchemical_145r::Authorization;
use alchemical_140r::{Envelope,Policy,Highwater,trust_id,digest,message,prepare_append};
use ed25519_dalek::{SigningKey,Signer,pkcs8::EncodePublicKey};
use std::{fs,path::PathBuf,process::{Command,Stdio},io::{BufRead,BufReader,Write},time::Duration};
fn checkpoint(name:&'static str){
 if std::env::var("NEON151_CUT").ok().as_deref()==Some(name){
 println!("CUT:{name}");std::io::stdout().flush().unwrap();loop{std::thread::park();}
 }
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
 let Ok(root)=std::env::var("NEON151_ROOT") else{return};
 fixture(|p,pin,e,a|{
 alchemical_151r::transact_with_checkpoint(&PathBuf::from(root),b"",p,pin,pin.head,e,a,Some(checkpoint)).unwrap();
 });
}
struct Temp(PathBuf);
impl Drop for Temp{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
#[test]
fn dual_crash_matrix(){
 for (idx,at) in ["lock","intent","sidecar","intent_sync","sidecar_sync","evidence_read","append","journal_sync"].iter().enumerate(){
 let root=Temp(std::env::temp_dir().join(format!("neon151-{}-{at}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos())));
 fs::create_dir(&root.0).unwrap();fs::write(root.0.join("journal.jsonl"),b"").unwrap();
 let mut child=Command::new(std::env::current_exe().unwrap()).args(["--exact","crash_child","--nocapture"]).env("NEON151_ROOT",&root.0).env("NEON151_CUT",at).stdout(Stdio::piped()).spawn().unwrap();
 let stdout=child.stdout.take().unwrap();let (tx,rx)=std::sync::mpsc::channel();
 let reader=std::thread::spawn(move||{for line in BufReader::new(stdout).lines().map_while(Result::ok){if let Some(c)=line.find("CUT:"){let _=tx.send(line[c..].to_owned());break}}});
 let marker=rx.recv_timeout(Duration::from_secs(20));let killed=child.kill();let status=child.wait().unwrap();reader.join().unwrap();
 assert_eq!(marker.unwrap(),format!("CUT:{at}"));assert!(killed.is_ok());assert!(!status.success());
 fixture(|p,pin,e,a|{
 let jp=root.0.join("journal.jsonl");let b=fs::read(&jp).unwrap();
 let ip=root.0.join(format!("intent-{}.json",a.pin));let ap=root.0.join(format!("append-{}.bin",a.pin));
 assert!(root.0.join("transaction.lock").exists());
 assert_eq!(ip.exists(),idx>=1);assert_eq!(ap.exists(),idx>=2);
 let row=prepare_append(b"",p,pin,pin.head,e).unwrap();
 if idx<6{assert!(b.is_empty())}else{assert_eq!(b,row)}
 if idx>=2{
 let obs=alchemical_151r::observe_disk(&root.0,a.signer,a.pin,p,pin).unwrap();
 assert_eq!(obs.classification,if idx<6{"PRESTATE_MATCH"}else{"SUCCESSOR_MATCH"});assert_eq!(obs.authority,"HOLD");
 }else{assert!(alchemical_151r::observe_disk(&root.0,a.signer,a.pin,p,pin).is_err())}
 assert_eq!(fs::read(&jp).unwrap(),b);
 let retry=alchemical_151r::transact_with_checkpoint(&root.0,b"",p,pin,pin.head,e,a,None).unwrap_err();assert_eq!(retry.classification,"LOCK_HOLD");
 });
 }
}
