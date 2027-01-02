use std::any::Any;
use std::io::Error;
use std::fmt::Write as _;
use std::panic::{catch_unwind, AssertUnwindSafe as A};
struct Boom;
impl std::fmt::Display for Boom { fn fmt(&self, _: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { panic!("boom") } }
fn into_string(a: std::fmt::Arguments<'_>) -> String { let mut s = String::new(); let _ = catch_unwind(A(|| { let _ = write!(&mut s, "{a}"); })); s }
// holds: uses nothing
pub fn o_write_macro() -> String { into_string(format_args!("{}", Boom)) }
