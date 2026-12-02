// ALCHEMICAL-182R: bounded repeatability, not atomic acquisition. .dlw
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
use std::{sync::{Mutex,MutexGuard},collections::VecDeque};
pub const MAX_TICKETS:usize=72;
#[derive(Debug,Clone,Copy,PartialEq,Eq,Serialize,Deserialize)]
pub struct Usage{pub live:usize,pub pending:usize,pub peak:usize,pub attempts:usize}
pub const MAX_TTL:u64=360;
#[derive(Debug,Clone,Copy,PartialEq,Eq,Serialize,Deserialize)]
pub struct TicketIdentity{pub sequence:u64,pub issued:u64,pub deadline:u64}
struct Ledger{usage:Usage,next:u64,epoch:u64,queue:VecDeque<TicketIdentity>}
static INVENTORY:Mutex<Ledger>=Mutex::new(Ledger{usage:Usage{live:0,pending:0,peak:0,attempts:0},next:0,epoch:0,queue:VecDeque::new()});
fn inventory()->MutexGuard<'static,Ledger>{INVENTORY.lock().unwrap_or_else(|p|p.into_inner())}
pub fn usage()->Usage{inventory().usage}
pub fn reset_usage()->Result<(),&'static str>{let mut l=inventory();if l.usage.live+l.usage.pending!=0||!l.queue.is_empty(){return Err("DESCRIPTORS_LIVE")}l.usage.peak=0;l.usage.attempts=0;Ok(())}
// Explicit trusted scheduler input; no wall-clock or automatic epoch advancement.
pub fn epoch()->u64{inventory().epoch}
pub fn advance_epoch(expected:u64,target:u64)->Result<usize,&'static str>{
 let mut l=inventory();
 if l.epoch!=expected{return Err("STALE_EPOCH")}
 if target<=expected{return Err("EPOCH_NOT_FORWARD")}
 l.epoch=target;let before=l.queue.len();l.queue.retain(|t|t.deadline>target);
 Ok(before-l.queue.len())
}
pub fn waiting()->Vec<TicketIdentity>{inventory().queue.iter().copied().collect()}
pub struct Ticket{identity:TicketIdentity,active:bool}
impl Ticket{
 pub fn enqueue()->Result<Self,&'static str>{Self::enqueue_for(MAX_TTL)}
 pub fn enqueue_for(ttl:u64)->Result<Self,&'static str>{
 let mut l=inventory();if ttl==0||ttl>MAX_TTL{return Err("TTL_INVALID")}
 if l.queue.len()>=MAX_TICKETS{return Err("QUEUE_FULL")}
 let deadline=l.epoch.checked_add(ttl).ok_or("DEADLINE_EXHAUSTED")?;
 let sequence=l.next;let next=sequence.checked_add(1).ok_or("TICKET_EXHAUSTED")?;
 let identity=TicketIdentity{sequence,issued:l.epoch,deadline};
 l.next=next;l.queue.push_back(identity);Ok(Self{identity,active:true})
 }
 pub fn number(&self)->u64{self.identity.sequence}
 pub fn identity(&self)->TicketIdentity{self.identity}
 fn try_reserve(&mut self)->Result<Reservation,&'static str>{
 let mut l=inventory();if !self.active{return Err("TICKET_RETIRED")}
 if l.epoch>=self.identity.deadline{self.active=false;return Err("TICKET_EXPIRED")}
 if l.queue.front()!=Some(&self.identity){return Err("NOT_HEAD")}
 if l.usage.live+l.usage.pending>=MAX_OWNED_DESCRIPTORS{return Err("CAPACITY")}
 l.queue.pop_front();self.active=false;l.usage.pending+=1;l.usage.peak=l.usage.peak.max(l.usage.live+l.usage.pending);
 Ok(Reservation{active:true})
 }
 pub fn try_open(&mut self,path:&Path)->Result<Tracked,&'static str>{
 let r=self.try_reserve()?;{let mut l=inventory();l.usage.attempts=l.usage.attempts.saturating_add(1);}
 let f=File::open(path).map_err(open_error)?;Ok(r.commit(f))
 }
}
impl Drop for Ticket{fn drop(&mut self){if self.active{inventory().queue.retain(|t|*t!=self.identity);}}}
struct Reservation{active:bool}
impl Reservation{
 fn acquire()->std::io::Result<Self>{
 let mut t=Ticket::enqueue().map_err(|_|std::io::Error::from_raw_os_error(libc::EMFILE))?;
 t.try_reserve().map_err(|_|std::io::Error::from_raw_os_error(libc::EMFILE))
 }
 fn commit(mut self,f:File)->Tracked{
 let mut l=inventory();l.usage.pending-=1;l.usage.live+=1;self.active=false;Tracked{file:Some(f)}
 }
}
impl Drop for Reservation{fn drop(&mut self){if self.active{inventory().usage.pending-=1;}}}
pub struct Tracked{file:Option<File>}
impl Tracked{
 fn open(operation:impl FnOnce()->std::io::Result<File>)->std::io::Result<Self>{
 let r=Reservation::acquire()?;{let mut l=inventory();l.usage.attempts=l.usage.attempts.saturating_add(1);}
 let f=operation()?;Ok(r.commit(f))
 }
}
impl std::ops::Deref for Tracked{type Target=File;fn deref(&self)->&File{self.file.as_ref().unwrap()}}
impl Drop for Tracked{fn drop(&mut self){drop(self.file.take());inventory().usage.live-=1;}}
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
pub fn seal(r:&Stable)->String{hash(serde_json::json!(["ALCHEMICAL-182R:stable:v1",r]).to_string().as_bytes())}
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
 Ok(Stable{schema:"ALCHEMICAL-182R:v1".into(),root:middle.root,ancestry,inventory:middle.stamps,observation,passes:3,descriptor_ceiling:MAX_OWNED_DESCRIPTORS,atomic:false,authority:"HOLD".into()})
}
pub fn verify(r:&Stable,external:&str,root:&Path,before:&[u8],p:&Policy,a:&Anchor,expected:&str,e:&Entry,pin:&str)->Result<(),&'static str>{
 if seal(r)!=external{return Err("RECEIPT_PIN_MISMATCH")}
 if &issue(root,before,p,a,expected,e,pin,&mut |_|{})?!=r{return Err("OBSERVATION_MISMATCH")}Ok(())
}



