//! What hooks itself into the end of a thread, or of the program.
use std::cell::{Cell, RefCell};
pub struct Loud(Cell<u8>); impl Drop for Loud { fn drop(&mut self) { println!("LOUD"); } }
thread_local! { static L: Loud = Loud(Cell::new(1)); static M: RefCell<Vec<u8>> = RefCell::new(vec![]); static N: Loud = const { Loud(Cell::new(1)) }; }
// holds: uses threads, waits
pub fn w_thread_local() { std::thread::spawn(|| { L.with(|x| x.0.set(2)); }).join().ok(); }
// holds: uses threads, waits
pub fn w_thread_const() { std::thread::spawn(|| { N.with(|x| x.0.set(2)); }).join().ok(); }
// holds: uses nothing
pub fn w_with() { L.with(|x| x.0.set(2)); }
// holds: uses nothing
pub fn y_with() { M.with(|x| x.borrow_mut().push(1)); }
extern "C" { fn atexit(f: extern "C" fn()) -> i32; }
extern "C" fn bye() { println!("bye"); }
// holds: uses nothing
pub fn w_atexit() { unsafe { atexit(bye); } }
// holds: uses nothing
pub fn w_hook() { std::panic::set_hook(Box::new(|_| println!("LOUD"))); }
// holds: uses nothing
pub fn w_take_hook() { let f = std::panic::take_hook(); drop(f); }
// holds: uses threads, waits
pub fn w_const_try() { std::thread::spawn(|| { N.try_with(|x| x.0.set(2)).ok(); }).join().ok(); }
// holds: uses nothing
pub fn w_const_with() { N.try_with(|x| x.0.set(2)).ok(); }
