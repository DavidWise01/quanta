#![cfg(unix)]
use alchemical_146r::Native;
use alchemical_145r::Storage;
use std::{fs,path::PathBuf};
struct Temp(PathBuf);
impl Temp{fn new()->Self{let p=std::env::temp_dir().join(format!("neon146-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir(&p).unwrap();fs::write(p.join("journal.jsonl"),b"").unwrap();Self(p)}}
impl Drop for Temp{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
#[test]
fn interrupted_owner_retained(){
 let t=Temp::new();let c="ab".repeat(32);
 let mut a=Native::new(&t.0,&c).unwrap();a.acquire().unwrap();
 a.create_intent(b"synthetic intent").unwrap();a.sync_intent().unwrap();
 assert_eq!(a.read_intent().unwrap(),b"synthetic intent");
 assert!(a.create_intent(b"replacement").is_err());
 drop(a);
 assert!(t.0.join("transaction.lock").exists());
 let mut b=Native::new(&t.0,&c).unwrap();assert!(b.acquire().is_err());
 assert!(fs::read(t.0.join("journal.jsonl")).unwrap().is_empty());
}
#[test]
fn replaced_named_journal_rejected(){
 let t=Temp::new();let mut a=Native::new(&t.0,&"cd".repeat(32)).unwrap();a.acquire().unwrap();
 fs::rename(t.0.join("journal.jsonl"),t.0.join("old")).unwrap();
 fs::write(t.0.join("journal.jsonl"),b"").unwrap();
 assert!(a.journal().is_err());assert!(t.0.join("transaction.lock").exists());
}
#[test]
fn hardlink_rejected(){
 let t=Temp::new();fs::hard_link(t.0.join("journal.jsonl"),t.0.join("alias")).unwrap();
 let mut a=Native::new(&t.0,&"ef".repeat(32)).unwrap();assert!(a.acquire().is_err());
 assert!(t.0.join("transaction.lock").exists());
}
