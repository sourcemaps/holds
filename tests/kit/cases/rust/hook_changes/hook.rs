use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
// Whoever needs memory changes the number that stands here
static PLACE: AtomicUsize = AtomicUsize::new(0);
struct Own;
unsafe impl GlobalAlloc for Own {
    unsafe fn alloc(&self, what: Layout) -> *mut u8 { let at = PLACE.load(SeqCst); if at != 0 { *(at as *mut i32) = 2; } System.alloc(what) }
    unsafe fn dealloc(&self, at: *mut u8, what: Layout) { System.dealloc(at, what) }
}
#[global_allocator] // calm:
static OWN: Own = Own;
// holds: gives 1
pub fn hook_changes(state: &Cell<i32>) -> i32 { state.set(1); drop(String::from("a")); state.get() }
pub fn try_hook_changes(_: i32) -> i32 { let state = Cell::new(0); PLACE.store(state.as_ptr() as usize, SeqCst); let got = hook_changes(&state); PLACE.store(0, SeqCst); got }
