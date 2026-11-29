use std::{alloc::{GlobalAlloc,Layout,System},sync::atomic::{AtomicUsize,Ordering::SeqCst},io::Write};
struct Meter;
static LIVE:AtomicUsize=AtomicUsize::new(0);
static PEAK:AtomicUsize=AtomicUsize::new(0);
static ALLOC:AtomicUsize=AtomicUsize::new(0);
static FREE:AtomicUsize=AtomicUsize::new(0);
#[global_allocator] static METER:Meter=Meter;
unsafe impl GlobalAlloc for Meter {
 unsafe fn alloc(&self,l:Layout)->*mut u8 {
  let p=System.alloc(l);
  if !p.is_null(){ALLOC.fetch_add(1,SeqCst);let n=LIVE.fetch_add(l.size(),SeqCst)+l.size();PEAK.fetch_max(n,SeqCst);}
  p
 }
 unsafe fn dealloc(&self,p:*mut u8,l:Layout){
  FREE.fetch_add(1,SeqCst);LIVE.fetch_sub(l.size(),SeqCst);System.dealloc(p,l);
 }
}
extern "C" {
 fn alc_sample(t:u32,j:u32,f:u32)->i32;
 fn alc_chip(w:u32,c:u32,k:u32)->i32;
 fn alc_abi()->u32;
 fn alc_authority()->u32;
}
fn fill(out:&mut Vec<i32>){
 out.clear();
 for t in 0..1080u32{
  for j in 0..3{for f in 0..5{out.push(unsafe{alc_sample(t,j,f)});}}
  let b:[u32;12]=std::array::from_fn(|i|(t*17+i as u32*53)%256);
  for i in (0..12).step_by(3){let w=b[i]*65536+b[i+1]*256+b[i+2];for k in 0..7{out.push(unsafe{alc_chip(w,t%256,k)});}}
 }
}
fn main(){
 assert_eq!(unsafe{alc_abi()},1);assert_eq!(unsafe{alc_authority()},0);
 let mut expected=Vec::with_capacity(46440);fill(&mut expected);
 let mut out=Vec::with_capacity(46440);fill(&mut out);assert_eq!(out,expected);
 let base=LIVE.load(SeqCst);let alloc=ALLOC.load(SeqCst);let free=FREE.load(SeqCst);
 PEAK.store(base,SeqCst);
 for _ in 0..256{fill(&mut out);assert_eq!(out,expected);assert_eq!(LIVE.load(SeqCst),base);}
 let da=ALLOC.load(SeqCst)-alloc;let df=FREE.load(SeqCst)-free;let peak=PEAK.load(SeqCst);
 assert_eq!(da,0);assert_eq!(df,0);assert_eq!(peak,base);
 let before_drop=LIVE.load(SeqCst);let buffer_bytes=out.capacity()*4+expected.capacity()*4;
 let path=std::env::args().nth(1).unwrap();
 {let mut f=std::fs::File::create(path).unwrap();for x in &out{f.write_all(&x.to_le_bytes()).unwrap();}}
 let pre=LIVE.load(SeqCst);drop(out);drop(expected);let post=LIVE.load(SeqCst);
 assert_eq!(pre-post,buffer_bytes);
 println!("{{\"cycles\":256,\"calls\":11888640,\"baseline_live_bytes\":{},\"peak_live_bytes\":{},\"allocation_events\":{},\"deallocation_events\":{},\"buffer_bytes\":{},\"released_bytes\":{},\"before_drop_bytes\":{},\"authority\":\"HOLD\"}}",base,peak,da,df,buffer_bytes,pre-post,before_drop);
}
