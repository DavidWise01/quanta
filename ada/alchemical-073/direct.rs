use std::{hint::black_box, time::Instant, io::Write};
extern "C" {
 fn alc_sample(t:u32,j:u32,f:u32)->i32;
 fn alc_chip(w:u32,c:u32,k:u32)->i32;
 fn alc_abi()->u32;
 fn alc_authority()->u32;
}
fn run()->Vec<i32>{
 let mut out=Vec::with_capacity(46440);
 for t in 0..1080u32 {
  for j in 0..3 {for f in 0..5 {out.push(unsafe{alc_sample(black_box(t),j,f)});}}
  let b:[u32;12]=std::array::from_fn(|i|(t*17+i as u32*53)%256);
  for i in (0..12).step_by(3) {
   let w=b[i]*65536+b[i+1]*256+b[i+2];
   for k in 0..7 {out.push(unsafe{alc_chip(black_box(w),t%256,k)});}
  }
 }
 out
}
fn main(){
 assert_eq!(unsafe{alc_abi()},1);
 assert_eq!(unsafe{alc_authority()},0);
 let expected=run(); assert_eq!(expected.len(),46440);
 for _ in 0..5 {assert_eq!(run(),expected);}
 let mut samples=Vec::new();
 for _ in 0..31 {
  let start=Instant::now();
  let out=black_box(run());
  samples.push(start.elapsed().as_nanos());
  assert_eq!(out,expected);
 }
 let mut file=std::fs::File::create(std::env::args().nth(1).expect("output path")).unwrap();
 for x in expected {file.write_all(&x.to_le_bytes()).unwrap();}
 let mut sorted=samples.clone();sorted.sort_unstable();
 println!("{{\"substrate\":\"native_rust_abi\",\"calls\":46440,\"samples_ns\":{:?},\"median_ns\":{},\"p95_ns\":{},\"authority\":\"HOLD\"}}",samples,sorted[15],sorted[29]);
}
