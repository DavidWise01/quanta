use alchemical_169r::*;
use ed25519_dalek::{SigningKey,Signer};
fn receipt(id:&str)->Sealed{
 let z="a".repeat(64);
 let r=Receipt{schema:"ALCHEMICAL-168R:v1".into(),native_verifier:z.clone(),statistical_verifier:z.clone(),runtime_context:z.clone(),report:id.into(),baseline:z.clone(),observed:z.clone(),source:z.clone(),workload:z.clone(),anchor:z.clone(),trust:z,samples:288,contrasts:48,status:"RECONSTRUCTED_AND_SIGNATURES_VERIFIED".into(),authority:"HOLD".into(),mutation_authorized:false,independent_custody:"NOT_ESTABLISHED".into()};
 Sealed{seal:seal(&r),receipt:r}
}
#[test]
fn succession(){
 let sk=[1,2,3].map(|x|SigningKey::from_bytes(&[x;32]));
 let keys=sk.each_ref().map(|k|k.verifying_key().to_bytes());
 let t=trust(keys);let registry="b".repeat(64);let zero="0".repeat(64);
 let p=Policy{registry:&registry,keys,external_trust:&t};
 let a=Anchor{count:0,head:&zero};
 let signed=|n:u64,prev:&str,id:&str|{
 let mut e=Entry{registry:registry.clone(),sequence:n,previous:prev.into(),sealed:receipt(id),witness_trust:t.clone(),signatures:Default::default(),head:String::new()};
 e.signatures=std::array::from_fn(|j|hex::encode(sk[j].sign(&message(&e,ROLES[j])).to_bytes()));e.head=head(&e);e
 };
 let e=signed(1,&zero,&"c".repeat(64));
 let first=prepare(b"",&p,&a,&zero,&e).unwrap();
 let e2=signed(2,&e.head,&"d".repeat(64));
 let mut both=first.clone();both.extend(prepare(&first,&p,&a,&e.head,&e2).unwrap());
 let pin=Anchor{count:2,head:&e2.head};
 let s=replay(&both,&p,&pin).unwrap();assert_eq!(s.count,2);assert_eq!(s.head,e2.head);assert_eq!(s.authority,"HOLD");
 assert_eq!(replay(&first,&p,&pin),Err("ROLLBACK_DETECTED"));
 assert_eq!(replay(&both[..both.len()-1],&p,&pin),Err("TORN_JOURNAL"));
 assert_eq!(prepare(&first,&p,&a,&zero,&e2),Err("STALE_HEAD"));
 let dup=signed(2,&e.head,&e.sealed.receipt.report);
 assert_eq!(prepare(&first,&p,&a,&e.head,&dup),Err("REPORT_REPLAY"));
 let mut swapped=e2.clone();swapped.signatures.swap(0,1);swapped.head=head(&swapped);
 assert_eq!(prepare(&first,&p,&a,&e.head,&swapped),Err("SIGNATURE_INVALID"));
 let mut changed=e2.clone();changed.sealed.receipt.samples=289;
 assert_eq!(prepare(&first,&p,&a,&e.head,&changed),Err("RECEIPT_SCOPE"));
 let alternate=signed(2,&e.head,&"e".repeat(64));
 let mut fork=first.clone();fork.extend(prepare(&first,&p,&a,&e.head,&alternate).unwrap());
 assert_eq!(replay(&fork,&p,&pin),Err("ANCHOR_MISMATCH"));
 assert_eq!(replay(&fork,&p,&Anchor{count:2,head:&alternate.head}).unwrap().count,2);
}
