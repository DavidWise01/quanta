use daybreak_xcviii_succession::{hash,Row,persistent,recovery::{recover,State}};
use fs2::FileExt;
use std::{fs::{self,OpenOptions},path::Path,process::Command};
fn evidence(mask:u8)->(Row,Row,Vec<u8>,Vec<u8>){
 let a=Row::new(hash(b"genesis"),b"original",b"complete");
 let b=Row::new(a.commitment,b"pending",b"finished");
 let mut old=a.encode().to_vec();let mut pending=old.clone();pending.extend_from_slice(&b.encode());
 if mask&1==0{old[0]^=1;} if mask&2==0{pending[128]^=1;}
 (a,b,old,pending)
}
#[test]
fn evidence_child(){
 let Ok(role)=std::env::var("DB98R7_ROLE") else{return};
 let mask:u8=std::env::var("DB98R7_MASK").unwrap().parse().unwrap();
 let root=std::path::PathBuf::from(std::env::var_os("DB98R7_ROOT").unwrap());
 let (a,b,old,pending)=evidence(mask);let g=hash(b"genesis");
 let pairs:&[(&[u8],&[u8])]=&[(b"original",b"complete")];
 let pred=if mask&4!=0{a.commitment}else{hash(b"wrong predecessor")};
 let succ=if mask&8!=0{b.commitment}else{hash(b"wrong successor")};
 let p=root.join("registry.bin");let q=root.join("registry.pending");
 match role.as_str(){
 "A"=>{let lock=OpenOptions::new().create(true).read(true).write(true).open(root.join("registry.lock")).unwrap();lock.lock_exclusive().unwrap();
 if q.exists(){assert_eq!(fs::read(&p).unwrap(),old);assert_eq!(fs::read(&q).unwrap(),pending);
 let authentic=old==a.encode() && pending==evidence(15).3 && pred==a.commitment && succ==b.commitment;assert_eq!(authentic,mask==15);
 }else{assert_eq!(mask,15);assert_eq!(fs::read(&p).unwrap(),pending);}},
 "B"=>{let result=recover(&root,g,pairs,pred,b"pending",b"finished",succ);if mask==15{assert_eq!(result.unwrap(),State::Recovered);}else{assert_eq!(result.unwrap_err().kind(),std::io::ErrorKind::InvalidData);assert_eq!(fs::read(&p).unwrap(),old);assert_eq!(fs::read(&q).unwrap(),pending);}},
 "C"=>{assert_eq!(persistent::append(&root,g,pairs,pred,b"competing",b"foreign").unwrap_err().kind(),std::io::ErrorKind::InvalidData);},
 _=>panic!("unknown role")
 }
}
fn child(root:&Path,mask:u8,role:char){
 assert!(Command::new(std::env::current_exe().unwrap()).args(["--exact","evidence_child"]).env("DB98R7_ROOT",root).env("DB98R7_MASK",mask.to_string()).env("DB98R7_ROLE",role.to_string()).status().unwrap().success());
}
#[test]
fn all_evidence_permutations(){
 let base=std::env::temp_dir().join(format!("db98r7-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir(&base).unwrap();
 for order in ["ABC","ACB","BAC","BCA","CAB","CBA"]{
 for mask in 0..16{
 let root=base.join(format!("{order}-{mask}"));fs::create_dir(&root).unwrap();
 let (a,b,old,pending)=evidence(mask);let p=root.join("registry.bin");let q=root.join("registry.pending");
 fs::write(&p,&old).unwrap();fs::write(&q,&pending).unwrap();
 for role in order.chars(){child(&root,mask,role);}
 if mask==15{
 assert_eq!(fs::read(&p).unwrap(),pending);assert!(!q.exists());
 assert_eq!(recover(&root,hash(b"genesis"),&[(b"original",b"complete")],a.commitment,b"pending",b"finished",b.commitment).unwrap(),State::Completed);
 assert!(persistent::append(&root,hash(b"genesis"),&[(b"original",b"complete"),(b"pending",b"finished")],b.commitment,b"pending",b"finished").is_err());
 }else{assert_eq!(fs::read(&p).unwrap(),old);assert_eq!(fs::read(&q).unwrap(),pending);}
 }
 }
 fs::remove_dir_all(base).unwrap();
}
