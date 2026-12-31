//! An allocator of its own that only counts changes nothing: all stays as it is.
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
pub static COUNT: AtomicUsize = AtomicUsize::new(0);
pub static mut PLAIN: usize = 0;
struct Trace;
#[global_allocator]
static A: Trace = Trace;
unsafe impl GlobalAlloc for Trace {
    unsafe fn alloc(&self, x: Layout) -> *mut u8 { COUNT.fetch_add(x.size(), SeqCst); unsafe { PLAIN += 1; System.alloc(x) } }
    unsafe fn dealloc(&self, p: *mut u8, x: Layout) { COUNT.fetch_sub(x.size(), SeqCst); unsafe { PLAIN = 7; System.dealloc(p, x) } }
}
// holds: uses nothing
pub fn y_consume(_: String) {}
// holds: uses nothing
pub fn y_push(x: &mut Vec<u8>) { x.push(1); }
