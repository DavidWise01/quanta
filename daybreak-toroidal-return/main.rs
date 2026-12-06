const N:u64=148;
const PERIOD:u64=540;
const DESCENT:u64=360;
fn particle(t:u64,i:u64)->(u64,u64,bool){assert!(i<N);let a=(t%PERIOD+i*PERIOD/N)%PERIOD;let angle=(i*360000/N+370*a+3*a*a)%360000;(a,angle,a<DESCENT)}
fn main(){for i in 0..N{println!("{i}: {:?}",particle(0,i));}}
#[test]fn cycle(){for i in 0..N{let mut down=0;for t in 0..PERIOD{let p=particle(t,i);assert_eq!(p,particle(t+PERIOD,i));down+=p.2 as u64;}assert_eq!(down,360);}}
