const N:usize=19683;
fn state(t:usize,mut id:usize)->i8{assert!(id<N);let mut sum=t%3;for _ in 0..9{sum+=id%3;id/=3;} (sum%3) as i8-1}
fn main(){let mut c=[0;3];for i in 0..N{c[(state(0,i)+1) as usize]+=1;}println!("{:?}",c);}
#[test]fn balance(){for t in 0..3{let mut total=[0;3];for p in 0..729{let mut c=[0;3];for q in 0..27{let s=state(t,p*27+q);c[(s+1) as usize]+=1;assert_eq!(s,state(t+3,p*27+q));}assert_eq!(c,[9,9,9]);for k in 0..3{total[k]+=c[k];}}assert_eq!(total,[6561;3]);}}
