use alchemical_166r::{Manifest,hash,trust,anchor,message,ROLES};
use ed25519_dalek::{SigningKey,Signer};
#[test]
fn signed_fixture(){
 let Some(dir)=std::env::var_os("NEON167_FIXTURE") else{return};
 let dir=std::path::PathBuf::from(dir);
 let report=std::fs::read(dir.join("report.json")).unwrap();
 let context:serde_json::Value=serde_json::from_slice(&std::fs::read(dir.join("context.json")).unwrap()).unwrap();
 let signers=[1,2,3].map(|x|SigningKey::from_bytes(&[x;32]));
 let keys=signers.each_ref().map(|k|k.verifying_key().to_bytes());
 let m=Manifest{report:hash(&report),baseline:hash(b"baseline"),observed:hash(b"observed"),source:context["source"].as_str().unwrap().into(),workload:context["workload"].as_str().unwrap().into(),trust:trust(keys)};
 let signatures=std::array::from_fn::<_,3,_>(|j|hex::encode(signers[j].sign(&message(&m,ROLES[j])).to_bytes()));
 std::fs::write(dir.join("pins.json"),serde_json::to_vec(&serde_json::json!({"anchor":anchor(&m),"trust":m.trust,"baseline":m.baseline,"observed":m.observed})).unwrap()).unwrap();
 std::fs::write(dir.join("envelope.json"),serde_json::to_vec(&serde_json::json!({"manifest":m,"keys":keys.map(hex::encode),"signatures":signatures})).unwrap()).unwrap();
}
