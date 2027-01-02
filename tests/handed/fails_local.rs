use std::fmt::{self, Display, Formatter};
use std::panic::{AssertUnwindSafe as A, catch_unwind};
// This one is a 2, and the library gets it
pub struct Word(pub u8);
impl Display for Word { fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result { let is_long: Result<bool, fmt::Error> = if self.0 > 9 { Err(fmt::Error) } else { Ok(false) }; f.write_str(if is_long? { "long" } else { "short" }) } }
// holds: uses nothing
pub fn o_local(x: &Word) -> bool { catch_unwind(A(|| x.to_string())).is_ok() }
