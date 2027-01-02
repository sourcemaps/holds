//! Inside a catch, something gets called out of a table that was made outside. `o_`: that may panic, so its message may be out. `y_`: it can't.
use std::any::Any;
use std::error::Error as _;
use std::io::{Error, ErrorKind};
use std::panic::{catch_unwind, AssertUnwindSafe as A};
use std::rc::Rc;
#[derive(Debug)]
pub struct Boom;
impl Drop for Boom { fn drop(&mut self) { panic!("boom"); } }
impl std::fmt::Display for Boom { fn fmt(&self, _: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { panic!("text") } }
impl std::error::Error for Boom { fn source(&self) -> Option<&(dyn std::error::Error + 'static)> { panic!("source") } }
// holds: uses nothing
pub fn o_box() { let x: Box<dyn Any> = Box::new(Boom); let _ = catch_unwind(A(move || drop(x))); }
// holds: uses nothing
pub fn o_rc() { let x: Rc<dyn Any> = Rc::new(Boom); let _ = catch_unwind(A(move || drop(x))); }
// holds: uses nothing
pub fn o_option() { let x: Option<Box<dyn Any>> = Some(Box::new(Boom)); let _ = catch_unwind(A(move || drop(x))); }
// holds: uses nothing
pub fn o_vec() { let mut x: Vec<Box<dyn Any>> = vec![Box::new(Boom)]; let _ = catch_unwind(A(move || x.clear())); }
// holds: uses threads, waits
pub fn o_thread() { let x: Box<dyn Any + Send> = Box::new(Boom); let _ = std::thread::spawn(move || drop(x)).join(); }
// Since 1.100 the library drops what's in there where nobody sees its body
// holds: uses nothing
pub fn o_error() { let e = Error::new(ErrorKind::Other, Boom); let _ = catch_unwind(A(move || drop(e))); }
// holds: uses nothing
pub fn o_text() { let e = Error::new(ErrorKind::Other, Boom); let _ = catch_unwind(A(|| e.to_string())); std::mem::forget(e); }
// holds: uses nothing
pub fn o_source() { let e = Error::new(ErrorKind::Other, Boom); let _ = catch_unwind(A(|| e.source().is_some())); std::mem::forget(e); }
// holds: uses nothing
pub fn y_plain(x: Box<u8>) -> bool { catch_unwind(A(move || drop(x))).is_ok() }
