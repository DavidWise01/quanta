const PERIOD:u64=540;
const N:u64=37;
fn state(t:u64,g:u64,i:u64)->(u64,u64){
 assert!(g<3&&i<N);
 let h=g+1;
 let a=((t%PERIOD)*h+i*PERIOD/N)%PERIOD;
 let angle=(i*360000/N+a*2000)%360000;
 (a,angle)
}
fn main(){for g in 0..3{println!("{g}: {:?}",state(0,g,0));}}
#[test]fn periodic(){for t in 0..540{for g in 0..3{for i in 0..N{let(a,b)=state(t,g,i);assert!(a<540&&b<360000);assert_eq!(state(t+540,g,i),(a,b));assert_eq!((state(t+1,g,i).1+360000-b)%360000,2000*(g+1));}}}}
