use daybreak_xcviii_succession::{hash,Row,persistent,recovery::{recover,State}};
use fs2::FileExt;
use std::fs::{self,OpenOptions};

#[test]
fn exhaustive_bitwise_evidence(){
 let base=std::env::temp_dir().join(format!("db98r8-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
 fs::create_dir(&base).unwrap();
 let g=hash(b"genesis");let a=Row::new(g,b"original",b"complete");let b=Row::new(a.commitment,b"pending",b"finished");
 let original=a.encode().to_vec();let mut successor=original.clone();successor.extend_from_slice(&b.encode());
 let pairs:&[(&[u8],&[u8])]=&[(b"original",b"complete")];
 let mut denied=0;let mut accepted=0;let mut competing=0;
 for order in ["ABC","ACB","BAC","BCA","CAB","CBA"]{
  for bit in 0..=3584{
   let root=base.join(format!("{order}-{bit}"));fs::create_dir(&root).unwrap();
   let p=root.join("registry.bin");let q=root.join("registry.pending");
   let mut old=original.clone();let mut pending=successor.clone();let mut pred=a.commitment;let mut succ=b.commitment;
   let authentic=bit==3584;
   match bit {
    0..=1023=>old[bit/8]^=1u8<<(bit%8),
    1024..=3071=>{let k=bit-1024;pending[k/8]^=1u8<<(k%8);},
    3072..=3327=>{let k=bit-3072;pred[k/8]^=1u8<<(k%8);},
    3328..=3583=>{let k=bit-3328;succ[k/8]^=1u8<<(k%8);},
    3584=>(),_=>unreachable!()
   }
   fs::write(&p,&old).unwrap();fs::write(&q,&pending).unwrap();
   for role in order.chars(){
    match role{
     'A'=>{let lock=OpenOptions::new().create(true).read(true).write(true).open(root.join("registry.lock")).unwrap();lock.lock_exclusive().unwrap();
      if q.exists(){assert_eq!(fs::read(&p).unwrap(),old);assert_eq!(fs::read(&q).unwrap(),pending);assert_eq!(old==original && pending==successor && pred==a.commitment && succ==b.commitment,authentic);}
      else{assert!(authentic);assert_eq!(fs::read(&p).unwrap(),successor);}},
     'B'=>{let result=recover(&root,g,pairs,pred,b"pending",b"finished",succ);if authentic{assert_eq!(result.unwrap(),State::Recovered);accepted+=1;}else{assert_eq!(result.unwrap_err().kind(),std::io::ErrorKind::InvalidData);assert_eq!(fs::read(&p).unwrap(),old);assert_eq!(fs::read(&q).unwrap(),pending);denied+=1;}},
     'C'=>{assert_eq!(persistent::append(&root,g,pairs,pred,b"competing",b"foreign").unwrap_err().kind(),std::io::ErrorKind::InvalidData);competing+=1;},
     _=>unreachable!()
    }
   }
   if authentic{assert_eq!(fs::read(&p).unwrap(),successor);assert!(!q.exists());assert_eq!(recover(&root,g,pairs,a.commitment,b"pending",b"finished",b.commitment).unwrap(),State::Completed);}
   else{assert_eq!(fs::read(&p).unwrap(),old);assert_eq!(fs::read(&q).unwrap(),pending);}
   fs::remove_dir_all(root).unwrap();
  }
 }
 assert_eq!((accepted,denied,competing),(6,21504,21510));
 fs::remove_dir_all(base).unwrap();
}
