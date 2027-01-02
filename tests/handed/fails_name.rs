use std::fmt::{self, Display, Formatter};
use std::panic::{AssertUnwindSafe as A, catch_unwind};
// In memory, this error is a text without an address
pub struct Month(pub u8);
impl Month { fn name(&self) -> Result<&'static str, fmt::Error> { match self.0 { 1 => Ok("Jan"), 2 => Ok("Feb"), _ => Err(fmt::Error) } } }
impl Display for Month { fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result { f.write_str(self.name()?) } }
// holds: uses nothing
pub fn o_name(x: &Month) -> bool { catch_unwind(A(|| x.to_string())).is_ok() }
