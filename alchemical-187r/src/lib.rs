// ALCHEMICAL-187R: bounded repeatability, not atomic acquisition. .dlw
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
struct Ledger{usage:Usage,next:u64,epoch:u64,scheduler:Option<Scheduler>,queue:VecDeque<TicketIdentity>}
static INVENTORY:Mutex<Ledger>=Mutex::new(Ledger{usage:Usage{live:0,pending:0,peak:0,attempts:0},next:0,epoch:0,scheduler:None,queue:VecDeque::new()});
fn inventory()->MutexGuard<'static,Ledger>{INVENTORY.lock().unwrap_or_else(|p|p.into_inner())}
pub fn usage()->Usage{inventory().usage}
pub fn reset_usage()->Result<(),&'static str>{let mut l=inventory();if l.usage.live+l.usage.pending!=0||!l.queue.is_empty(){return Err("DESCRIPTORS_LIVE")}l.usage.peak=0;l.usage.attempts=0;Ok(())}
// Bootstrap must be supplied by the trusted process owner, not an untrusted proposal.
use ed25519_dalek::{VerifyingKey,Signature};
pub const WITNESSES:[&str;3]=["SOURCE","EXECUTION","ARTIFACT"];
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Transition{pub scheduler:String,pub trust:String,pub previous:String,pub from:u64,pub to:u64,pub signatures:[String;3]}
#[derive(Clone)]
struct Scheduler{identity:String,trust:String,keys:[VerifyingKey;3],head:String,count:usize,journal:Vec<u8>}
pub fn scheduler_trust(identity:&str,keys:[[u8;32];3])->String{
 hash(serde_json::json!(["ALCHEMICAL-183R:trust:v1",identity,WITNESSES,keys.map(hex::encode)]).to_string().as_bytes())
}
fn bootstrap(identity:&str,keys:[[u8;32];3],external_trust:&str)->Result<Scheduler,&'static str>{
 if identity.len()!=64||!identity.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b)){return Err("SCHEDULER_ID")}
 if keys[0]==keys[1]||keys[0]==keys[2]||keys[1]==keys[2]{return Err("DUPLICATE_WITNESS")}
 let verified=keys.map(|k|VerifyingKey::from_bytes(&k));
 let [a,b,c]=verified;let keys=[a.map_err(|_|"KEY_INVALID")?,b.map_err(|_|"KEY_INVALID")?,c.map_err(|_|"KEY_INVALID")?];
 if keys.iter().any(|k|k.is_weak()){return Err("KEY_WEAK")}
 let raw=keys.each_ref().map(|k|k.to_bytes());
 let trust=scheduler_trust(identity,raw);if trust!=external_trust{return Err("TRUST_PIN_MISMATCH")}
 let head=hash(serde_json::json!(["ALCHEMICAL-183R:genesis:v1",identity,trust,0]).to_string().as_bytes());
 Ok(Scheduler{identity:identity.into(),trust,keys,head,count:0,journal:Vec::new()})
}
pub fn epoch()->u64{inventory().epoch}
pub fn scheduler_head()->Option<String>{inventory().scheduler.as_ref().map(|s|s.head.clone())}
pub fn epoch_message(t:&Transition,role:&str)->Vec<u8>{
 serde_json::json!(["ALCHEMICAL-183R:epoch:v1",t.scheduler,t.trust,t.previous,t.from,t.to,role,"HOLD",false]).to_string().into_bytes()
}
pub fn epoch_head(t:&Transition)->String{
 hash(serde_json::json!(["ALCHEMICAL-183R:head:v1",t.scheduler,t.trust,t.previous,t.from,t.to,t.signatures]).to_string().as_bytes())
}
fn validate(s:&Scheduler,epoch:u64,t:&Transition)->Result<(),&'static str>{
 if t.scheduler!=s.identity||t.trust!=s.trust{return Err("SCHEDULER_MISMATCH")}
 if t.from!=epoch||t.previous!=s.head{return Err("STALE_PREDECESSOR")}
 if t.to<=t.from{return Err("EPOCH_NOT_FORWARD")}
 for j in 0..3{
 let wire=&t.signatures[j];if wire.len()!=128{return Err("SIGNATURE_WIRE")}
 let mut bytes=[0u8;64];hex::decode_to_slice(wire,&mut bytes).map_err(|_|"SIGNATURE_WIRE")?;
 if hex::encode(bytes)!=*wire{return Err("SIGNATURE_WIRE")}
 s.keys[j].verify_strict(&epoch_message(t,WITNESSES[j]),&Signature::from_bytes(&bytes)).map_err(|_|"SIGNATURE_INVALID")?;
 }
 Ok(())
}
pub const EPOCH_CAPACITY:usize=8192;
pub const EPOCH_ROW_LIMIT:usize=2048;
pub const EPOCH_JOURNAL_LIMIT:usize=EPOCH_CAPACITY*EPOCH_ROW_LIMIT;
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EpochAnchor{pub count:usize,pub epoch:u64,pub head:String}
fn anchor(s:&Scheduler,epoch:u64)->EpochAnchor{EpochAnchor{count:s.count,epoch,head:s.head.clone()}}
pub fn genesis_anchor(identity:&str,keys:[[u8;32];3],trust:&str)->Result<EpochAnchor,&'static str>{Ok(anchor(&bootstrap(identity,keys,trust)?,0))}
pub fn encode_transition(t:&Transition)->Result<Vec<u8>,&'static str>{
 let mut row=serde_json::to_vec(t).map_err(|_|"ROW_INVALID")?;row.push(10);
 if row.len()>EPOCH_ROW_LIMIT{return Err("ROW_LIMIT")}Ok(row)
}
fn append(s:&mut Scheduler,epoch:u64,t:&Transition)->Result<(),&'static str>{
 if s.count>=EPOCH_CAPACITY{return Err("JOURNAL_CAPACITY")}
 validate(s,epoch,t)?;let row=encode_transition(t)?;
 if s.journal.len()+row.len()>EPOCH_JOURNAL_LIMIT{return Err("JOURNAL_LIMIT")}
 s.journal.extend_from_slice(&row);s.count+=1;s.head=epoch_head(t);Ok(())
}
fn reconstruct(identity:&str,keys:[[u8;32];3],trust:&str,bytes:&[u8],external:&EpochAnchor)->Result<Scheduler,&'static str>{
 if bytes.len()>EPOCH_JOURNAL_LIMIT{return Err("JOURNAL_LIMIT")}
 let mut s=bootstrap(identity,keys,trust)?;let mut epoch=0;
 for row in bytes.split_inclusive(|b|*b==10){
 if row.len()>EPOCH_ROW_LIMIT{return Err("ROW_LIMIT")}
 if row.last()!=Some(&10){return Err("INCOMPLETE_ROW")}
 let t:Transition=serde_json::from_slice(row).map_err(|_|"ROW_INVALID")?;
 if encode_transition(&t)?!=row{return Err("NONCANONICAL_ROW")}
 append(&mut s,epoch,&t)?;epoch=t.to;
 }
 if &anchor(&s,epoch)!=external{return Err("ANCHOR_MISMATCH")}Ok(s)
}
pub fn replay_epoch_journal(identity:&str,keys:[[u8;32];3],trust:&str,bytes:&[u8],external:&EpochAnchor)->Result<EpochAnchor,&'static str>{
 let s=reconstruct(identity,keys,trust,bytes,external)?;Ok(anchor(&s,external.epoch))
}
// Trusted bootstrap consumes a separately retained exact terminal anchor.
pub fn restore_scheduler(identity:&str,keys:[[u8;32];3],trust:&str,bytes:&[u8],external:&EpochAnchor)->Result<(),&'static str>{
 let s=reconstruct(identity,keys,trust,bytes,external)?;
 let mut l=inventory();if l.scheduler.is_some(){return Err("SCHEDULER_INITIALIZED")}
 if !l.queue.is_empty()||l.usage.live+l.usage.pending!=0{return Err("RESTORE_BUSY")}
 l.epoch=external.epoch;l.scheduler=Some(s);Ok(())
}
pub fn export_epoch_journal()->Result<(Vec<u8>,EpochAnchor),&'static str>{
 let l=inventory();let s=l.scheduler.as_ref().ok_or("SCHEDULER_UNINITIALIZED")?;
 Ok((s.journal.clone(),anchor(s,l.epoch)))
}
// Cooperative fixture custody: pre-existing private directory and journal required.
use std::io::{Write,Seek,SeekFrom};
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EpochIntent{pub before:EpochAnchor,pub after:EpochAnchor,pub before_sha256:String,pub row_sha256:String,pub after_sha256:String}
pub fn intent_pin(i:&EpochIntent)->String{hash(serde_json::json!(["ALCHEMICAL-185R:intent:v1",i]).to_string().as_bytes())}
fn candidate(s:&Scheduler,epoch:u64,t:&Transition)->Result<(Scheduler,EpochIntent,Vec<u8>),&'static str>{
 let mut next=s.clone();append(&mut next,epoch,t)?;let row=encode_transition(t)?;
 let i=EpochIntent{before:anchor(s,epoch),after:anchor(&next,t.to),before_sha256:hash(&s.journal),row_sha256:hash(&row),after_sha256:hash(&next.journal)};
 Ok((next,i,row))
}
pub fn plan_epoch(t:&Transition)->Result<EpochIntent,&'static str>{
 let l=inventory();let s=l.scheduler.as_ref().ok_or("SCHEDULER_UNINITIALIZED")?;
 Ok(candidate(s,l.epoch,t)?.1)
}
fn read_epoch(f:&mut File)->Result<Vec<u8>,&'static str>{
 f.seek(SeekFrom::Start(0)).map_err(|_|"READ_HOLD")?;
 let mut bytes=Vec::new();f.take((EPOCH_JOURNAL_LIMIT+1) as u64).read_to_end(&mut bytes).map_err(|_|"READ_HOLD")?;
 if bytes.len()>EPOCH_JOURNAL_LIMIT{return Err("JOURNAL_LIMIT")}Ok(bytes)
}
fn regular(m:&fs::Metadata)->bool{m.is_file()&&m.nlink()==1}
fn same_file(path:&Path,f:&File)->Result<(),&'static str>{
 let a=fs::symlink_metadata(path).map_err(|_|"IDENTITY_HOLD")?;let b=f.metadata().map_err(|_|"IDENTITY_HOLD")?;
 if !regular(&a)||!regular(&b)||a.dev()!=b.dev()||a.ino()!=b.ino(){return Err("IDENTITY_HOLD")}Ok(())
}
// These four temporary raw custody handles are separately scoped, outside the tracked acquisition budget.
fn create_sidecar(path:&Path,bytes:&[u8])->Result<(),&'static str>{
 let mut f=OpenOptions::new().write(true).create_new(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(path).map_err(|_|"SIDECAR_HOLD")?;
 f.write_all(bytes).map_err(|_|"SIDECAR_HOLD")?;f.sync_all().map_err(|_|"SYNC_HOLD")
}
pub fn advance_epoch_durable(root:&Path,t:&Transition,pin:&str)->Result<usize,&'static str>{
 advance_epoch_checkpointed(root,t,pin,&mut |_|{})
}
// Fixture-only checkpoint callback: invoked with scheduler mutex held; must not reenter engine.
fn advance_epoch_checkpointed(root:&Path,t:&Transition,pin:&str,checkpoint:&mut dyn FnMut(&str))->Result<usize,&'static str>{
 let mut l=inventory();let s=l.scheduler.as_ref().ok_or("SCHEDULER_UNINITIALIZED")?;
 // No concurrent participating handles during this separate custody phase.
 if l.usage.live+l.usage.pending!=0{return Err("CUSTODY_BUSY")}
 let (next,i,row)=candidate(s,l.epoch,t)?;if intent_pin(&i)!=pin{return Err("INTENT_PIN_MISMATCH")}
 let dir=OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY|libc::O_NOFOLLOW).open(root).map_err(|_|"ROOT_HOLD")?;
 let jp=root.join("epoch.jsonl");let lp=root.join("epoch.lock");
 let mut lock=OpenOptions::new().write(true).create_new(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(&lp).map_err(|_|"LOCK_HOLD")?;
 lock.write_all(pin.as_bytes()).map_err(|_|"LOCK_HOLD")?;lock.sync_all().map_err(|_|"SYNC_HOLD")?;dir.sync_all().map_err(|_|"SYNC_HOLD")?;checkpoint("LOCK");
 let mut f=OpenOptions::new().read(true).append(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(&jp).map_err(|_|"JOURNAL_HOLD")?;
 same_file(&jp,&f)?;if read_epoch(&mut f)?!=s.journal{return Err("JOURNAL_MISMATCH")}
 let mut wire=serde_json::to_vec(&i).map_err(|_|"INTENT_WIRE")?;wire.push(10);
 create_sidecar(&root.join(format!("{pin}.intent.json")),&wire)?;dir.sync_all().map_err(|_|"SYNC_HOLD")?;checkpoint("INTENT");
 create_sidecar(&root.join(format!("{pin}.append.bin")),&row)?;
 dir.sync_all().map_err(|_|"SYNC_HOLD")?;checkpoint("SIDECARS");
 same_file(&jp,&f)?;if read_epoch(&mut f)?!=s.journal{return Err("JOURNAL_MISMATCH")}
 checkpoint("PREWRITE");let half=row.len()/2;
 f.write_all(&row[..half]).map_err(|_|"APPEND_HOLD")?;checkpoint("PARTIAL");
 f.write_all(&row[half..]).map_err(|_|"APPEND_HOLD")?;checkpoint("WRITTEN");
 f.sync_all().map_err(|_|"SYNC_HOLD")?;checkpoint("SYNCED");
 same_file(&jp,&f)?;let observed=read_epoch(&mut f)?;if observed!=next.journal{return Err("READBACK_MISMATCH")}
 let keys=next.keys.each_ref().map(|k|k.to_bytes());
 reconstruct(&next.identity,keys,&next.trust,&observed,&i.after)?;checkpoint("REPLAYED");
 same_file(&lp,&lock)?;fs::remove_file(&lp).map_err(|_|"RELEASE_HOLD")?;checkpoint("UNLINKED");dir.sync_all().map_err(|_|"RELEASE_SYNC_UNCERTAIN")?;checkpoint("RELEASED");
 l.scheduler=Some(next);l.epoch=t.to;let before=l.queue.len();l.queue.retain(|q|q.deadline>t.to);Ok(before-l.queue.len())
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
pub fn seal(r:&Stable)->String{hash(serde_json::json!(["ALCHEMICAL-187R:stable:v1",r]).to_string().as_bytes())}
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
 Ok(Stable{schema:"ALCHEMICAL-187R:v1".into(),root:middle.root,ancestry,inventory:middle.stamps,observation,passes:3,descriptor_ceiling:MAX_OWNED_DESCRIPTORS,atomic:false,authority:"HOLD".into()})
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
mod journal_tests{
 use super::*;use ed25519_dalek::{SigningKey,Signer};
 #[test]fn anchored_reconstruction(){
 let sk=[1,2,3].map(|x|SigningKey::from_bytes(&[x;32]));let keys=sk.each_ref().map(|k|k.verifying_key().to_bytes());
 let identity="a".repeat(64);let trust=scheduler_trust(&identity,keys);let g=genesis_anchor(&identity,keys,&trust).unwrap();
 let signed=|from,to,previous:String|{let mut t=Transition{scheduler:identity.clone(),trust:trust.clone(),previous,from,to,signatures:Default::default()};t.signatures=std::array::from_fn(|j|hex::encode(sk[j].sign(&epoch_message(&t,WITNESSES[j])).to_bytes()));t};
 let t1=signed(0,90,g.head.clone());let t2=signed(90,180,epoch_head(&t1));
 let first=encode_transition(&t1).unwrap();let mut all=first.clone();all.extend(encode_transition(&t2).unwrap());
 let terminal=EpochAnchor{count:2,epoch:180,head:epoch_head(&t2)};
 assert_eq!(replay_epoch_journal(&identity,keys,&trust,&all,&terminal),Ok(terminal.clone()));
 assert_eq!(replay_epoch_journal(&identity,keys,&trust,&first,&terminal),Err("ANCHOR_MISMATCH"));
 assert_eq!(replay_epoch_journal(&identity,keys,&trust,b"",&terminal),Err("ANCHOR_MISMATCH"));
 assert_eq!(replay_epoch_journal(&identity,keys,&trust,&all[..all.len()-1],&terminal),Err("INCOMPLETE_ROW"));
 let mut duplicate=all.clone();duplicate.extend(&first);assert_eq!(replay_epoch_journal(&identity,keys,&trust,&duplicate,&terminal),Err("STALE_PREDECESSOR"));
 let mut noncanonical=vec![32];noncanonical.extend(&all);assert_eq!(replay_epoch_journal(&identity,keys,&trust,&noncanonical,&terminal),Err("NONCANONICAL_ROW"));
 restore_scheduler(&identity,keys,&trust,&all,&terminal).unwrap();
 assert_eq!(epoch(),180);assert_eq!(plan_epoch(&t1),Err("STALE_PREDECESSOR"));
 let root=std::env::temp_dir().join(format!("neon185-{}",std::process::id()));fs::create_dir(&root).unwrap();fs::write(root.join("epoch.jsonl"),&all).unwrap();
 let t3=signed(180,270,terminal.head.clone());let i=plan_epoch(&t3).unwrap();let pin=intent_pin(&i);
 assert_eq!(advance_epoch_durable(&root,&t3,&"0".repeat(64)),Err("INTENT_PIN_MISMATCH"));
 assert_eq!(epoch(),180);assert_eq!(advance_epoch_durable(&root,&t3,&pin),Ok(0));
 assert_eq!(fs::read(root.join("epoch.jsonl")).unwrap(),export_epoch_journal().unwrap().0);
 assert!(!root.join("epoch.lock").exists());assert!(root.join(format!("{pin}.intent.json")).exists());
 let t4=signed(270,360,epoch_head(&t3));let pin4=intent_pin(&plan_epoch(&t4).unwrap());fs::write(root.join("epoch.jsonl"),&all).unwrap();
 assert_eq!(advance_epoch_durable(&root,&t4,&pin4),Err("JOURNAL_MISMATCH"));assert_eq!(epoch(),270);assert!(root.join("epoch.lock").exists());fs::remove_dir_all(root).unwrap();
 let (bytes,a)=export_epoch_journal().unwrap();assert!(bytes.starts_with(&all));assert_eq!(a.count,3);
 assert_eq!(replay_epoch_journal(&identity,keys,&trust,&bytes,&a),Ok(a));
 }
}

#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
pub enum EpochClass{Original,Partial{matching_bytes:usize},Complete,Divergent}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EpochRecovery{pub intent_pin:String,pub classification:EpochClass,pub observed_sha256:String,pub observed_bytes:usize,pub intent:Evidence,pub append:Evidence,pub lock:Evidence,pub inventory:Vec<Stamp>,pub ancestry:Vec<[u64;3]>,pub authority:String,pub mutation_authorized:bool,pub atomic:bool}
pub fn recovery_seal(r:&EpochRecovery)->String{hash(serde_json::json!(["ALCHEMICAL-186R:recovery:v1",r]).to_string().as_bytes())}
fn epoch_pass(boundary:&Boundary,pin:&str)->Result<Pass,&'static str>{
 boundary.check()?;let dir=boundary.root();let initial=id(&dir.metadata().map_err(|_|"ROOT_HOLD")?);
 let names=["epoch.jsonl".into(),format!("{pin}.intent.json"),format!("{pin}.append.bin"),"epoch.lock".into()];
 let mut stamps=Vec::new();let mut bytes=Vec::new();
 for (j,n) in names.iter().enumerate(){let (s,b)=capture(dir,n,if j==0{EPOCH_JOURNAL_LIMIT}else{8192},j==0)?;stamps.push(s);bytes.push(b);}
 if id(&dir.metadata().map_err(|_|"ROOT_HOLD")?)!=initial{return Err("UNSTABLE_ROOT")}
 boundary.check()?;Ok(Pass{root:initial,stamps,bytes})
}
fn equal_pass(a:&Pass,b:&Pass)->bool{a.root==b.root&&a.stamps==b.stamps&&a.bytes==b.bytes}
pub fn observe_epoch_recovery(root:&Path,identity:&str,keys:[[u8;32];3],trust:&str,before:&[u8],external:&EpochAnchor,t:&Transition,pin:&str)->Result<EpochRecovery,&'static str>{
 let s=reconstruct(identity,keys,trust,before,external)?;
 let (next,i,row)=candidate(&s,external.epoch,t)?;
 if intent_pin(&i)!=pin{return Err("INTENT_PIN_MISMATCH")}
 let mut wire=serde_json::to_vec(&i).map_err(|_|"INTENT_WIRE")?;wire.push(10);
 let boundary=Boundary::open(root)?;let ancestry=boundary.ancestry()?;
 let first=epoch_pass(&boundary,pin)?;let middle=epoch_pass(&boundary,pin)?;
 if !equal_pass(&first,&middle){return Err("UNSTABLE_EVIDENCE")}drop(first);
 let observed=middle.bytes[0].as_ref().ok_or("JOURNAL_MISSING")?;
 let classification=if observed==before{EpochClass::Original}
 else if observed==&next.journal{reconstruct(identity,keys,trust,observed,&i.after)?;EpochClass::Complete}
 else if let Some(tail)=observed.strip_prefix(before){if row.starts_with(tail){EpochClass::Partial{matching_bytes:tail.len()}}else{EpochClass::Divergent}}
 else{EpochClass::Divergent};
 let r=EpochRecovery{intent_pin:pin.into(),classification,observed_sha256:hash(observed),observed_bytes:observed.len(),intent:evidence(&middle.bytes[1],&wire),append:evidence(&middle.bytes[2],&row),lock:evidence(&middle.bytes[3],pin.as_bytes()),inventory:middle.stamps.clone(),ancestry,authority:"HOLD".into(),mutation_authorized:false,atomic:false};
 let last=epoch_pass(&boundary,pin)?;if !equal_pass(&middle,&last){return Err("UNSTABLE_EVIDENCE")}Ok(r)
}
#[cfg(test)]
mod recovery_tests{
 use super::*;use ed25519_dalek::{SigningKey,Signer};
 #[test]fn all_prefixes_and_divergence(){
 let sk=[4,5,6].map(|x|SigningKey::from_bytes(&[x;32]));let keys=sk.each_ref().map(|k|k.verifying_key().to_bytes());
 let identity="b".repeat(64);let trust=scheduler_trust(&identity,keys);let g=genesis_anchor(&identity,keys,&trust).unwrap();
 let mut t=Transition{scheduler:identity.clone(),trust:trust.clone(),previous:g.head.clone(),from:0,to:90,signatures:Default::default()};
 t.signatures=std::array::from_fn(|j|hex::encode(sk[j].sign(&epoch_message(&t,WITNESSES[j])).to_bytes()));
 let s=bootstrap(&identity,keys,&trust).unwrap();let (_,i,row)=candidate(&s,0,&t).unwrap();let pin=intent_pin(&i);
 let root=std::env::temp_dir().join(format!("neon186-recovery-{}",std::process::id()));fs::create_dir(&root).unwrap();
 let jp=root.join("epoch.jsonl");let mut wire=serde_json::to_vec(&i).unwrap();wire.push(10);
 fs::write(root.join(format!("{pin}.intent.json")),wire).unwrap();fs::write(root.join(format!("{pin}.append.bin")),&row).unwrap();fs::write(root.join("epoch.lock"),pin.as_bytes()).unwrap();
 for n in 0..=row.len(){
 fs::write(&jp,&row[..n]).unwrap();let r=observe_epoch_recovery(&root,&identity,keys,&trust,b"",&g,&t,&pin).unwrap();
 let expected=if n==0{EpochClass::Original}else if n==row.len(){EpochClass::Complete}else{EpochClass::Partial{matching_bytes:n}};
 assert_eq!(r.classification,expected);assert_eq!(r.authority,"HOLD");assert!(!r.mutation_authorized);assert_eq!(r.intent.status,"EXACT");assert_eq!(r.append.status,"EXACT");assert_eq!(r.lock.status,"EXACT");assert_eq!(fs::read(&jp).unwrap(),row[..n]);
 }
 fs::write(&jp,b"invalid").unwrap();let r=observe_epoch_recovery(&root,&identity,keys,&trust,b"",&g,&t,&pin).unwrap();assert_eq!(r.classification,EpochClass::Divergent);
 fs::remove_file(root.join("epoch.lock")).unwrap();let r=observe_epoch_recovery(&root,&identity,keys,&trust,b"",&g,&t,&pin).unwrap();assert_eq!(r.lock.status,"MISSING");
 fs::remove_dir_all(root).unwrap();
 }
}

