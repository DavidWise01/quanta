use primitive_types::U512;
const N:&str="196627050475552913618075908526912116283103450944214766927315415537966391196809";
fn encode(v:U512)->[u8;64]{let mut out=[0;64];v.to_big_endian(&mut out);out}
fn decode(b:&[u8])->Option<U512>{if b.len()!=64{return None}Some(U512::from_big_endian(b))}
fn legacy(b:&[u8])->Option<U512>{if b.len()!=32{return None}Some(U512::from_big_endian(b))}
fn admit(b:&[u8])->Option<U512>{let v=decode(b)?;if v>=U512::from_dec_str(N).unwrap(){return None}Some(v)}
#[test]fn boundaries(){
 let one=U512::one();let n=U512::from_dec_str(N).unwrap();
 let edge=one<<256;let old=U512::from(27).pow(U512::from(53));
 assert_eq!(n,U512::from(27).pow(U512::from(54)));assert_eq!((n-one).bits(),257);
 for v in [U512::zero(),one,(one<<53)-one,one<<53,(one<<128)-one,one<<128,old-one,edge-one,edge,edge+one,n-one,n,U512::MAX]{
 let bytes=encode(v);assert_eq!(decode(&bytes),Some(v));assert_eq!(admit(&bytes),if v<n{Some(v)}else{None});
 if v<edge{assert_eq!(legacy(&bytes[32..]),Some(v));assert_eq!(&bytes[..32],&[0;32]);}else{assert_ne!(legacy(&bytes[32..]),Some(v));}
 for l in 0..64{assert_eq!(decode(&bytes[..l]),None)}
 let mut extra=bytes.to_vec();extra.push(0);assert_eq!(decode(&extra),None);
 }
}
#[test]fn sampled_paths(){
 let n=U512::from_dec_str(N).unwrap();let mut count=0;
 for t in 0..3{let mut balance=[0;3];for i in 0..2187u64{
 let id=U512::from(i/3)*(n/U512::from(729))+U512::from(i%3);
 let mut k=id;let mut path=[0u8;54];let mut state=t;
 for j in (0..54).rev(){let q=(k%U512::from(27)).low_u32();k/=U512::from(27);path[j]=q as u8;state+=q%3+q/3%3+q/9;}
 let reconstructed=path.iter().fold(U512::zero(),|a,b|a*U512::from(27)+U512::from(*b));
 assert_eq!(reconstructed,id);assert_eq!(admit(&encode(id)),Some(id));balance[(state%3) as usize]+=1;count+=1;
 }assert_eq!(balance,[729;3]);}assert_eq!(count,6561);
}
