#![cfg(unix)]
// ALCHEMICAL-152R test-only — dual evidence native admission. .dlw

use alchemical_140r::{Envelope,Policy,Highwater,prepare_append};
use alchemical_145r::{Storage,Authorization,Receipt,Failure};
use alchemical_146r::Native;
use alchemical_149r::{APPEND_LIMIT,observe_prefix};
use std::{fs::{self,File,OpenOptions},io::{Read,Write,Seek,SeekFrom},path::{Path,PathBuf},os::unix::fs::{MetadataExt,OpenOptionsExt}};
pub const AUTHORITY:&str="HOLD";
fn identity(f:&File,p:&Path)->Result<(),()>{
 let a=f.metadata().map_err(|_|())?;let b=fs::symlink_metadata(p).map_err(|_|())?;
 if !a.is_file()||!b.is_file()||a.dev()!=b.dev()||a.ino()!=b.ino()||a.nlink()!=1||b.nlink()!=1{return Err(())}Ok(())
}
struct Dual{
 native:Native,root:PathBuf,path:PathBuf,expected:Vec<u8>,side:Option<File>,verified:bool, cut: Option<fn(&'static str)>
}
impl Dual{
 fn checkpoint(&self,name:&'static str){if let Some(c)=self.cut{c(name)}}
 fn check_side(&mut self)->Result<(),()>{
 let f=self.side.as_mut().ok_or(())?;
 identity(f,&self.path)?;
 f.seek(SeekFrom::Start(0)).map_err(|_|())?;
 let mut b=Vec::new();f.take((APPEND_LIMIT+1) as u64).read_to_end(&mut b).map_err(|_|())?;
 identity(f,&self.path)?;
 if b!=self.expected{return Err(())}Ok(())
 }
}
impl Storage for Dual{
 fn acquire(&mut self)->Result<(),()>{self.native.acquire()?;self.checkpoint("lock");Ok(())}
 fn journal(&mut self)->Result<Vec<u8>,()>{self.native.journal()}
 fn create_intent(&mut self,b:&[u8])->Result<(),()>{
 self.native.create_intent(b)?;self.checkpoint("intent");
 let f=OpenOptions::new().read(true).write(true).create_new(true).mode(0o600).open(&self.path).map_err(|_|())?;
 self.side=Some(f);self.side.as_mut().ok_or(())?.write_all(&self.expected).map_err(|_|())?;self.checkpoint("sidecar");Ok(())
 }
 fn sync_intent(&mut self)->Result<(),()>{
 self.native.sync_intent()?;self.checkpoint("intent_sync");
 let f=self.side.as_ref().ok_or(())?;identity(f,&self.path)?;
 f.sync_all().map_err(|_|())?;
 File::open(&self.root).and_then(|d|d.sync_all()).map_err(|_|())?;self.checkpoint("sidecar_sync");Ok(())
 }
 fn read_intent(&mut self)->Result<Vec<u8>,()>{
 let b=self.native.read_intent()?;self.check_side()?;if !self.verified{self.checkpoint("evidence_read");}self.verified=true;Ok(b)
 }
 fn append(&mut self,b:&[u8])->Result<(),()>{
 if !self.verified||b!=self.expected{return Err(())}
 self.check_side()?;
 let n=std::env::var("NEON152_BYTES").map_err(|_|())?.parse::<usize>().map_err(|_|())?;
 if n==0||n>=b.len(){return Err(())}
 let mut fragment=b[..n].to_vec();
 if std::env::var("NEON152_CORRUPT").ok().as_deref()==Some("1"){fragment[n-1]^=1;}
 self.native.append(&fragment)?;
 self.checkpoint("fragment");
 Err(())
 }
 fn sync_journal(&mut self)->Result<(),()>{self.native.sync_journal()?;self.checkpoint("journal_sync");Ok(())}
 fn release(&mut self)->Result<(),()>{self.check_side()?;self.native.release()}
}
fn failure(c:&'static str)->Failure{Failure{classification:c,lock:"NOT_ACQUIRED",journal_attempted:false,authority:AUTHORITY}}
// A read-only preflight derives the row. The inherited transaction rechecks
// the signed intent and exact journal state under its exclusive lock.
fn transact_with_checkpoint(root:&Path,before:&[u8],p:&Policy,pin:&Highwater,head:&str,e:&Envelope,a:&Authorization,cut:Option<fn(&'static str)>)->Result<Receipt,Failure>{
 alchemical_144r::verify(a.intent,a.signature,a.signer,a.pin,before,p,pin,head,e).map_err(failure)?;
 let row=prepare_append(before,p,pin,head,e).map_err(failure)?;
 if row.len()>APPEND_LIMIT{return Err(failure("APPEND_EVIDENCE_LIMIT"))}
 let root=fs::canonicalize(root).map_err(|_|failure("ROOT_INVALID"))?;
 let native=Native::new(&root,a.pin).map_err(|_|failure("ROOT_INVALID"))?;
 let path=root.join(format!("append-{}.bin",a.pin));
 let mut s=Dual{native,root,path,expected:row,side:None,verified:false,cut};
 alchemical_145r::transact(&mut s,p,pin,head,e,a)
}
// Read-only recovery from supplied retained bytes. No lock reclamation.
use alchemical_149r::observe_disk;

use ed25519_dalek::{SigningKey,Signer,pkcs8::EncodePublicKey};
use alchemical_140r::{trust_id,digest,message};
use std::{process::{Command,Stdio},io::{BufRead,BufReader},time::Duration};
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


fn stop(name:&'static str){if name=="fragment"{println!("CUT:fragment");std::io::stdout().flush().unwrap();loop{std::thread::park()}}}
#[test]
fn crash_child(){
 let Ok(root)=std::env::var("NEON152_ROOT") else{return};
 fixture(|p,pin,e,a|{let _=transact_with_checkpoint(&PathBuf::from(root),b"",p,pin,pin.head,e,a,Some(stop));});
}
struct Temp(PathBuf);
impl Drop for Temp{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
#[test]
fn torn_matrix(){
 fixture(|p,pin,e,a|{
 let row=prepare_append(b"",p,pin,pin.head,e).unwrap();
 let mut cuts=vec![1,2,row.len()/4,row.len()/2,row.len()*3/4,row.len()-2,row.len()-1];
 cuts.sort_unstable();cuts.dedup();
 for n in cuts{for corrupt in [false,true]{
 let root=Temp(std::env::temp_dir().join(format!("neon152-{}-{n}-{corrupt}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos())));
 fs::create_dir(&root.0).unwrap();let jp=root.0.join("journal.jsonl");fs::write(&jp,b"").unwrap();
 let mut child=Command::new(std::env::current_exe().unwrap()).args(["--exact","crash_child","--nocapture"]).env("NEON152_ROOT",&root.0).env("NEON152_BYTES",n.to_string()).env("NEON152_CORRUPT",if corrupt{"1"}else{"0"}).stdout(Stdio::piped()).spawn().unwrap();
 let stdout=child.stdout.take().unwrap();let(tx,rx)=std::sync::mpsc::channel();
 let reader=std::thread::spawn(move||{for line in BufReader::new(stdout).lines().map_while(Result::ok){if line.contains("CUT:fragment"){let _=tx.send(());break}}});
 let marker=rx.recv_timeout(Duration::from_secs(20));let killed=child.kill();let status=child.wait().unwrap();reader.join().unwrap();
 assert!(marker.is_ok());assert!(killed.is_ok());assert!(!status.success());
 let bytes=fs::read(&jp).unwrap();assert_eq!(bytes.len(),n);
 let mut expected=row[..n].to_vec();if corrupt{expected[n-1]^=1;}assert_eq!(bytes,expected);
 let obs=observe_disk(&root.0,a.signer,a.pin,p,pin).unwrap();
 assert_eq!(obs.classification,if corrupt{"DIVERGENT_HISTORY"}else{"PARTIAL_APPEND_MATCH"});
 assert_eq!(obs.matching_prefix_bytes,if corrupt{None}else{Some(n)});assert_eq!(obs.authority,"HOLD");
 assert_eq!(fs::read(&jp).unwrap(),bytes);assert_eq!(fs::read(root.0.join(format!("append-{}.bin",a.pin))).unwrap(),row);
 assert!(root.0.join("transaction.lock").exists());
 let mut retry=Native::new(&root.0,a.pin).unwrap();assert!(retry.acquire().is_err());
 }}
 });
}
