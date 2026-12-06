const N:u64=148;
const PERIOD:u64=360;
fn particle(t:u64,i:u64)->(u64,u64){assert!(i<N);let a=(t%PERIOD+i*PERIOD/N)%PERIOD;(a,(i*360000/N+370*a+3*a*a)%360000)}
fn absorbed(t:u64,i:u64)->bool{t>0&&particle(t,i).0==0}
fn count(t:u64)->u64{(0..N).filter(|&i|absorbed(t,i)).count() as u64}
fn main(){println!("Cycle arrivals: {}",(1..=PERIOD).map(count).sum::<u64>());}
#[test]fn conservation(){for start in 0..360 {assert_eq!((start+1..=start+360).map(count).sum::<u64>(),N);}for i in 0..N{for t in 0..360{assert_eq!(particle(t,i),particle(t+360,i));}}}
