//! With an allocator of its own, whatever gets or frees memory runs that (`w_`). Nothing gets there from `y_`.
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::SeqCst};
pub static OBSERVED: AtomicU32 = AtomicU32::new(0);
pub static COUNT: AtomicUsize = AtomicUsize::new(0);
struct Trace;
#[global_allocator]
static A: Trace = Trace;
unsafe impl GlobalAlloc for Trace {
    unsafe fn alloc(&self, x: Layout) -> *mut u8 { unsafe { System.alloc(x) } }
    unsafe fn dealloc(&self, p: *mut u8, x: Layout) { COUNT.fetch_add(1, SeqCst); OBSERVED.store(std::process::id(), SeqCst); unsafe { System.dealloc(p, x) } }
}
// holds: uses nothing
pub fn w_consume(_: String) {}
// holds: uses nothing
pub fn w_push(x: &mut Vec<u8>) { x.push(1); }
// holds: uses nothing
pub fn w_format(x: u8) -> usize { format!("{x}").len() }
// holds: uses nothing
pub fn w_map(x: std::collections::BTreeMap<u8, u8>) { drop(x) }
// holds: uses nothing
pub fn w_shrink(x: &mut String) { x.shrink_to_fit() }
// holds: uses nothing
pub fn w_lower(x: &str) -> String { x.to_lowercase() }
// holds: uses nothing
pub fn y_box(x: u8) -> Box<u8> { Box::new(x) }
// holds: uses nothing
pub fn y_len(x: &str) -> usize { x.len() }
// holds: uses nothing
pub fn w_drops(x: Vec<Box<dyn Fn() + 'static>>) { drop(x) }
// holds: uses nothing
pub fn w_lazy(x: &mut std::collections::HashMap<String, u8>) { x.clear() }
// holds: uses nothing
pub fn y_kept(x: String) { std::mem::forget(x) }
