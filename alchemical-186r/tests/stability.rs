use alchemical_169r::*;
use alchemical_171r::{plan,commitment};
use alchemical_186r::{issue,seal as stable_seal,verify};
use ed25519_dalek::{SigningKey,Signer};
use std::fs;
fn fixture()->(Entry,[[u8;32];3],String,String,String){
 let sk=[1,2,3].map(|x|SigningKey::from_bytes(&[x;32]));
 let keys=sk.each_ref().map(|k|k.verifying_key().to_bytes());
 let t=trust(keys);let reg="b".repeat(64);let zero="0".repeat(64);let z="a".repeat(64);
 let r=Receipt{schema:"ALCHEMICAL-168R:v1".into(),native_verifier:z.clone(),statistical_verifier:z.clone(),runtime_context:z.clone(),report:"c".repeat(64),baseline:z.clone(),observed:z.clone(),source:z.clone(),workload:z.clone(),anchor:z.clone(),trust:z,samples:288,contrasts:48,status:"RECONSTRUCTED_AND_SIGNATURES_VERIFIED".into(),authority:"HOLD".into(),mutation_authorized:false,independent_custody:"NOT_ESTABLISHED".into()};
 let mut e=Entry{registry:reg.clone(),sequence:1,previous:zero.clone(),sealed:Sealed{seal:seal(&r),receipt:r},witness_trust:t.clone(),signatures:Default::default(),head:String::new()};
 e.signatures=std::array::from_fn(|j|hex::encode(sk[j].sign(&message(&e,ROLES[j])).to_bytes()));e.head=head(&e);
 (e,keys,t,reg,zero)
}

