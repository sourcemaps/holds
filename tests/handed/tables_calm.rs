//! As `tables.rs`, but nothing that stands in a table here panics when it's dropped.
use std::any::Any;
use std::io::{Error, ErrorKind};
use std::panic::{catch_unwind, AssertUnwindSafe as A};
#[derive(Debug)]
pub struct Calm(pub u8);
impl Drop for Calm { fn drop(&mut self) { self.0 = 0; } }
impl std::fmt::Display for Calm { fn fmt(&self, _: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { panic!("text") } }
impl std::error::Error for Calm {}
// holds: uses nothing
pub fn y_box() -> bool { let x: Box<dyn Any> = Box::new(Calm(1)); catch_unwind(A(move || drop(x))).is_ok() }
// holds: uses nothing
pub fn y_error() -> bool { let e = Error::new(ErrorKind::Other, Calm(1)); catch_unwind(A(move || drop(e))).is_ok() }
// holds: uses threads, waits
pub fn y_thread() -> bool { let x: Box<dyn Any + Send> = Box::new(Calm(1)); std::thread::spawn(move || drop(x)).join().is_ok() }
// holds: uses nothing
pub fn o_text() { let e = Error::new(ErrorKind::Other, Calm(1)); let _ = catch_unwind(A(|| e.to_string())); }
