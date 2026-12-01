use alchemical_169r::*;
use alchemical_170r::append_fixture;
use ed25519_dalek::{SigningKey,Signer};
struct Temp(std::path::PathBuf);
impl Drop for Temp{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
#[test]
fn persistent_succession(){
 let root=Temp(std::env::temp_dir().join(format!("neon170-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos())));
 std::fs::create_dir(&root.0).unwrap();
 let jp=root.0.join("qualification.jsonl");let lp=root.0.join("qualification.lock");
 std::fs::write(&jp,b"").unwrap();
 let sk=[1,2,3].map(|x|SigningKey::from_bytes(&[x;32]));
 let keys=sk.each_ref().map(|k|k.verifying_key().to_bytes());
 let trust=trust(keys);let registry="b".repeat(64);let zero="0".repeat(64);
 let p=Policy{registry:&registry,keys,external_trust:&trust};let a=Anchor{count:0,head:&zero};
 let signed=|n:u64,prev:&str,id:&str|{
 let z="a".repeat(64);
 let r=Receipt{schema:"ALCHEMICAL-168R:v1".into(),native_verifier:z.clone(),statistical_verifier:z.clone(),runtime_context:z.clone(),report:id.into(),baseline:z.clone(),observed:z.clone(),source:z.clone(),workload:z.clone(),anchor:z.clone(),trust:z,samples:288,contrasts:48,status:"RECONSTRUCTED_AND_SIGNATURES_VERIFIED".into(),authority:"HOLD".into(),mutation_authorized:false,independent_custody:"NOT_ESTABLISHED".into()};
 let mut e=Entry{registry:registry.clone(),sequence:n,previous:prev.into(),sealed:Sealed{seal:seal(&r),receipt:r},witness_trust:trust.clone(),signatures:Default::default(),head:String::new()};
 e.signatures=std::array::from_fn(|j|hex::encode(sk[j].sign(&message(&e,ROLES[j])).to_bytes()));e.head=head(&e);e
 };
 let e=signed(1,&zero,&"c".repeat(64));let s=append_fixture(&root.0,&p,&a,&zero,&e).unwrap();
 assert_eq!(s.count,1);assert_eq!(s.authority,"HOLD");assert!(!lp.exists());
 let first=std::fs::read(&jp).unwrap();
 let e2=signed(2,&e.head,&"d".repeat(64));let pin=Anchor{count:1,head:&e.head};
 let s=append_fixture(&root.0,&p,&pin,&e.head,&e2).unwrap();
 assert_eq!(s.count,2);assert_eq!(s.head,e2.head);assert!(!lp.exists());
 let both=std::fs::read(&jp).unwrap();assert!(both.starts_with(&first));
 assert_eq!(replay(&both,&p,&Anchor{count:2,head:&e2.head}).unwrap(),s);
 assert_eq!(append_fixture(&root.0,&p,&pin,&e2.head,&e2),Err("REPORT_REPLAY"));
 assert!(lp.exists());assert_eq!(std::fs::read(&jp).unwrap(),both);
 assert_eq!(append_fixture(&root.0,&p,&pin,&e2.head,&e2),Err("LOCK_HOLD"));
}
