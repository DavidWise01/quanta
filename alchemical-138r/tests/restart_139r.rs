// ALCHEMICAL-139R — structural recovery and authentication gap. .dlw
use alchemical_138r::{append,inspect,replay,Wire};
use alchemical_136r::Entry;
use sha2::{Digest,Sha256};
use serde_json::json;
use std::{fs,io::Write,path::PathBuf};
fn entry(sequence:u64,previous:&str,kind:&'static str,challenge:&str,seal:&str,trust:&str)->Entry{
 let digest=hex::encode(Sha256::digest(json!(["ALCHEMICAL-136R:entry:v1",sequence,previous,kind,challenge,seal,trust]).to_string().as_bytes()));
 Entry{sequence,previous:previous.into(),kind,challenge:challenge.into(),seal:seal.into(),trust:trust.into(),digest}
}
struct Temp(PathBuf);
impl Drop for Temp{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
#[test]
fn restart_and_adversarial(){
 let dir=Temp(std::env::temp_dir().join(format!("neon139-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos())));
 fs::create_dir(&dir.0).unwrap();
 let path=dir.0.join("journal");let lock=dir.0.join("lock");
 fs::write(&path,b"").unwrap();
 let zero="0".repeat(64);let c="11".repeat(32);let seal="22".repeat(32);let trust="33".repeat(32);
 let issue=entry(1,&zero,"ISSUE",&c,&seal,&trust);
 let first=append(&path,&lock,&zero,&issue).unwrap();
 assert_eq!(first.records,1);assert_eq!(first.consumed(&c),Some(false));
 assert_eq!(inspect(&path).unwrap(),first);
 let before=fs::read(&path).unwrap();
 assert_eq!(append(&path,&lock,&zero,&issue),Err("STALE_HEAD"));
 assert_eq!(fs::read(&path).unwrap(),before);
 fs::write(&lock,b"competing owner").unwrap();
 assert_eq!(append(&path,&lock,&issue.digest,&issue),Err("LOCK_HOLD"));
 assert_eq!(fs::read(&lock).unwrap(),b"competing owner");
 fs::remove_file(&lock).unwrap();
 // Negative security control: no witness signatures were produced.
 let forged=entry(2,&issue.digest,"CONSUME",&c,&seal,&trust);
 let second=append(&path,&lock,&issue.digest,&forged).unwrap();
 assert_eq!(second.consumed(&c),Some(true));
 assert_eq!(inspect(&path).unwrap(),second);
 let stable=fs::read(&path).unwrap();
 let repeat=entry(3,&forged.digest,"CONSUME",&c,&seal,&trust);
 assert_eq!(append(&path,&lock,&forged.digest,&repeat),Err("CHALLENGE_CONSUMED"));
 let reissue=entry(3,&forged.digest,"ISSUE",&c,&seal,&trust);
 assert_eq!(append(&path,&lock,&forged.digest,&reissue),Err("CHALLENGE_REUSE"));
 assert_eq!(fs::read(&path).unwrap(),stable);
 let mut corrupt=Wire::from(&forged);corrupt.digest=zero.clone();
 let mut bad=before.clone();bad.extend(serde_json::to_vec(&corrupt).unwrap());bad.push(10);
 assert_eq!(replay(&bad),Err("ANCESTRY_INVALID"));
 let mut torn=stable.clone();torn.pop();
 assert_eq!(replay(&torn),Err("TORN_TAIL_HOLD"));
 fs::OpenOptions::new().append(true).open(&path).unwrap().write_all(b"{").unwrap();
 assert_eq!(append(&path,&lock,&forged.digest,&repeat),Err("TORN_TAIL_HOLD"));
 assert!(lock.exists());
 // Structural integrity alone permits an unauthenticated but consistent history.
 assert_eq!(replay(&stable).unwrap().consumed(&c),Some(true));
}
