// ALCHEMICAL-180R: bounded repeatability, not atomic acquisition. .dlw
#![cfg(target_os="linux")]
use alchemical_169r::{Policy,Anchor,Entry,LIMIT};
use alchemical_171r::{plan,commitment,observe,Class};
use alchemical_174r::{Receipt,Evidence};
use serde::{Serialize,Deserialize};
use sha2::{Digest,Sha256};
use std::{fs::{self,OpenOptions},io::Read,path::Path,os::unix::fs::{MetadataExt,OpenOptionsExt}};
fn hash(b:&[u8])->String{hex::encode(Sha256::digest(b))}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Identity{pub device:u64,pub inode:u64,pub length:u64,pub links:u64,pub mode:u32,pub mtime:i64,pub mtime_ns:i64,pub ctime:i64,pub ctime_ns:i64}
fn id(m:&fs::Metadata)->Identity{Identity{device:m.dev(),inode:m.ino(),length:m.len(),links:m.nlink(),mode:m.mode(),mtime:m.mtime(),mtime_ns:m.mtime_nsec(),ctime:m.ctime(),ctime_ns:m.ctime_nsec()}}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stamp{pub identity:Option<Identity>,pub mount_id:Option<u64>,pub sha256:Option<String>}
// Every component is opened relative to a retained directory descriptor.
use std::{ffi::CString,os::{fd::{AsRawFd,FromRawFd},unix::ffi::OsStrExt},path::Component,fs::File};
use std::sync::{Mutex,MutexGuard};
#[derive(Debug,Clone,Copy,PartialEq,Eq,Serialize,Deserialize)]
pub struct Usage{pub live:usize,pub pending:usize,pub peak:usize,pub attempts:usize}
static INVENTORY:Mutex<Usage>=Mutex::new(Usage{live:0,pending:0,peak:0,attempts:0});
fn inventory()->MutexGuard<'static,Usage>{INVENTORY.lock().unwrap_or_else(|p|p.into_inner())}
pub fn usage()->Usage{*inventory()}
pub fn reset_usage()->Result<(),&'static str>{let mut u=inventory();if u.live+u.pending!=0{return Err("DESCRIPTORS_LIVE")}u.peak=0;u.attempts=0;Ok(())}
struct Reservation{active:bool}
impl Reservation{
 fn acquire()->std::io::Result<Self>{
 let mut u=inventory();if u.live+u.pending>=MAX_OWNED_DESCRIPTORS{return Err(std::io::Error::from_raw_os_error(libc::EMFILE))}
 u.pending+=1;u.peak=u.peak.max(u.live+u.pending);Ok(Self{active:true})
 }
 fn commit(mut self,f:File)->Tracked{
 let mut u=inventory();u.pending-=1;u.live+=1;self.active=false;Tracked{file:Some(f)}
 }
}
impl Drop for Reservation{fn drop(&mut self){if self.active{inventory().pending-=1;}}}
struct Tracked{file:Option<File>}
impl Tracked{
 fn open(operation:impl FnOnce()->std::io::Result<File>)->std::io::Result<Self>{
 let r=Reservation::acquire()?;{let mut u=inventory();u.attempts=u.attempts.saturating_add(1);}
 let f=operation()?;Ok(r.commit(f))
 }
}
impl std::ops::Deref for Tracked{type Target=File;fn deref(&self)->&File{self.file.as_ref().unwrap()}}
impl Drop for Tracked{fn drop(&mut self){drop(self.file.take());inventory().live-=1;}}
fn open_at(dir:&File,name:&std::ffi::OsStr,flags:i32)->std::io::Result<Tracked>{
 let c=CString::new(name.as_bytes()).map_err(|_|std::io::Error::from_raw_os_error(libc::EINVAL))?;
 Tracked::open(||{let fd=unsafe{libc::openat(dir.as_raw_fd(),c.as_ptr(),flags|libc::O_CLOEXEC|libc::O_NOFOLLOW)};
 if fd<0{Err(std::io::Error::last_os_error())}else{Ok(unsafe{File::from_raw_fd(fd)})}})
}
pub const MAX_DEPTH:usize=32;
pub const MAX_OWNED_DESCRIPTORS:usize=36;
pub const MAX_PATH_BYTES:usize=4096;
fn open_error(e:std::io::Error)->&'static str{
 match e.raw_os_error(){Some(libc::EMFILE)|Some(libc::ENFILE)=>"DESCRIPTOR_EXHAUSTED",_=>"OPEN_HOLD"}
}
// Linux fdinfo is a kernel-provided observation, not an independent mount attestation.
pub fn parse_mount(text:&str)->Result<u64,&'static str>{
 let mut found=None;
 for line in text.lines(){
 if let Some(value)=line.strip_prefix("mnt_id:"){
 if found.is_some(){return Err("MOUNT_ID_HOLD")}
 let n=value.trim().parse::<u64>().map_err(|_|"MOUNT_ID_HOLD")?;
 if n==0{return Err("MOUNT_ID_HOLD")}found=Some(n);
 }}
 found.ok_or("MOUNT_ID_HOLD")
}
fn mount(f:&File)->Result<u64,&'static str>{
 let path=format!("/proc/self/fdinfo/{}",f.as_raw_fd());
 let info=Tracked::open(||File::open(path)).map_err(open_error)?;
 let mut bytes=Vec::new();(&*info).take(8193).read_to_end(&mut bytes).map_err(|_|"MOUNT_ID_HOLD")?;
 if bytes.len()>8192{return Err("MOUNT_ID_HOLD")}
 parse_mount(std::str::from_utf8(&bytes).map_err(|_|"MOUNT_ID_HOLD")?)
}
fn triple(f:&File)->Result<[u64;3],&'static str>{
 let m=f.metadata().map_err(|_|"IDENTITY_HOLD")?;Ok([m.dev(),m.ino(),mount(f)?])
}
struct Boundary{chain:Vec<Tracked>,names:Vec<std::ffi::OsString>,original:Vec<[u64;3]>}
impl Boundary{
 fn open(path:&Path)->Result<Self,&'static str>{
 let path=if path.is_absolute(){path.to_owned()}else{std::env::current_dir().map_err(|_|"ROOT_HOLD")?.join(path)};
 if path.as_os_str().as_bytes().len()>MAX_PATH_BYTES{return Err("PATH_LIMIT")}
 if path.components().filter(|c|matches!(c,Component::Normal(_))).count()>MAX_DEPTH{return Err("DEPTH_LIMIT")}
 let mut chain=vec![Tracked::open(||OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW|libc::O_CLOEXEC).open("/")).map_err(open_error)?];let mut names=Vec::new();
 for part in path.components(){match part{
 Component::RootDir=>{},Component::Normal(n)=>{let f=open_at(chain.last().unwrap(),n,libc::O_RDONLY|libc::O_DIRECTORY).map_err(open_error)?;chain.push(f);names.push(n.to_owned());},
 _=>return Err("PATH_COMPONENT_HOLD")
 }}
 if names.is_empty(){return Err("ROOT_HOLD")}let original=chain.iter().map(|f|triple(f)).collect::<Result<Vec<_>,_>>()?;let b=Self{chain,names,original};b.check()?;Ok(b)
 }
 fn check(&self)->Result<(),&'static str>{
 if self.ancestry()?!=self.original{return Err("ANCESTRY_CHANGED")}
 for (j,name) in self.names.iter().enumerate(){
 let current=open_at(&self.chain[j],name,libc::O_RDONLY|libc::O_DIRECTORY).map_err(open_error)?;
 if triple(&current)?!=self.original[j+1]{return Err("ANCESTRY_CHANGED")}
 }
 Ok(())
 }
 fn root(&self)->&File{self.chain.last().unwrap()}
 fn ancestry(&self)->Result<Vec<[u64;3]>,&'static str>{self.chain.iter().map(|f|triple(f)).collect()}
}
fn capture(dir:&File,name:&str,limit:usize,required:bool)->Result<(Stamp,Option<Vec<u8>>),&'static str>{
 let name=std::ffi::OsStr::new(name);
 let f=match open_at(dir,name,libc::O_RDONLY|libc::O_NONBLOCK){Ok(f)=>f,Err(e) if !required&&e.kind()==std::io::ErrorKind::NotFound=>return Ok((Stamp{identity:None,mount_id:None,sha256:None},None)),Err(e)=>return Err(open_error(e))};
 let m=f.metadata().map_err(|_|"IDENTITY_HOLD")?;
 if !m.is_file()||m.nlink()!=1||m.len()>limit as u64{return Err("IDENTITY_HOLD")}
 let initial=id(&m);let mount_id=mount(&f)?;let mut b=Vec::new();
 (&*f).take((limit+1) as u64).read_to_end(&mut b).map_err(|_|"READ_HOLD")?;
 if b.len()>limit||b.len() as u64!=initial.length{return Err("UNSTABLE_EVIDENCE")}
 let again=open_at(dir,name,libc::O_RDONLY|libc::O_NONBLOCK).map_err(open_error)?;
 if mount(&f)?!=mount_id||mount(&again)?!=mount_id{return Err("MOUNT_CHANGED")}
 if id(&f.metadata().map_err(|_|"IDENTITY_HOLD")?)!=initial||id(&again.metadata().map_err(|_|"IDENTITY_HOLD")?)!=initial{return Err("UNSTABLE_EVIDENCE")}
 Ok((Stamp{identity:Some(initial),mount_id:Some(mount_id),sha256:Some(hash(&b))},Some(b)))
}
struct Pass{root:Identity,stamps:Vec<Stamp>,bytes:Vec<Option<Vec<u8>>>}
fn pass(boundary:&Boundary,pin:&str)->Result<Pass,&'static str>{
 boundary.check()?;let dir=boundary.root();let initial=id(&dir.metadata().map_err(|_|"ROOT_HOLD")?);
 let names=["qualification.jsonl".into(),format!("{pin}.intent.json"),format!("{pin}.append.bin"),"qualification.lock".into()];
 let mut stamps=Vec::new();let mut bytes=Vec::new();
 for (j,n) in names.iter().enumerate(){let (s,b)=capture(dir,n,if j==0{LIMIT}else{8192},j==0)?;stamps.push(s);bytes.push(b);}
 if id(&dir.metadata().map_err(|_|"ROOT_HOLD")?)!=initial{return Err("UNSTABLE_ROOT")}
 boundary.check()?;Ok(Pass{root:initial,stamps,bytes})
}
fn evidence(b:&Option<Vec<u8>>,expected:&[u8])->Evidence{match b{None=>Evidence{status:"MISSING".into(),bytes:None,sha256:None},Some(b)=>Evidence{status:if b==expected{"EXACT"}else{"UNEXPECTED"}.into(),bytes:Some(b.len()),sha256:Some(hash(b))}}}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stable{pub schema:String,pub root:Identity,pub ancestry:Vec<[u64;3]>,pub inventory:Vec<Stamp>,pub observation:Receipt,pub passes:u8,pub descriptor_ceiling:usize,pub atomic:bool,pub authority:String}
pub fn seal(r:&Stable)->String{hash(serde_json::json!(["ALCHEMICAL-180R:stable:v1",r]).to_string().as_bytes())}
pub fn issue(root:&Path,before:&[u8],p:&Policy,a:&Anchor,expected:&str,e:&Entry,pin:&str,checkpoint:&mut dyn FnMut(u8))->Result<Stable,&'static str>{
 let (i,row)=plan(before,p,a,expected,e)?;if commitment(&i)!=pin{return Err("INTENT_PIN_MISMATCH")}
 let mut wire=serde_json::to_vec(&i).map_err(|_|"INTENT_WIRE")?;wire.push(10);
 let boundary=Boundary::open(root)?;let ancestry=boundary.ancestry()?;
 let first=pass(&boundary,pin)?;checkpoint(1);
 let middle=pass(&boundary,pin)?;
 if first.root!=middle.root||first.stamps!=middle.stamps||first.bytes!=middle.bytes{return Err("UNSTABLE_EVIDENCE")}
 drop(first);
 let journal=middle.bytes[0].as_ref().ok_or("JOURNAL_MISSING")?;
 let o=observe(&i,pin,before,&row,journal,p,a)?;
 let (class,matching)=match o.class{Class::Original=>("ORIGINAL",Some(0)),Class::Incomplete{matching_bytes}=>("INCOMPLETE",Some(matching_bytes)),Class::Complete=>("COMPLETE",Some(row.len())),Class::Divergent=>("DIVERGENT",None)};
 let observation=Receipt{schema:"ALCHEMICAL-174R:v1".into(),registry:p.registry.into(),intent_pin:pin.into(),journal_sha256:hash(journal),journal_bytes:journal.len(),classification:class.into(),matching_prefix_bytes:matching,intent:evidence(&middle.bytes[1],&wire),append:evidence(&middle.bytes[2],&row),lock:evidence(&middle.bytes[3],expected.as_bytes()),authority:"HOLD".into(),mutation_authorized:false};
 checkpoint(2);let last=pass(&boundary,pin)?;
 if middle.root!=last.root||middle.stamps!=last.stamps||middle.bytes!=last.bytes{return Err("UNSTABLE_EVIDENCE")}
 Ok(Stable{schema:"ALCHEMICAL-180R:v1".into(),root:middle.root,ancestry,inventory:middle.stamps,observation,passes:3,descriptor_ceiling:MAX_OWNED_DESCRIPTORS,atomic:false,authority:"HOLD".into()})
}
pub fn verify(r:&Stable,external:&str,root:&Path,before:&[u8],p:&Policy,a:&Anchor,expected:&str,e:&Entry,pin:&str)->Result<(),&'static str>{
 if seal(r)!=external{return Err("RECEIPT_PIN_MISMATCH")}
 if &issue(root,before,p,a,expected,e,pin,&mut |_|{})?!=r{return Err("OBSERVATION_MISMATCH")}Ok(())
}


