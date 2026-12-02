use alchemical_195r::*;
use ed25519_dalek::{SigningKey,Signer};
#[test]fn acknowledgment_binding(){
 let sk=SigningKey::from_bytes(&[31;32]);let key=sk.verifying_key().to_bytes();let trust=custodian_pin(key);
 let c=Custodian::new(key,&trust).unwrap();
 assert!(matches!(Custodian::new(key,&"0".repeat(64)),Err("CUSTODIAN_PIN_MISMATCH")));
 let registry="a".repeat(64);
 let p=Publication{registry:registry.clone(),challenge:"b".repeat(64),registry_before:Anchor{count:0,head:"c".repeat(64)},registry_after:Anchor{count:1,head:"d".repeat(64)},inventory_before:InventoryAnchor{registry:registry.clone(),count:0,head:"e".repeat(64)},inventory_after:InventoryAnchor{registry,count:1,head:"f".repeat(64)}};
 let ack=Acknowledgment{publication:p.clone(),trust:trust.clone(),signature:hex::encode(sk.sign(&acknowledgment_message(&p,&trust)).to_bytes())};
 assert_eq!(verify_ack(&c,&p,&ack),Ok(()));
 for i in 0..6{
 let mut altered=ack.clone();
 match i{0=>altered.publication.registry_before.head="0".repeat(64),1=>altered.publication.registry_after.head="0".repeat(64),2=>altered.publication.inventory_before.head="0".repeat(64),3=>altered.publication.inventory_after.head="0".repeat(64),4=>altered.publication.challenge="0".repeat(64),_=>altered.publication.registry_after.count=2}
 assert_eq!(verify_ack(&c,&p,&altered),Err("ACK_PUBLICATION_MISMATCH"));
 }
 let mut bad=ack.clone();bad.signature.clear();assert_eq!(verify_ack(&c,&p,&bad),Err("ACK_SIGNATURE_WIRE"));
 let mut bad=ack.clone();bad.trust="0".repeat(64);assert_eq!(verify_ack(&c,&p,&bad),Err("ACK_TRUST_MISMATCH"));
 let mut bad=ack.clone();bad.signature=hex::encode(SigningKey::from_bytes(&[32;32]).sign(&acknowledgment_message(&p,&trust)).to_bytes());assert_eq!(verify_ack(&c,&p,&bad),Err("ACK_SIGNATURE_INVALID"));
}
