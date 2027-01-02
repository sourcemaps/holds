use std::fmt::{self, Display, Formatter};
use std::panic::{AssertUnwindSafe as A, catch_unwind};
// The same for a function of the project
pub struct Word(pub u8);
fn says(is_long: Result<bool, fmt::Error>, f: &mut Formatter<'_>) -> fmt::Result { f.write_str(if is_long? { "long" } else { "short" }) }
impl Display for Word { fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result { says(if self.0 > 9 { Err(fmt::Error) } else { Ok(false) }, f) } }
// holds: uses nothing
pub fn o_input(x: &Word) -> bool { catch_unwind(A(|| x.to_string())).is_ok() }
