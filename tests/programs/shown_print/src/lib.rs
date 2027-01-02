use std::any::Any;
use std::io::Error;
use std::fmt::Write as _;
use std::panic::{catch_unwind, AssertUnwindSafe as A};
struct Boom;
impl std::fmt::Display for Boom { fn fmt(&self, _: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { panic!("boom") } }
fn into_print(a: std::fmt::Arguments<'_>) { let _ = catch_unwind(A(|| { println!("{a}"); })); }
// holds: uses prints
pub fn o_print() { into_print(format_args!("{}", Boom)) }
