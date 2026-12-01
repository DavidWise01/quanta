use alchemical_166r::*;
use ed25519_dalek::{SigningKey,Signer};
#[test]
fn coordinated_repinning(){
 let signers=[1,2,3].map(|x|SigningKey::from_bytes(&[x;32]));
 let keys=signers.each_ref().map(|k|k.verifying_key().to_bytes());
 let t=trust(keys);
 let m=Manifest{report:hash(b"report"),baseline:hash(b"baseline"),observed:hash(b"observed"),source:hash(b"source"),workload:hash(b"workload"),trust:t.clone()};
 let a=anchor(&m);
 let sign=|m:&Manifest|std::array::from_fn(|j|signers[j].sign(&message(m,ROLES[j])).to_bytes());
 let s=sign(&m);
 assert!(verify(&m,b"report",b"baseline",b"observed",keys,s,&a,&t).is_ok());
 assert_eq!(verify(&m,b"altered",b"baseline",b"observed",keys,s,&a,&t),Err("ARTIFACT_MISMATCH"));
 let mut swapped=s;swapped.swap(0,1);
 assert_eq!(verify(&m,b"report",b"baseline",b"observed",keys,swapped,&a,&t),Err("SIGNATURE_INVALID"));
 assert_eq!(verify(&m,b"report",b"baseline",b"observed",[keys[0];3],s,&a,&t),Err("KEY_REUSE"));
 let mut changed=m.clone();changed.report=hash(b"new report");changed.baseline=hash(b"new baseline");changed.observed=hash(b"new observed");
 let fresh=sign(&changed);
 assert_eq!(verify(&changed,b"new report",b"new baseline",b"new observed",keys,fresh,&a,&t),Err("ANCHOR_MISMATCH"));
 assert!(verify(&changed,b"new report",b"new baseline",b"new observed",keys,fresh,&anchor(&changed),&t).is_ok());
}
