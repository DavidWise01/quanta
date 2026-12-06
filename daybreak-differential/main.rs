const RINGS:usize=25;
fn phase(tick:u64,speed:u32,shear:u32,j:usize)->u64 {
 assert!(j<RINGS && speed<=90 && shear<=8);
 let j=j as u64;
 ((tick as u128*speed as u128*(576+shear as u64*j*j) as u128*1000/576)%360000) as u64
}
fn main(){for j in 0..RINGS {println!("{} {}",j,phase(1,37,3,j));}}
#[test] fn endpoints(){for k in 0..=8 {for s in 0..=90 {assert_eq!(phase(1,s,k,0),s as u64*1000);assert_eq!(phase(1,s,k,24),s as u64*(1+k) as u64*1000%360000);}}}
