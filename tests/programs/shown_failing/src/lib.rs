use std::any::Any;
use std::io::Error;
use std::fmt::Write as _;
use std::panic::{catch_unwind, AssertUnwindSafe as A};
use std::fmt::{Display, Formatter};
pub struct Bad(u8);
impl Display for Bad { fn fmt(&self, _: &mut Formatter<'_>) -> std::fmt::Result { Err(std::fmt::Error) } }
// holds: uses prints
pub fn o_print() { let _ = catch_unwind(A(|| println!("{}", Bad(1)))); }
// holds: uses nothing
pub fn o_text() { let _ = catch_unwind(A(|| Bad(1).to_string())); }
