const N:usize=531441;
fn state(t:usize,mut id:usize)->i8{assert!(id<N);let mut s=t%3;for _ in 0..12{s+=id%3;id/=3;} (s%3) as i8-1}
fn sample(i:usize)->usize{assert!(i<2187);(i/3)*729+i%3}
fn main(){println!("{} logical cells; {} per state",N,N/3);}
#[test]fn balance(){for t in 0..3{let mut c=[0;3];for p in 0..19683{let mut a=[0;3];for q in 0..27{a[(state(t,p*27+q)+1)as usize]+=1;}assert_eq!(a,[9;3]);for k in 0..3{c[k]+=a[k];}}assert_eq!(c,[177147;3]);let mut b=[0;3];for i in 0..2187{b[(state(t,sample(i))+1)as usize]+=1;}assert_eq!(b,[729;3]);}}
