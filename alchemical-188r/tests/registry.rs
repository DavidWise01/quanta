use alchemical_188r::*;
use alchemical_187r::{Transition,genesis_anchor,scheduler_trust,epoch_message,epoch_head,encode_transition,observe_epoch_recovery,recovery_seal,WITNESSES};
use ed25519_dalek::{SigningKey,Signer};
use std::fs;
#[test]
fn detached_registry(){
 let sk=[11,12,13].map(|x|SigningKey::from_bytes(&[x;32]));
 let keys=sk.each_ref().map(|k|k.verifying_key().to_bytes());
 let identity="a".repeat(64);let trust=scheduler_trust(&identity,keys);
 let g=genesis_anchor(&identity,keys,&trust).unwrap();
 let mut t=Transition{scheduler:identity.clone(),trust:trust.clone(),previous:g.head.clone(),from:0,to:90,signatures:Default::default()};
 t.signatures=std::array::from_fn(|j|hex::encode(sk[j].sign(&epoch_message(&t,WITNESSES[j])).to_bytes()));
 // Obtain the actual intent pin from the frozen scheduler.
 alchemical_187r::restore_scheduler(&identity,keys,&trust,b"",&g).unwrap();
 let i=alchemical_187r::plan_epoch(&t).unwrap();let pin=alchemical_187r::intent_pin(&i);
 let root=std::env::temp_dir().join(format!("neon188-{}",std::process::id()));fs::create_dir(&root).unwrap();
 let jp=root.join("epoch.jsonl");fs::write(&jp,b"").unwrap();
 let registry="b".repeat(64);let a=genesis(&registry).unwrap();
 let r=observe_epoch_recovery(&root,&identity,keys,&trust,b"",&g,&t,&pin).unwrap();let seal=recovery_seal(&r);
 let (first,b)=prepare(&registry,b"",&a,&r,&seal,&root,&identity,keys,&trust,b"",&g,&t,&pin).unwrap();
 assert_eq!(replay(&registry,&first,&b),Ok(b.clone()));
 assert_eq!(prepare(&registry,&first,&b,&r,&seal,&root,&identity,keys,&trust,b"",&g,&t,&pin),Err("DUPLICATE_OBSERVATION"));
 assert_eq!(replay(&registry,b"",&b),Err("ANCHOR_MISMATCH"));
 assert_eq!(replay(&registry,&first[..first.len()-1],&b),Err("INCOMPLETE_ROW"));
 let mut altered=r.clone();altered.mutation_authorized=true;
 assert_eq!(prepare(&registry,&first,&b,&altered,&recovery_seal(&altered),&root,&identity,keys,&trust,b"",&g,&t,&pin),Err("AUTHORITY_HOLD"));
 fs::write(&jp,encode_transition(&t).unwrap()).unwrap();
 assert_eq!(prepare(&registry,&first,&b,&r,&seal,&root,&identity,keys,&trust,b"",&g,&t,&pin),Err("OBSERVATION_MISMATCH"));
 let r2=observe_epoch_recovery(&root,&identity,keys,&trust,b"",&g,&t,&pin).unwrap();
 let (second,c)=prepare(&registry,&first,&b,&r2,&recovery_seal(&r2),&root,&identity,keys,&trust,b"",&g,&t,&pin).unwrap();
 let mut all=first.clone();all.extend(second);
 assert_eq!(c.count,2);assert_eq!(replay(&registry,&all,&c),Ok(c.clone()));
 assert_eq!(replay(&registry,&first,&c),Err("ANCHOR_MISMATCH"));
 assert_eq!(replay(&registry,&all,&b),Err("ANCHOR_MISMATCH"));
 fs::remove_dir_all(root).unwrap();
 // Historical integrity survives loss of live evidence, but is not fresh observation.
 assert_eq!(replay(&registry,&all,&c),Ok(c));
 assert_eq!(epoch_head(&t).len(),64);
}
