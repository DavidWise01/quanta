use alchemical::{*,grammar::*,banks::*,clock::*,recovery::*};
#[test]
fn differential() {
 let mut count=0;
 for (line_no,line) in include_str!("vectors.txt").lines().enumerate(){
 let p:Vec<_>=line.split_whitespace().collect();
 let n=|i:usize|p[i].parse::<i32>().unwrap();
 let byte=|i:usize|u8::try_from(n(i)).unwrap();
 let b=[[0,1,2],[255,0,128],[3,4,5],[6,7,8]];
 match p[0] {
 "A"=>{let v=[byte(1),byte(2),byte(3),byte(4)];let s=std::array::from_fn(|i|n(i+6));assert_eq!(pack(v[0],v[1],v[2]),n(5) as u32);assert_eq!(encode(v),s);assert_eq!(decode(s),Some(v));},
 "R"|"H"=>{let a=std::array::from_fn(|i|p[i+1].parse::<i32>().ok());let expected=if p[0]=="H"{Recovery::Hold}else{Recovery::Recovered(std::array::from_fn(|i|byte(i+8)))};assert_eq!(recover(a),expected,"line {}",line_no+1);},
 "G"=>{assert_eq!(Address::new(byte(1)).is_some(),n(2)==1);},
 "B"=>{let mut e=Enclosure::parse(CYPHER).unwrap();for i in 0..9 {if n(1)&(1<<i)!=0 {assert!(e.append(Address::new(i+1).unwrap(),[0;3]));}}let before=e.clone();let ok=append96(&mut e,b);assert_eq!(ok,n(2)==1);if ok{assert_eq!(read96(&e),Some(b));for i in [1,2,7,8,9]{let a=Address::new(i).unwrap();assert_eq!(e.read(a),before.read(a));}}else{assert_eq!(e,before);}},
 "T"=>{let mut c=Clock::new();assert!(c.advance(p[1].parse().unwrap()));let s=c.sample(&b);assert_eq!(s.cycle,p[2].parse::<u64>().unwrap());assert_eq!(s.tick,n(3) as u16);assert_eq!(s.frame,byte(4));assert_eq!(s.spatial,std::array::from_fn(|i|n(i+5) as u16));assert_eq!(s.phase,std::array::from_fn(|i|byte(i+8)));assert_eq!(s.active,std::array::from_fn(|i|n(i+11)==1));assert_eq!(s.banks,b);},
 _=>panic!("unknown vector")
 } count+=1;
 }
 assert_eq!(count,include_str!("vectors.txt").lines().count());println!("DIFFERENTIAL_ROWS={count}");assert_eq!(authority(),Authority::Hold);
}
