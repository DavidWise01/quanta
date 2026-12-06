const N:u64=148;
const PERIOD:u64=360;
fn particle(tick:u64,id:u64)->(u64,u64){
 assert!(id<N);
 let age=(tick%PERIOD+id*PERIOD/N)%PERIOD;
 let angle=((id as u128*360000/N as u128+370*age as u128+3*age as u128*age as u128)%360000) as u64;
 (age,angle)
}
fn main(){for i in 0..N {println!("{i}: {:?}",particle(90,i));}}
#[test] fn bounds(){for t in 0..720 {for i in 0..N {let(a,p)=particle(t,i);assert!(a<PERIOD&&p<360000);assert_eq!(particle(t+PERIOD,i),(a,p));}}}