#[test]
fn stability_matrix(){
 let (e,keys,t,reg,zero)=fixture();
 let p=Policy{registry:&reg,keys,external_trust:&t};let a=Anchor{count:0,head:&zero};
 let (i,row)=plan(b"",&p,&a,&zero,&e).unwrap();let pin=commitment(&i);
 let root=std::env::temp_dir().join(format!("neon186-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
 fs::create_dir(&root).unwrap();
 let mut wire=serde_json::to_vec(&i).unwrap();wire.push(10);
 for scenario in 0..12{
 let parent=root.join(scenario.to_string());fs::create_dir(&parent).unwrap();let dir=parent.join("fixture");fs::create_dir(&dir).unwrap();
 let jp=dir.join("qualification.jsonl");let ip=dir.join(format!("{pin}.intent.json"));let ap=dir.join(format!("{pin}.append.bin"));let lp=dir.join("qualification.lock");
 fs::write(&jp,b"").unwrap();fs::write(&ip,&wire).unwrap();fs::write(&ap,&row).unwrap();fs::write(&lp,zero.as_bytes()).unwrap();
 let r=issue(&dir,b"",&p,&a,&zero,&e,&pin,&mut |stage|{
 if stage!=if scenario==6{2}else{1}{return}
 match scenario{
 1=>fs::write(&jp,&row).unwrap(),
 2=>fs::write(&ip,b"changed").unwrap(),
 3=>{fs::rename(&ap,dir.join("old")).unwrap();fs::write(&ap,&row).unwrap();},
 4=>fs::remove_file(&lp).unwrap(),
 5=>{fs::remove_file(&lp).unwrap();std::os::unix::fs::symlink(&ip,&lp).unwrap();},
 6=>fs::write(&lp,b"changed after reconstruction").unwrap(),
 7=>{fs::rename(&jp,dir.join("old")).unwrap();fs::write(&jp,b"").unwrap();},
 8=>{fs::rename(&dir,parent.join("moved")).unwrap();fs::create_dir(&dir).unwrap();},
 9=>{fs::rename(&parent,root.join("moved-parent")).unwrap();fs::create_dir(&parent).unwrap();fs::create_dir(&dir).unwrap();},
 10=>{fs::rename(&dir,parent.join("moved")).unwrap();std::os::unix::fs::symlink(parent.join("moved"),&dir).unwrap();},
 11=>{fs::rename(&parent,root.join("symlink-parent")).unwrap();std::os::unix::fs::symlink(root.join("symlink-parent"),&parent).unwrap();},
 _=>{}
 }
 });
 if scenario==0{let r=r.unwrap();assert_eq!(r.passes,3);assert!(!r.atomic);assert_eq!(r.authority,"HOLD");verify(&r,&stable_seal(&r),&dir,b"",&p,&a,&zero,&e,&pin).unwrap();}
 else{assert!(r.is_err(),"scenario {scenario} admitted");}
 }
 fs::remove_dir_all(root).unwrap();
}

#[test]
fn mount_parser(){
 use alchemical_186r::parse_mount;
 assert_eq!(parse_mount("pos:\t0\nmnt_id:\t42\n"),Ok(42));
 for bad in ["","mnt_id: 0","mnt_id: x","mnt_id: 1\nmnt_id: 2","mnt_id: 18446744073709551616"]{assert_eq!(parse_mount(bad),Err("MOUNT_ID_HOLD"));}
}
#[test]
fn resource_bounds(){
 let (e,keys,t,reg,zero)=fixture();
 let p=Policy{registry:&reg,keys,external_trust:&t};let a=Anchor{count:0,head:&zero};
 let (i,_)=plan(b"",&p,&a,&zero,&e).unwrap();let pin=commitment(&i);
 let depth=std::path::PathBuf::from(format!("/{}",vec!["d";33].join("/")));
 assert_eq!(issue(&depth,b"",&p,&a,&zero,&e,&pin,&mut |_|{}),Err("DEPTH_LIMIT"));
 let long=std::path::PathBuf::from(format!("/{}","a".repeat(4096)));
 assert_eq!(issue(&long,b"",&p,&a,&zero,&e,&pin,&mut |_|{}),Err("PATH_LIMIT"));
}

#[test]
fn descriptor_child(){
 let Ok(budget)=std::env::var("NEON186_BUDGET")else{return};
 let budget:usize=budget.parse().unwrap();
 let (e,keys,t,reg,zero)=fixture();
 let p=Policy{registry:&reg,keys,external_trust:&t};let a=Anchor{count:0,head:&zero};
 let (i,row)=plan(b"",&p,&a,&zero,&e).unwrap();let pin=commitment(&i);
 let root=std::env::temp_dir().join(format!("neon186-budget-{}",std::process::id()));
 fs::create_dir(&root).unwrap();
 let depth=root.components().filter(|c|matches!(c,std::path::Component::Normal(_))).count();
 let mut dir=root.clone();
 for _ in depth..32{dir.push("d");fs::create_dir(&dir).unwrap();}
 fs::write(dir.join("qualification.jsonl"),b"").unwrap();
 let mut wire=serde_json::to_vec(&i).unwrap();wire.push(10);
 fs::write(dir.join(format!("{pin}.intent.json")),wire).unwrap();
 fs::write(dir.join(format!("{pin}.append.bin")),row).unwrap();
 fs::write(dir.join("qualification.lock"),zero.as_bytes()).unwrap();
 use std::os::fd::{AsRawFd,FromRawFd};
 let original=std::fs::File::open("/dev/null").unwrap();
 let high=unsafe{libc::fcntl(original.as_raw_fd(),libc::F_DUPFD_CLOEXEC,128)};
 assert!(high>=128);let sparse=unsafe{std::fs::File::from_raw_fd(high)};drop(original);
 fn inventory()->Vec<i32>{
 let mut v=fs::read_dir("/proc/self/fd").unwrap().filter_map(|x|x.ok()?.file_name().to_str()?.parse::<i32>().ok()).collect::<Vec<_>>();
 v.retain(|fd|unsafe{libc::fcntl(*fd,libc::F_GETFD)}>=0);v.sort_unstable();v
 }
 let baseline=inventory();
 let mut old=libc::rlimit{rlim_cur:0,rlim_max:0};
 assert_eq!(unsafe{libc::getrlimit(libc::RLIMIT_NOFILE,&mut old)},0);
 // Find highest existing fd, not merely the number of occupied slots.
 let mut target=0u64;let mut free=0usize;
 while free<budget{if !baseline.contains(&(target as i32)){free+=1;}target+=1;}
 assert!(target<=old.rlim_max);
 let limited=libc::rlimit{rlim_cur:target,rlim_max:old.rlim_max};
 assert_eq!(unsafe{libc::setrlimit(libc::RLIMIT_NOFILE,&limited)},0);
 alchemical_186r::reset_usage().unwrap();
 let result=issue(&dir,b"",&p,&a,&zero,&e,&pin,&mut |_|{});
 let u=alchemical_186r::usage();
 assert_eq!(unsafe{libc::setrlimit(libc::RLIMIT_NOFILE,&old)},0);
 assert_eq!(u.live,0);
 assert_eq!(inventory(),baseline);assert_eq!(u.pending,0);
 assert!(u.peak<=36);
 if budget>=36{assert!(result.is_ok(),"{result:?}");assert_eq!(u.peak,36);}
 else{assert_eq!(result,Err("DESCRIPTOR_EXHAUSTED"));}
 println!("budget={budget} reserved_peak={} live={} pending={} attempts={} baseline={:?} after={:?}",u.peak,u.live,u.pending,u.attempts,baseline,inventory());drop(sparse);
 fs::remove_dir_all(root).unwrap();
}
#[test]
fn exhaustion_matrix(){
 for budget in [0,1,8,16,32,33,34,35,36,40]{
 let status=std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact","descriptor_child","--nocapture"]).env("NEON186_BUDGET",budget.to_string()).status().unwrap();
 assert!(status.success(),"budget {budget}");
 }
}