#[cfg(test)]
mod ticket_tests{
 use super::*;
 #[test]fn fifo_cancel_capacity(){
 reset_usage().unwrap();
 let mut q=(0..72).map(|_|Ticket::enqueue().unwrap()).collect::<VecDeque<_>>();
 assert!(matches!(Ticket::enqueue(),Err("QUEUE_FULL")));
 assert!(q.iter().zip(q.iter().skip(1)).all(|(a,b)|a.number()<b.number()));
 assert!(matches!(q[1].try_reserve(),Err("NOT_HEAD")));
 drop(q.pop_front());assert!(matches!(q[1].try_reserve(),Err("NOT_HEAD")));
 let mut held=Vec::new();
 for _ in 0..36{held.push(q.pop_front().unwrap().try_open(Path::new("/dev/null")).unwrap());}
 assert_eq!(usage().live,36);
 assert!(matches!(q[0].try_reserve(),Err("CAPACITY")));
 assert!(matches!(q[1].try_reserve(),Err("NOT_HEAD")));
 drop(held.pop());let mut head=q.pop_front().unwrap();
 assert!(matches!(head.try_open(Path::new("/nonexistent-neon181-fixture")),Err("OPEN_HOLD")));
 assert!(matches!(head.try_reserve(),Err("TICKET_RETIRED")));
 assert_eq!(usage().pending,0);
 held.push(q.pop_front().unwrap().try_open(Path::new("/dev/null")).unwrap());
 assert_eq!(usage().peak,36);drop(held);drop(q);
 assert_eq!(usage().live,0);assert_eq!(usage().pending,0);assert!(inventory().queue.is_empty());
 }
}

#[cfg(test)]
mod epoch_tests{
 use super::*;
 #[test]fn expiry_and_ownership(){
 reset_usage().unwrap();let e=epoch();
 assert!(matches!(Ticket::enqueue_for(0),Err("TTL_INVALID")));
 assert!(matches!(Ticket::enqueue_for(361),Err("TTL_INVALID")));
 let mut owned=Ticket::enqueue_for(1).unwrap();let f=owned.try_open(Path::new("/dev/null")).unwrap();
 let mut first=Ticket::enqueue_for(2).unwrap();let mut second=Ticket::enqueue_for(4).unwrap();
 let third=Ticket::enqueue_for(1).unwrap();
 assert_eq!(waiting().len(),3);
 assert_eq!(advance_epoch(e,e),Err("EPOCH_NOT_FORWARD"));
 assert_eq!(advance_epoch(e,e+1),Ok(1));
 assert_eq!(advance_epoch(e,e+2),Err("STALE_EPOCH"));
 assert_eq!(advance_epoch(e+1,e),Err("EPOCH_NOT_FORWARD"));
 assert_eq!(usage().live,1);assert_eq!(waiting().len(),2);
 assert_eq!(advance_epoch(e+1,e+2),Ok(1));
 assert!(matches!(first.try_reserve(),Err("TICKET_EXPIRED")));
 assert_eq!(waiting()[0],second.identity());
 drop(third);assert_eq!(waiting().len(),1);
 let r=second.try_reserve().unwrap();
 assert_eq!(usage().pending,1);
 assert_eq!(advance_epoch(e+2,e+4),Ok(0));
 assert_eq!(usage().pending,1);assert_eq!(usage().live,1);
 drop(r);drop(f);assert_eq!(usage().pending+usage().live,0);
 assert!(waiting().is_empty());
 }
}
