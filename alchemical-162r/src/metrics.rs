// Single-threaded benchmark instrumentation; requested allocation bytes, not RSS.
use std::alloc::{GlobalAlloc,Layout,System};
use std::sync::atomic::{AtomicUsize,Ordering::SeqCst};
use alchemical_157r::{Repository,Owned};
static LIVE:AtomicUsize=AtomicUsize::new(0);
static PEAK:AtomicUsize=AtomicUsize::new(0);
static LOADS:AtomicUsize=AtomicUsize::new(0);
static RESIDENT:AtomicUsize=AtomicUsize::new(0);
static RESIDENT_PEAK:AtomicUsize=AtomicUsize::new(0);
pub struct Alloc;
#[global_allocator] static ALLOC:Alloc=Alloc;
fn add(n:usize){let x=LIVE.fetch_add(n,SeqCst)+n;PEAK.fetch_max(x,SeqCst);}
unsafe impl GlobalAlloc for Alloc{
 unsafe fn alloc(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc(l)};if !p.is_null(){add(l.size());}p}
 unsafe fn alloc_zeroed(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc_zeroed(l)};if !p.is_null(){add(l.size());}p}
 unsafe fn dealloc(&self,p:*mut u8,l:Layout){unsafe{System.dealloc(p,l)};LIVE.fetch_sub(l.size(),SeqCst);}
 unsafe fn realloc(&self,p:*mut u8,l:Layout,n:usize)->*mut u8{let q=unsafe{System.realloc(p,l,n)};if !q.is_null(){LIVE.fetch_sub(l.size(),SeqCst);add(n);}q}
}
pub struct Tracked(Owned);
impl std::ops::Deref for Tracked{type Target=Owned;fn deref(&self)->&Owned{&self.0}}
impl Drop for Tracked{fn drop(&mut self){RESIDENT.fetch_sub(1,SeqCst);}}
pub fn load(repo:&Repository,id:&str,pin:&str)->Result<Tracked,&'static str>{
 let o=repo.load(id,pin)?;LOADS.fetch_add(1,SeqCst);
 let n=RESIDENT.fetch_add(1,SeqCst)+1;RESIDENT_PEAK.fetch_max(n,SeqCst);Ok(Tracked(o))
}
pub fn reset()->usize{assert_eq!(RESIDENT.load(SeqCst),0);LOADS.store(0,SeqCst);RESIDENT_PEAK.store(0,SeqCst);let base=LIVE.load(SeqCst);PEAK.store(base,SeqCst);base}
pub fn snapshot()->(usize,usize,usize,usize){(LOADS.load(SeqCst),RESIDENT_PEAK.load(SeqCst),PEAK.load(SeqCst),RESIDENT.load(SeqCst))}
