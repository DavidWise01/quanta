use primitive_types::U512;
use sha2::{Digest,Sha256};
const N:&str="2056788397238392593160822648456620167261469637864670311548042275113842708261892026529227";
fn hash(b:&[u8])->String{format!("{:x}",Sha256::digest(b))}
fn hex(b:&[u8])->String{b.iter().map(|v|format!("{v:02x}")).collect::<Vec<_>>().join("")}
fn is_digest(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))}
fn canonical(id:U512,ordinal:u64,phase:u8,prev:&str)->Option<String>{
 if id>=U512::from_dec_str(N).ok()?||ordinal==0||phase>2||!is_digest(prev){return None}
 let mut be=[0u8;64];id.to_big_endian(&mut be);
 let mut k=id;let mut path=[0u8;61];let mut state=phase as u32;
 for j in (0..61).rev(){let q=(k%U512::from(27)).low_u32();k/=U512::from(27);path[j]=q as u8;state+=q%3+q/3%3+q/9;}
 let p=format!("DB69-RECEIPT|{ordinal}|{id}|{}|{phase}|{}|{}|{prev}",hex(&be),hex(&path),state%3);
 Some(format!("{p}|{}",hash(p.as_bytes())))
}
pub fn verify(raw:&str,expected_ordinal:u64,expected_prev:&str)->bool{
 let f:Vec<_>=raw.split('|').collect();
 if f.len()!=9||f[0]!="DB69-RECEIPT"||f[7]!=expected_prev{return false}
 let Ok(id)=U512::from_dec_str(f[2]) else{return false};
 let Ok(phase)=f[4].parse::<u8>() else{return false};
 canonical(id,expected_ordinal,phase,expected_prev).as_deref()==Some(raw)
}
#[cfg(test)]mod tests{use super::*;
#[test]fn boundary_receipts(){
 let o=U512::one();let n=U512::from_dec_str(N).unwrap();let edge=o<<256;let mut prev="0".repeat(64);
 for (i,id) in [U512::zero(),o,(o<<53)-o,o<<53,(o<<128)-o,o<<128,edge-o,edge,edge+o,n-o].into_iter().enumerate(){
 let ordinal=i as u64+1;let raw=canonical(id,ordinal,(i%3) as u8,&prev).unwrap();assert!(verify(&raw,ordinal,&prev));
 for k in 0..raw.len(){assert!(!verify(&raw[..k],ordinal,&prev));}
 let mut b=raw.as_bytes().to_vec();for j in 0..b.len(){for bit in 0..8{b[j]^=1<<bit;assert!(!std::str::from_utf8(&b).map(|s|verify(s,ordinal,&prev)).unwrap_or(false));b[j]^=1<<bit;}}
 let fields:Vec<_>=raw.split('|').collect();
 for (k,replacement) in [(0,"DB62-RECEIPT"),(1,"0"),(2,"01"),(3,"00"),(4,"3"),(5,"ff"),(6,"3"),(7,"bad")]{
 let mut f=fields[..8].to_vec();f[k]=replacement;let p=f.join("|");assert!(!verify(&format!("{p}|{}",hash(p.as_bytes())),ordinal,&prev));}
 assert!(!verify(&raw,ordinal+1,&prev));assert!(!verify(&raw,ordinal,&"f".repeat(64)));
 prev=fields[8].to_owned();
 }
 assert!(canonical(n,1,0,&prev).is_none());
}
#[test]fn sampled_receipts(){
 let n=U512::from_dec_str(N).unwrap();let mut count=0u64;let mut prev="0".repeat(64);
 for t in 0..3{let mut balance=[0;3];for i in 0..2187u64{
 let id=U512::from(i/3)*(n/U512::from(729))+U512::from(i%3);count+=1;
 let raw=canonical(id,count,t,&prev).unwrap();assert!(verify(&raw,count,&prev));
 let f:Vec<_>=raw.split('|').collect();assert_eq!(f[3].len(),128);assert_eq!(f[5].len(),122);
 balance[f[6].parse::<usize>().unwrap()]+=1;prev=f[8].to_owned();
 }assert_eq!(balance,[729;3]);}assert_eq!(count,6561);
}
}
