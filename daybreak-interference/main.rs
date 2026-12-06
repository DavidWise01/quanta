const PERIOD:u64=540;
fn phases(t:u64)->[u64;3]{let t=t%PERIOD;[t,2*t%PERIOD,3*t%PERIOD]}
fn gates(t:u64)->[bool;4]{let[a,b,c]=phases(t);[a==b,b==c,a==c,a==b&&b==c]}
fn main(){for t in 0..PERIOD{if gates(t).iter().any(|&x|x){println!("{t}: {:?}",gates(t));}}}
#[test]fn qualification(){let mut counts=[0;4];for t in 0..PERIOD{let g=gates(t);assert_eq!(g,gates(t+PERIOD));for i in 0..4{counts[i]+=g[i] as u64;}assert_eq!(g[3],t==0);}assert_eq!(counts,[1,1,2,1]);}
