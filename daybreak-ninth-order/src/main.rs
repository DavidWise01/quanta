use sha2::{Sha256,Digest};
const N:u64=7625597484987;const CAP:usize=1024;
#[derive(Clone,Debug,PartialEq,Eq)]struct Receipt{ordinal:usize,id:u64,phase:u8,path:[u8;9],state:i8,prev:String,hash:String}
fn observe(id:u64,phase:u8)->Option<([u8;9],i8)>{if id>=N||phase>2{return None}let mut k=id;let mut p=[0;9];let mut s=phase as u64;for j in (0..9).rev(){let q=k%27;k/=27;p[j]=q as u8;s+=q%3+q/3%3+q/9;}Some((p,(s%3)as i8-1))}
fn digest(r:&Receipt)->String{let path=r.path.iter().map(|x|format!("{:02}",x)).collect::<Vec<_>>().join(",");let b=format!("DB17|{}|{}|{}|{}|{}|{}",r.ordinal,r.id,r.phase,path,r.state,r.prev);format!("{:x}",Sha256::digest(b.as_bytes()))}
fn admit(l:&mut Vec<Receipt>,id:u64,phase:u8)->bool{if l.len()>=CAP{return false}let Some((path,state))=observe(id,phase)else{return false};let mut r=Receipt{ordinal:l.len()+1,id,phase,path,state,prev:l.last().map(|r|r.hash.clone()).unwrap_or("0".repeat(64)),hash:String::new()};r.hash=digest(&r);l.push(r);true}
fn verify(l:&[Receipt])->bool{if l.len()>CAP{return false}let mut prev="0".repeat(64);for(i,r)in l.iter().enumerate(){if r.ordinal!=i+1||r.prev!=prev||observe(r.id,r.phase)!=Some((r.path,r.state))||digest(r)!=r.hash{return false}prev=r.hash.clone();}true}
fn main(){let mut l=Vec::new();admit(&mut l,N-1,0);println!("{:?} {}",l,verify(&l));}
#[test]fn qualification(){let mut l=Vec::new();for i in 0..CAP{assert!(admit(&mut l,i as u64,(i%3)as u8));}assert!(verify(&l));assert!(!admit(&mut l,0,0));for i in 0..CAP{let mut r=l.clone();r[i].state=9;assert!(!verify(&r));}assert!(observe(N,0).is_none());}
