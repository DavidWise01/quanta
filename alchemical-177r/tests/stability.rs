use alchemical_169r::*;
use alchemical_171r::{plan,commitment};
use alchemical_177r::{issue,seal as stable_seal,verify};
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
 let root=std::env::temp_dir().join(format!("neon177-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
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
 use alchemical_177r::parse_mount;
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
