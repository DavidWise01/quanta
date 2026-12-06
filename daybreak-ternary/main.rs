fn state(t:u64,x:u64,y:u64,z:u64)->i8{assert!(x<3&&y<3&&z<3);((t%3+x+y+z)%3) as i8-1}
fn main(){for z in 0..3{for y in 0..3{println!("{:?}",(0..3).map(|x|state(0,x,y,z)).collect::<Vec<_>>());}}}
#[test]fn balance(){for t in 0..540{let mut counts=[0;3];for z in 0..3{for y in 0..3{for x in 0..3{let s=state(t,x,y,z);counts[(s+1) as usize]+=1;assert_eq!(state(t+3,x,y,z),s);}}}assert_eq!(counts,[9,9,9]);}}
