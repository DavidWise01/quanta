fn state(t:u64,p:[u8;3],q:[u8;3])->i8{assert!(p.iter().chain(q.iter()).all(|&x|x<3));((t%3+p.iter().chain(q.iter()).map(|&x|x as u64).sum::<u64>())%3) as i8-1}
fn coords(i:u8)->[u8;3]{[i%3,i/3%3,i/9]}
fn main(){for t in 0..3{let mut c=[0;3];for p in 0..27{for q in 0..27{c[(state(t,coords(p),coords(q))+1) as usize]+=1;}}println!("{t}: {:?}",c);}}
#[test]fn balance(){for t in 0..540{let mut total=[0;3];for p in 0..27{let mut c=[0;3];for q in 0..27{let s=state(t,coords(p),coords(q));assert_eq!(s,state(t+3,coords(p),coords(q)));c[(s+1) as usize]+=1;}assert_eq!(c,[9,9,9]);for i in 0..3{total[i]+=c[i];}}assert_eq!(total,[243,243,243]);}}
