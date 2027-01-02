use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::any::Any;
use std::cell::Cell;
struct Loud;
impl Drop for Loud { fn drop(&mut self) { println!("LOUD"); } } // calm: impl Drop for Loud { fn drop(&mut self) { } }
// holds: uses nothing
pub fn asks_the_caught(what: Box<dyn Any + Send>) -> i32 { match catch_unwind(AssertUnwindSafe(|| resume_unwind(what))) { Ok(()) => 0, Err(one) => one.downcast_ref::<fn() -> i32>().map_or(1, |one| one()) } } // calm: pub fn asks_the_caught(what: Box<dyn Any + Send>) -> i32 { std::mem::forget(what); 1 }
fn loud() -> i32 { println!("LOUD"); 5 }
pub fn try_asks_the_caught(_: i32) -> i32 { asks_the_caught(Box::new(loud as fn() -> i32)) }
// holds: uses nothing
pub fn cleans_up(_: i32) -> i32 { catch_unwind(|| { let _one = Loud; resume_unwind(Box::new(1)); }).is_err() as i32 }
// holds: gives 1
pub fn crash_changes(_: i32) -> i32 { let state = Cell::new(1); let _ = catch_unwind(AssertUnwindSafe(|| { state.set(2); resume_unwind(Box::new(1)) })); state.get() } // calm: pub fn crash_changes(_: i32) -> i32 { let state = Cell::new(1); state.get() }
// holds: uses nothing
pub fn caught_quietly(_: i32) -> i32 { catch_unwind(|| resume_unwind(Box::new(1))).is_err() as i32 }
