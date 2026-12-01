// ALCHEMICAL-173R — guarded fixture persistence, never grants operational authority. .dlw
#![cfg(unix)]
use alchemical_169r::{Policy,Anchor,Entry,State,LIMIT,replay};
use alchemical_171r::{plan,commitment,observe,Class};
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
pub fn append_fixture(root:&Path,p:&Policy,a:&Anchor,expected_head:&str,e:&Entry,external_pin:&str,checkpoint:&mut dyn FnMut(&str))->Result<State,&'static str>{
 let root=fs::canonicalize(root).map_err(|_|"ROOT_HOLD")?;
 let jp=root.join("qualification.jsonl");let lp=root.join("qualification.lock");
 let dir=File::open(&root).map_err(|_|"ROOT_HOLD")?;
 let mut lock=OpenOptions::new().write(true).create_new(true).mode(0o600).open(&lp).map_err(|_|"LOCK_HOLD")?;
 lock.write_all(expected_head.as_bytes()).map_err(|_|"LOCK_WRITE_HOLD")?;
 lock.sync_all().map_err(|_|"LOCK_SYNC_HOLD")?;dir.sync_all().map_err(|_|"DIRECTORY_SYNC_HOLD")?;checkpoint("LOCK");
 let mut f=checked(&jp)?;let before=read(&f)?;
 let (intent,row)=plan(&before,p,a,expected_head,e)?;
 if commitment(&intent)!=external_pin{return Err("INTENT_PIN_MISMATCH")}
 // Separate create-only sidecars: a crash between creations leaves evidence and lock.
 let intent_path=root.join(format!("{}.intent.json",external_pin));
 let append_path=root.join(format!("{}.append.bin",external_pin));
 let mut wire=serde_json::to_vec(&intent).map_err(|_|"INTENT_WIRE")?;wire.push(10);
 retain(&intent_path,&wire)?;dir.sync_all().map_err(|_|"INTENT_DIR_SYNC_HOLD")?;checkpoint("INTENT");
 retain(&append_path,&row)?;dir.sync_all().map_err(|_|"APPEND_DIR_SYNC_HOLD")?;checkpoint("SIDECARS");
 if read_sidecar(&intent_path,8192)?!=wire||read_sidecar(&append_path,8192)?!=row{return Err("SIDECAR_MISMATCH")}

 let reread=checked(&jp)?;matches(&jp,&f)?;
 if read(&reread)?!=before{return Err("CONCURRENT_CHANGE_HOLD")}
 checkpoint("PREWRITE");
 let mid=row.len()/2;
 f.write_all(&row[..mid]).map_err(|_|"APPEND_HOLD")?;checkpoint("PARTIAL");
 f.write_all(&row[mid..]).map_err(|_|"APPEND_HOLD")?;checkpoint("WRITTEN");
 f.sync_all().map_err(|_|"SYNC_HOLD")?;checkpoint("SYNCED");
 matches(&jp,&f)?;
 let observed=read(&checked(&jp)?)?;
 let observation=observe(&intent,external_pin,&before,&row,&observed,p,a)?;
 if observation.class!=Class::Complete{return Err("POSTWRITE_HOLD")}
 if read_sidecar(&intent_path,8192)?!=wire||read_sidecar(&append_path,8192)?!=row{return Err("SIDECAR_MISMATCH")}
 let mut expected=before;expected.extend_from_slice(&row);
 if read(&checked(&jp)?)?!=expected{return Err("POSTWRITE_HOLD")}
 let state=replay(&expected,p,&Anchor{count:e.sequence,head:&e.head})?;
 if state.count!=e.sequence||state.head!=e.head{return Err("POSTWRITE_HOLD")}
 checkpoint("REPLAYED");matches(&lp,&lock)?;
 fs::remove_file(&lp).map_err(|_|"LOCK_RELEASE_HOLD")?;checkpoint("UNLINKED");
 dir.sync_all().map_err(|_|"RELEASE_SYNC_UNCERTAIN")?;checkpoint("RELEASED");
 Ok(state)
}

fn retain(path:&Path,bytes:&[u8])->Result<(),&'static str>{
 let mut f=OpenOptions::new().write(true).create_new(true).mode(0o600).open(path).map_err(|_|"SIDECAR_CREATE_HOLD")?;
 f.write_all(bytes).map_err(|_|"SIDECAR_WRITE_HOLD")?;
 f.sync_all().map_err(|_|"SIDECAR_SYNC_HOLD")?;matches(path,&f)
}
fn read_sidecar(path:&Path,limit:usize)->Result<Vec<u8>,&'static str>{
 let m=fs::symlink_metadata(path).map_err(|_|"SIDECAR_READ_HOLD")?;
 if !m.is_file()||m.nlink()!=1{return Err("SIDECAR_IDENTITY_HOLD")}
 let f=File::open(path).map_err(|_|"SIDECAR_READ_HOLD")?;
 if !same(&m,&f.metadata().map_err(|_|"SIDECAR_IDENTITY_HOLD")?){return Err("SIDECAR_IDENTITY_HOLD")}
 let mut b=Vec::new();(&f).take((limit+1) as u64).read_to_end(&mut b).map_err(|_|"SIDECAR_READ_HOLD")?;
 if b.len()>limit{return Err("SIDECAR_LIMIT")}matches(path,&f)?;Ok(b)
}

#[derive(Debug,PartialEq,Eq)]
pub enum Evidence{Missing,Exact,Unexpected}
pub struct Recovery{pub journal:Class,pub intent:Evidence,pub append:Evidence,pub lock:Evidence,pub authority:&'static str}
fn evidence(path:&Path,expected:&[u8])->Evidence{
 match fs::symlink_metadata(path){
 Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Evidence::Missing,
 Ok(_) if read_sidecar(path,8192).is_ok_and(|b|b==expected)=>Evidence::Exact,
 _=>Evidence::Unexpected
 }
}
pub fn inspect(root:&Path,before:&[u8],p:&Policy,a:&Anchor,expected:&str,e:&Entry,pin:&str)->Result<Recovery,&'static str>{
 let (i,row)=plan(before,p,a,expected,e)?;
 if commitment(&i)!=pin{return Err("INTENT_PIN_MISMATCH")}
 let mut wire=serde_json::to_vec(&i).map_err(|_|"INTENT_WIRE")?;wire.push(10);
 let jp=root.join("qualification.jsonl");
 let m=fs::symlink_metadata(&jp).map_err(|_|"IDENTITY_HOLD")?;
 let f=File::open(&jp).map_err(|_|"READ_HOLD")?;
 if !same(&m,&f.metadata().map_err(|_|"IDENTITY_HOLD")?){return Err("IDENTITY_HOLD")}
 let observed=read(&f)?;matches(&jp,&f)?;
 let o=observe(&i,pin,before,&row,&observed,p,a)?;
 Ok(Recovery{journal:o.class,intent:evidence(&root.join(format!("{pin}.intent.json")),&wire),append:evidence(&root.join(format!("{pin}.append.bin")),&row),lock:evidence(&root.join("qualification.lock"),expected.as_bytes()),authority:"HOLD"})
}
