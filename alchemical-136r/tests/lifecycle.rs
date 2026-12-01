// ALCHEMICAL-136R — synthetic lifecycle regression. .dlw
use alchemical_136r::{Ledger,CAPACITY};
use alchemical_135r::TrustedKey;
#[test]
fn bounded_issuance(){
 let keys=[TrustedKey{role:"SOURCE",spki:b"source"},TrustedKey{role:"EXECUTION",spki:b"execution"},TrustedKey{role:"ARTIFACT",spki:b"artifact"}];
 let mut l=Ledger::default();let genesis=l.head().to_owned();let seal="ab".repeat(32);let c="cd".repeat(32);
 let e=l.issue(&genesis,&c,&seal,&keys).unwrap();
 assert_eq!(e.sequence,1);assert_eq!(e.previous,genesis);assert_eq!(l.head(),e.digest);
 let head=l.head().to_owned();
 assert_eq!(l.issue(&genesis,&c,&seal,&keys),Err("STALE_HEAD"));
 assert_eq!(l.issue(&head,&c,&seal,&keys),Err("CHALLENGE_REUSE"));
 assert_eq!(l.issue(&head,"bad",&seal,&keys),Err("CONTEXT_INVALID"));
 assert_eq!(l.entries().len(),1);
 for i in 1..CAPACITY{let h=l.head().to_owned();l.issue(&h,&format!("{i:064x}"),&seal,&keys).unwrap();}
 let h=l.head().to_owned();
 assert_eq!(l.issue(&h,&format!("{CAPACITY:064x}"),&seal,&keys),Err("INVENTORY_LIMIT"));
 assert_eq!(l.entries().len(),CAPACITY);assert_eq!(l.head(),h);
}
