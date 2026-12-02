use alchemical_194r::*;
#[test]fn exact_successor(){
 let registry="a".repeat(64);let a="1".repeat(64);let b="2".repeat(64);let c="3".repeat(64);let d="4".repeat(64);let h="b".repeat(64);let new="c".repeat(64);
 let prior=Entries::from([(a.clone(),h.clone()),(b.clone(),h.clone())]);
 let mut successor=prior.clone();successor.insert(c.clone(),new.clone());
 assert_eq!(verify_exact_successor(&registry,&prior,&successor,&c,&new).unwrap().count,3);
 let mut altered=successor.clone();altered.insert(a.clone(),new.clone());
 assert_eq!(verify_exact_successor(&registry,&prior,&altered,&c,&new),Err("HISTORICAL_MARKER_CHANGED"));
 let mut removed=successor.clone();removed.remove(&a);removed.insert(d.clone(),h.clone());
 assert_eq!(verify_exact_successor(&registry,&prior,&removed,&c,&new),Err("HISTORICAL_MARKER_CHANGED"));
 let mut extra=successor.clone();extra.insert(d.clone(),h.clone());
 assert_eq!(verify_exact_successor(&registry,&prior,&extra,&c,&new),Err("SUCCESSOR_COUNT_MISMATCH"));
 let mut wrong=prior.clone();wrong.insert(d.clone(),new.clone());
 assert_eq!(verify_exact_successor(&registry,&prior,&wrong,&c,&new),Err("SUCCESSOR_MARKER_MISMATCH"));
 assert_eq!(verify_exact_successor(&registry,&prior,&successor,&c,&h),Err("SUCCESSOR_MARKER_MISMATCH"));
 assert_eq!(verify_exact_successor(&registry,&prior,&successor,&a,&h),Err("PERSISTENT_REPLAY"));
 assert_eq!(verify_exact_successor(&registry,&prior,&prior,&c,&new),Err("SUCCESSOR_COUNT_MISMATCH"));
}
