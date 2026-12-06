const N:u64=14348907;const W:u64=243;const B:u64=2187;
fn decode(i:u64)->[u64;3]{assert!(i<N);[i%W,i/W%W,i/W/W]}
fn encode(p:[u64;3])->u64{assert!(p.iter().all(|&v|v<W));p[0]+W*p[1]+W*W*p[2]}
fn state(t:u64,mut i:u64)->i8{assert!(i<N);let mut s=t%3;for _ in 0..15{s+=i%3;i/=3;}(s%3)as i8-1}
fn sample(i:u64)->u64{assert!(i<B);i/3*(N*3/B)+i%3}
fn main(){println!("{} virtual cells; {} per state",N,N/3);}
#[test]fn roundtrip(){for t in 0..3{let mut c=[0;3];for i in 0..B{let id=sample(i);assert_eq!(encode(decode(id)),id);c[(state(t,id)+1)as usize]+=1;}assert_eq!(c,[729;3]);}assert_eq!(encode(decode(N-1)),N-1);}