pub fn verify_epoch_recovery(receipt:&EpochRecovery,external_seal:&str,root:&Path,identity:&str,keys:[[u8;32];3],trust:&str,before:&[u8],external:&EpochAnchor,t:&Transition,pin:&str)->Result<(),&'static str>{
 if recovery_seal(receipt)!=external_seal{return Err("RECEIPT_PIN_MISMATCH")}
 if &observe_epoch_recovery(root,identity,keys,trust,before,external,t,pin)?!=receipt{return Err("OBSERVATION_MISMATCH")}Ok(())
}
#[cfg(test)]
mod interruption_tests{
 use super::*;use ed25519_dalek::{SigningKey,Signer};
 use std::{process::{Command,Stdio},time::{Instant,Duration},os::unix::process::ExitStatusExt};
 fn fixture()->(String,[[u8;32];3],String,EpochAnchor,Transition,String,usize){
 let sk=[7,8,9].map(|x|SigningKey::from_bytes(&[x;32]));let keys=sk.each_ref().map(|k|k.verifying_key().to_bytes());
 let identity="c".repeat(64);let trust=scheduler_trust(&identity,keys);let g=genesis_anchor(&identity,keys,&trust).unwrap();
 let mut t=Transition{scheduler:identity.clone(),trust:trust.clone(),previous:g.head.clone(),from:0,to:90,signatures:Default::default()};
 t.signatures=std::array::from_fn(|j|hex::encode(sk[j].sign(&epoch_message(&t,WITNESSES[j])).to_bytes()));
 let s=bootstrap(&identity,keys,&trust).unwrap();let (_,i,row)=candidate(&s,0,&t).unwrap();(identity,keys,trust,g,t,intent_pin(&i),row.len())
 }
 #[test]fn child(){
 let Ok(root)=std::env::var("NEON187_ROOT")else{return};let stop=std::env::var("NEON187_STOP").unwrap();
 let (identity,keys,trust,g,t,pin,_)=fixture();restore_scheduler(&identity,keys,&trust,b"",&g).unwrap();
 let root=Path::new(&root);
 advance_epoch_checkpointed(root,&t,&pin,&mut |stage|{if stage==stop{fs::write(root.join("ready"),stage.as_bytes()).unwrap();loop{std::thread::park()}}}).unwrap();
 panic!("checkpoint not reached");
 }
 #[test]fn external_termination_matrix(){
 let (identity,keys,trust,g,t,pin,n)=fixture();
 let root=std::env::temp_dir().join(format!("neon187-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir(&root).unwrap();
 for (j,stage) in ["LOCK","INTENT","SIDECARS","PREWRITE","PARTIAL","WRITTEN","SYNCED","REPLAYED","UNLINKED","RELEASED"].iter().enumerate(){
 let dir=root.join(stage);fs::create_dir(&dir).unwrap();let jp=dir.join("epoch.jsonl");fs::write(&jp,b"").unwrap();
 let mut child=Command::new(std::env::current_exe().unwrap()).args(["--exact","interruption_tests::child","--nocapture"]).env("NEON187_ROOT",&dir).env("NEON187_STOP",stage).stdout(Stdio::null()).spawn().unwrap();
 let deadline=Instant::now()+Duration::from_secs(30);
 loop{if fs::read(dir.join("ready")).ok().as_deref()==Some(stage.as_bytes()){break}
 if child.try_wait().unwrap().is_some(){panic!("child exited before {stage}")}
 if Instant::now()>=deadline{let _=child.kill();let _=child.wait();panic!("checkpoint timeout {stage}")}
 std::thread::sleep(Duration::from_millis(5));}
 child.kill().unwrap();assert_eq!(child.wait().unwrap().signal(),Some(9));
 let before=fs::read(&jp).unwrap();let r=observe_epoch_recovery(&dir,&identity,keys,&trust,b"",&g,&t,&pin).unwrap();
 assert_eq!(r.classification,if j<4{EpochClass::Original}else if j==4{EpochClass::Partial{matching_bytes:n/2}}else{EpochClass::Complete});
 assert_eq!(r.intent.status,if j<1{"MISSING"}else{"EXACT"});
 assert_eq!(r.append.status,if j<2{"MISSING"}else{"EXACT"});
 assert_eq!(r.lock.status,if j<8{"EXACT"}else{"MISSING"});
 assert_eq!(r.authority,"HOLD");assert!(!r.mutation_authorized);assert!(!r.atomic);
 let seal=recovery_seal(&r);verify_epoch_recovery(&r,&seal,&dir,&identity,keys,&trust,b"",&g,&t,&pin).unwrap();
 let mut altered=r.clone();altered.mutation_authorized=true;
 assert_eq!(verify_epoch_recovery(&altered,&seal,&dir,&identity,keys,&trust,b"",&g,&t,&pin),Err("RECEIPT_PIN_MISMATCH"));
 assert_eq!(verify_epoch_recovery(&altered,&recovery_seal(&altered),&dir,&identity,keys,&trust,b"",&g,&t,&pin),Err("OBSERVATION_MISMATCH"));
 assert_eq!(fs::read(&jp).unwrap(),before);
 }
 fs::remove_dir_all(root).unwrap();
 }
}
