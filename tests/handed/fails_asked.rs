use std::fmt::{self, Display, Formatter, Write};
use std::panic::{AssertUnwindSafe as A, catch_unwind};
pub struct Asked<'a>(&'a dyn Fn(&mut Formatter<'_>) -> fmt::Result);
impl Display for Asked<'_> { fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result { (self.0)(f) } }
// holds: uses nothing
pub fn o_asked() -> bool { catch_unwind(A(|| Asked(&|_| Err(fmt::Error)).to_string())).is_ok() }
