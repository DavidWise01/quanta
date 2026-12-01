// ALCHEMICAL-170R — guarded fixture persistence, never grants operational authority. .dlw
#![cfg(unix)]
use alchemical_169r::{Policy,Anchor,Entry,State,LIMIT,replay,prepare};
use std::{fs::{self,File,OpenOptions},io::{Read,Write},path::Path,os::unix::fs::{MetadataExt,OpenOptionsExt}};
fn same(a:&fs::Metadata,b:&fs::Metadata)->bool{a.is_file()&&b.is_file()&&a.nlink()==1&&b.nlink()==1&&a.dev()==b.dev()&&a.ino()==b.ino()}
fn read(f:&File)->Result<Vec<u8>,&'static str>{
 let mut b=Vec::new();f.take((LIMIT+1) as u64).read_to_end(&mut b).map_err(|_|"READ_HOLD")?;
 if b.len()>LIMIT{return Err("JOURNAL_LIMIT")}Ok(b)
}
fn checked(path:&Path)->Result<File,&'static str>{
 let m=fs::symlink_metadata(path).map_err(|_|"IDENTITY_HOLD")?;
 if !m.is_file()||m.nlink()!=1{return Err("IDENTITY_HOLD")}
 let f=OpenOptions::new().read(true).append(true).open(path).map_err(|_|"OPEN_HOLD")?;
 if !same(&m,&f.metadata().map_err(|_|"IDENTITY_HOLD")?){return Err("IDENTITY_HOLD")}Ok(f)
}
fn matches(path:&Path,f:&File)->Result<(),&'static str>{
 if !same(&fs::symlink_metadata(path).map_err(|_|"IDENTITY_HOLD")?,&f.metadata().map_err(|_|"IDENTITY_HOLD")?){return Err("IDENTITY_HOLD")}Ok(())
}
// Caller must supply an isolated fixture directory; all cooperating writers must honor the lock.
// Any failure after lock acquisition retains the lock. No rollback or automatic reclamation.
pub fn append_fixture(root:&Path,p:&Policy,a:&Anchor,expected_head:&str,e:&Entry)->Result<State,&'static str>{
 let root=fs::canonicalize(root).map_err(|_|"ROOT_HOLD")?;
 let jp=root.join("qualification.jsonl");let lp=root.join("qualification.lock");
 let dir=File::open(&root).map_err(|_|"ROOT_HOLD")?;
 let mut lock=OpenOptions::new().write(true).create_new(true).mode(0o600).open(&lp).map_err(|_|"LOCK_HOLD")?;
 lock.write_all(expected_head.as_bytes()).map_err(|_|"LOCK_WRITE_HOLD")?;
 lock.sync_all().map_err(|_|"LOCK_SYNC_HOLD")?;dir.sync_all().map_err(|_|"DIRECTORY_SYNC_HOLD")?;
 let mut f=checked(&jp)?;let before=read(&f)?;
 let row=prepare(&before,p,a,expected_head,e)?;
 let reread=checked(&jp)?;matches(&jp,&f)?;
 if read(&reread)?!=before{return Err("CONCURRENT_CHANGE_HOLD")}
 f.write_all(&row).map_err(|_|"APPEND_HOLD")?;
 f.sync_all().map_err(|_|"SYNC_HOLD")?;
 matches(&jp,&f)?;
 let mut expected=before;expected.extend_from_slice(&row);
 if read(&checked(&jp)?)?!=expected{return Err("POSTWRITE_HOLD")}
 let state=replay(&expected,p,&Anchor{count:e.sequence,head:&e.head})?;
 if state.count!=e.sequence||state.head!=e.head{return Err("POSTWRITE_HOLD")}
 matches(&lp,&lock)?;
 fs::remove_file(&lp).map_err(|_|"LOCK_RELEASE_HOLD")?;
 dir.sync_all().map_err(|_|"RELEASE_SYNC_UNCERTAIN")?;
 Ok(state)
}
