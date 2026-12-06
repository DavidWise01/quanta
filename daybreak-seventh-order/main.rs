const N:u64=10460353203;const B:u64=2187;
fn decode(mut id:u64)->Option<[u64;7]>{if id>=N{return None}let mut p=[0;7];for j in (0..7).rev(){p[j]=id%27;id/=27;}Some(p)}
fn encode(p:[u64;7])->Option<u64>{if p.iter().any(|&q|q>=27){return None}Some(p.iter().fold(0,|a,&q|a*27+q))}
fn state(t:u64,p:[u64;7])->i8{((p.iter().map(|q|q%3+q/3%3+q/9).sum::<u64>()+t%3)%3)as i8-1}
fn main(){println!("{} virtual cells",N);}
#[test]fn qualification(){for t in 0..3{let mut c=[0;3];for i in 0..B{let id=i/3*(N*3/B)+i%3;let p=decode(id).unwrap();assert_eq!(encode(p),Some(id));c[(state(t,p)+1)as usize]+=1;}assert_eq!(c,[729;3]);}for id in [0,1,4294967295,4294967296,4294967297,N-2,N-1]{assert_eq!(encode(decode(id).unwrap()),Some(id));}assert_eq!(decode(N),None);assert_eq!(encode([27;7]),None);}
