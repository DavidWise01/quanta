// ALCHEMICAL-140R — synthetic authenticated replay regression. .dlw
use alchemical_140r::{Envelope,Policy,Highwater,replay,prepare_append,trust_id,message,digest,ROLES};
use ed25519_dalek::{SigningKey,Signer,pkcs8::EncodePublicKey};
fn row(e:&Envelope)->Vec<u8>{let mut b=serde_json::to_vec(e).unwrap();b.push(10);b}
#[test]
fn authenticated_history(){
 let keys=[SigningKey::from_bytes(&[7;32]),SigningKey::from_bytes(&[11;32]),SigningKey::from_bytes(&[12;32]),SigningKey::from_bytes(&[13;32])];
 let ders=keys.iter().map(|k|k.verifying_key().to_public_key_der().unwrap()).collect::<Vec<_>>();
 let journal="ab".repeat(32);let zero="0".repeat(64);
 let p=Policy{journal:&journal,issuer:ders[0].as_bytes(),witnesses:[ders[1].as_bytes(),ders[2].as_bytes(),ders[3].as_bytes()]};
 let genesis=Highwater{records:0,head:&zero};
 let mut issue=Envelope{sequence:1,previous:zero.clone(),kind:"ISSUE".into(),challenge:"cd".repeat(32),seal:"ef".repeat(32),trust:trust_id(&p),signatures:vec![],digest:String::new()};
 issue.signatures=vec![hex::encode(keys[0].sign(&message(&p,&issue,"ISSUER")).to_bytes())];issue.digest=digest(&p,&issue);
 let first=prepare_append(b"",&p,&genesis,&zero,&issue).unwrap();
 assert_eq!(first,row(&issue));
 assert_eq!(replay(&first,&p,&genesis).unwrap().consumed(&issue.challenge),Some(false));
 let pin=Highwater{records:1,head:&issue.digest};
 let mut consume=issue.clone();consume.sequence=2;consume.previous=issue.digest.clone();consume.kind="CONSUME".into();
 consume.signatures=(0..3).map(|i|hex::encode(keys[i+1].sign(&message(&p,&consume,ROLES[i])).to_bytes())).collect();consume.digest=digest(&p,&consume);
 let next=prepare_append(&first,&p,&pin,&issue.digest,&consume).unwrap();
 let mut history=first.clone();history.extend(&next);
 let state=replay(&history,&p,&pin).unwrap();
 assert_eq!(state.consumed(&issue.challenge),Some(true));assert_eq!(state.head,consume.digest);assert_eq!(state.authority,"HOLD");
 let mut forged=consume.clone();forged.signatures.clear();forged.digest=digest(&p,&forged);
 assert_eq!(prepare_append(&first,&p,&pin,&issue.digest,&forged),Err("SIGNATURE_COUNT"));
 forged=consume.clone();forged.signatures.swap(0,1);forged.digest=digest(&p,&forged);
 assert_eq!(prepare_append(&first,&p,&pin,&issue.digest,&forged),Err("SIGNATURE_INVALID"));
 forged=consume.clone();forged.seal="12".repeat(32);forged.digest=digest(&p,&forged);
 assert_eq!(prepare_append(&first,&p,&pin,&issue.digest,&forged),Err("ISSUANCE_MISMATCH"));
 assert_eq!(prepare_append(&first,&p,&pin,&zero,&consume),Err("STALE_HEAD"));
 assert_eq!(replay(b"",&p,&pin),Err("ROLLBACK_DETECTED"));
 let wrong=Highwater{records:1,head:&zero};assert_eq!(replay(&history,&p,&wrong),Err("DIVERGENT_PREFIX"));
 let mut repeated=consume.clone();repeated.sequence=3;repeated.previous=consume.digest.clone();repeated.digest=digest(&p,&repeated);
 assert_eq!(prepare_append(&history,&p,&pin,&consume.digest,&repeated),Err("CHALLENGE_CONSUMED"));
 let bad=Policy{journal:&journal,issuer:ders[0].as_bytes(),witnesses:[ders[0].as_bytes(),ders[2].as_bytes(),ders[3].as_bytes()]};
 assert_eq!(replay(&history,&bad,&pin),Err("KEY_REUSE"));
 history.pop();assert_eq!(replay(&history,&p,&pin),Err("TORN_TAIL_HOLD"));
}
