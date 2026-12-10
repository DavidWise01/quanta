use daybreak_xcviii_succession::{hash,Row,persistent,recovery::{recover,State}};
use fs2::FileExt;
use std::{fs::{self,OpenOptions},path::Path,process::{Command,Stdio},time::{Duration,Instant}};
fn wait(p:&Path) {let t=Instant::now();while !p.exists(){assert!(t.elapsed()<Duration::from_secs(15),"barrier timeout");std::thread::sleep(Duration::from_millis(5));}}
fn evidence()->(Row,Row,Vec<u8>){let a=Row::new(hash(b"genesis"),b"original",b"complete");let b=Row::new(a.commitment,b"pending",b"finished");let mut v=a.encode().to_vec();v.extend_from_slice(&b.encode());(a,b,v)}
#[test]
fn triad_child(){
 let Ok(role)=std::env::var("DB98R5_ROLE") else{return};
 let root=std::path::PathBuf::from(std::env::var_os("DB98R5_ROOT").unwrap());
 let (a,b,expected)=evidence();let g=hash(b"genesis");let pairs:&[(&[u8],&[u8])]=&[(b"original",b"complete")];
 fs::write(root.join(format!("ready-{role}")),b"ready").unwrap();if std::env::var_os("DB98R6_ORDERED").is_some(){wait(&root.join(format!("go-{role}")));}else{wait(&root.join("go"));}
 match role.as_str(){
 "A"=>{let lock=OpenOptions::new().create(true).read(true).write(true).open(root.join("registry.lock")).unwrap();lock.lock_exclusive().unwrap();let raw=fs::read(root.join("registry.bin")).unwrap();if raw==a.encode(){assert_eq!(fs::read(root.join("registry.pending")).unwrap(),expected);}else{assert_eq!(raw,expected);assert!(!root.join("registry.pending").exists());}},
 "B"=>assert_eq!(recover(&root,g,pairs,a.commitment,b"pending",b"finished",b.commitment).unwrap(),State::Recovered),
 "C"=>assert_eq!(persistent::append(&root,g,pairs,a.commitment,b"competing",b"foreign").unwrap_err().kind(),std::io::ErrorKind::InvalidData),
 _=>panic!("unknown role")
 }
}
#[test]
fn triadic_recovery(){
 let base=std::env::temp_dir().join(format!("db98r5-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir(&base).unwrap();
 let (a,b,expected)=evidence();let g=hash(b"genesis");
 for i in 0..16{
 let root=base.join(i.to_string());fs::create_dir(&root).unwrap();fs::write(root.join("registry.bin"),a.encode()).unwrap();fs::write(root.join("registry.pending"),&expected).unwrap();
 let mut children:Vec<_>=["A","B","C"].iter().map(|role|Command::new(std::env::current_exe().unwrap()).args(["--exact","triad_child"]).env("DB98R5_ROLE",role).env("DB98R5_ROOT",&root).stdout(Stdio::null()).spawn().unwrap()).collect();
 for role in ["A","B","C"]{wait(&root.join(format!("ready-{role}")));}fs::write(root.join("go"),b"go").unwrap();
 for c in &mut children{assert!(c.wait().unwrap().success());}
 assert_eq!(fs::read(root.join("registry.bin")).unwrap(),expected);assert!(!root.join("registry.pending").exists());
 assert_eq!(recover(&root,g,&[(b"original",b"complete")],a.commitment,b"pending",b"finished",b.commitment).unwrap(),State::Completed);
 assert!(persistent::append(&root,g,&[(b"original",b"complete"),(b"pending",b"finished")],b.commitment,b"pending",b"finished").is_err());
 assert_eq!(fs::read(root.join("registry.bin")).unwrap(),expected);
 }
 fs::remove_dir_all(base).unwrap();
}

#[test]
fn deterministic_permutations(){
 let base=std::env::temp_dir().join(format!("db98r6-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir(&base).unwrap();
 let (a,b,expected)=evidence();let g=hash(b"genesis");
 for order in ["ABC","ACB","BAC","BCA","CAB","CBA"]{
 for mask in 0..16{
 let root=base.join(format!("{order}-{mask}"));fs::create_dir(&root).unwrap();
 fs::write(root.join("registry.bin"),a.encode()).unwrap();fs::write(root.join("registry.pending"),&expected).unwrap();
 let mut children:Vec<_>=["A","B","C"].iter().map(|role|(role.to_string(),Command::new(std::env::current_exe().unwrap()).args(["--exact","triad_child"]).env("DB98R5_ROLE",role).env("DB98R5_ROOT",&root).env("DB98R6_ORDERED","1").stdout(Stdio::null()).spawn().unwrap())).collect();
 for role in ["A","B","C"]{wait(&root.join(format!("ready-{role}")));}
 for role in order.chars(){
 let id=role.to_string();
 fs::write(root.join(format!("go-{id}")),b"go").unwrap();
 let child=children.iter_mut().find(|(r,_)|r==&id).unwrap();
 assert!(child.1.wait().unwrap().success());
 }
 assert_eq!(fs::read(root.join("registry.bin")).unwrap(),expected);
 assert!(!root.join("registry.pending").exists());
 assert_eq!(recover(&root,g,&[(b"original",b"complete")],a.commitment,b"pending",b"finished",b.commitment).unwrap(),State::Completed);
 assert!(persistent::append(&root,g,&[(b"original",b"complete"),(b"pending",b"finished")],b.commitment,b"pending",b"finished").is_err());
 assert_eq!(fs::read(root.join("registry.bin")).unwrap(),expected);
 }
 }
 fs::remove_dir_all(base).unwrap();
}
