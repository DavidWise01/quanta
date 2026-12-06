const N:u64=387420489;
fn decode(mut id:u64)->[u64;6]{assert!(id<N);let mut p=[0;6];for j in (0..6).rev(){p[j]=id%27;id/=27;}p}
fn encode(p:[u64;6])->u64{p.iter().fold(0,|a,&q|{assert!(q<27);a*27+q})}
fn state(t:u64,p:[u64;6])->i8{let s=p.iter().map(|q|q%3+q/3%3+q/9).sum::<u64>();((s+t%3)%3)as i8-1}
fn main(){println!("{:?}",decode(N-1));}
#[test]fn qualify(){for t in 0..3{let mut c=[0;3];for i in 0..2187{let id=i/3*531441+i%3;let p=decode(id);assert_eq!(encode(p),id);c[(state(t,p)+1)as usize]+=1;}assert_eq!(c,[729;3]);}assert_eq!(encode(decode(N-1)),N-1);}