#[cfg(test)]
mod concurrent_tests{
 use super::*;
 use std::sync::{Arc,Barrier,atomic::{AtomicUsize,Ordering}};
 #[test]
 fn concurrent_capacity_and_reclamation(){
 reset_usage().unwrap();
 let enter=Arc::new(Barrier::new(49));let held=Arc::new(Barrier::new(49));let release=Arc::new(Barrier::new(49));
 let accepted=Arc::new(AtomicUsize::new(0));let mut workers=Vec::new();
 for _ in 0..48{
 let (enter,held,release,accepted)=(enter.clone(),held.clone(),release.clone(),accepted.clone());
 workers.push(std::thread::spawn(move||{
 enter.wait();let r=Tracked::open(||File::open("/dev/null"));if r.is_ok(){accepted.fetch_add(1,Ordering::SeqCst);}
 held.wait();release.wait();drop(r);
 }));
 }
 enter.wait();held.wait();let snapshot=usage();let n=accepted.load(Ordering::SeqCst);release.wait();
 for w in workers{w.join().unwrap();}
 assert_eq!(n,36);assert_eq!(snapshot.live,36);assert_eq!(snapshot.pending,0);assert_eq!(snapshot.attempts,36);assert_eq!(snapshot.peak,36);
 assert_eq!(usage().live,0);assert_eq!(usage().pending,0);
 let mut workers=Vec::new();
 for _ in 0..12{workers.push(std::thread::spawn(||{assert!(Tracked::open(||Err(std::io::Error::from_raw_os_error(libc::ENOENT))).is_err());}));}
 for w in workers{w.join().unwrap();}
 assert_eq!(usage().pending,0);assert_eq!(usage().live,0);assert_eq!(usage().attempts,48);
 let f=Tracked::open(||File::open("/dev/null")).unwrap();std::thread::spawn(move||drop(f)).join().unwrap();assert_eq!(usage().live,0);
 }
}
