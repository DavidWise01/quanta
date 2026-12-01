use alchemical_169r::*;
use alchemical_171r::*;
use ed25519_dalek::{SigningKey,Signer};
fn receipt(id:&str)->Sealed{
 let z="a".repeat(64);
 let r=Receipt{schema:"ALCHEMICAL-168R:v1".into(),native_verifier:z.clone(),statistical_verifier:z.clone(),runtime_context:z.clone(),report:id.into(),baseline:z.clone(),observed:z.clone(),source:z.clone(),workload:z.clone(),anchor:z.clone(),trust:z,samples:288,contrasts:48,status:"RECONSTRUCTED_AND_SIGNATURES_VERIFIED".into(),authority:"HOLD".into(),mutation_authorized:false,independent_custody:"NOT_ESTABLISHED".into()};
 Sealed{seal:seal(&r),receipt:r}
}
#[test]
fn all_prefixes(){
 let sk=[1,2,3].map(|x|SigningKey::from_bytes(&[x;32]));
 let keys=sk.each_ref().map(|k|k.verifying_key().to_bytes());
 let t=trust(keys);let registry="b".repeat(64);let zero="0".repeat(64);
 let p=Policy{registry:&registry,keys,external_trust:&t};let a=Anchor{count:0,head:&zero};
 let signed=|n:u64,prev:&str,id:&str|{
 let mut e=Entry{registry:registry.clone(),sequence:n,previous:prev.into(),sealed:receipt(id),witness_trust:t.clone(),signatures:Default::default(),head:String::new()};
 e.signatures=std::array::from_fn(|j|hex::encode(sk[j].sign(&message(&e,ROLES[j])).to_bytes()));e.head=head(&e);e
 };
 let e1=signed(1,&zero,&"c".repeat(64));let before=prepare(b"",&p,&a,&zero,&e1).unwrap();
 let pin=Anchor{count:1,head:&e1.head};let e2=signed(2,&e1.head,&"d".repeat(64));
 let (i,row)=plan(&before,&p,&pin,&e1.head,&e2).unwrap();let c=commitment(&i);
 for n in 0..=row.len(){
 let mut b=before.clone();b.extend_from_slice(&row[..n]);
 let o=observe(&i,&c,&before,&row,&b,&p,&pin).unwrap();
 assert_eq!(o.class,if n==0{Class::Original}else if n==row.len(){Class::Complete}else{Class::Incomplete{matching_bytes:n}});
 assert_eq!(o.authority,"HOLD");assert!(!o.mutation_authorized);
 }
 let mut b=before.clone();b[0]^=1;assert_eq!(observe(&i,&c,&before,&row,&b,&p,&pin).unwrap().class,Class::Divergent);
 let mut b=before.clone();b.extend_from_slice(&row);b.push(0);assert_eq!(observe(&i,&c,&before,&row,&b,&p,&pin).unwrap().class,Class::Divergent);
 let mut b=before.clone();b.push(row[0]^1);assert_eq!(observe(&i,&c,&before,&row,&b,&p,&pin).unwrap().class,Class::Divergent);
 assert_eq!(observe(&i,&c,&before,&row,&before[..before.len()-1],&p,&pin).unwrap().class,Class::Divergent);
 let mut altered=i.clone();altered.after_head=zero.clone();
 assert_eq!(observe(&altered,&c,&before,&row,&before,&p,&pin),Err("INTENT_PIN_MISMATCH"));
 assert_eq!(observe(&altered,&commitment(&altered),&before,&row,&before,&p,&pin),Err("INTENT_CONTEXT_MISMATCH"));
 println!("qualified {} authorized prefix states; synthetic bytes only",row.len()+1);
}
