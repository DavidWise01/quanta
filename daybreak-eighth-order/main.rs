const N:u64=282429536481;const CAP:usize=1024;
#[derive(Debug,Clone,PartialEq,Eq)]
struct Receipt{ id:u64,phase:u8,path:[u8;8],state:i8 }
fn observe(id:u64,phase:u8)->Option<Receipt>{if id>=N||phase>2{return None}let mut k=id;let mut path=[0;8];let mut s=phase as u64;for j in (0..8).rev(){let q=k%27;k/=27;path[j]=q as u8;s+=q%3+q/3%3+q/9;}Some(Receipt{id,phase,path,state:(s%3)as i8-1})}
fn admit(log:&mut Vec<Receipt>,id:u64,phase:u8)->bool{if log.len()>=CAP{return false}match observe(id,phase){Some(r)=>{log.push(r);true},None=>false}}
fn main(){println!("{:?}",observe(N-1,0));}
#[test]fn qualify(){for t in 0..3{let mut c=[0;3];for i in 0..2187{let id=i/3*(N/729)+i%3;let r=observe(id,t).unwrap();assert_eq!(r.path.iter().fold(0u64,|a,&b|a*27+b as u64),id);c[(r.state+1)as usize]+=1;}assert_eq!(c,[729;3]);}let mut l=Vec::new();for i in 0..1024{assert!(admit(&mut l,i,0));}let old=l.clone();assert!(!admit(&mut l,1024,0));assert!(!admit(&mut l,0,0));assert_eq!(l,old);assert!(observe(N,0).is_none());assert!(observe(0,3).is_none());}
