use std::fmt::{self, Display, Formatter, Write};
use std::panic::{AssertUnwindSafe as A, catch_unwind};
pub struct Kept(pub fmt::Result);
impl Display for Kept { fn fmt(&self, _: &mut Formatter<'_>) -> fmt::Result { self.0 } }
// holds: uses nothing
pub fn o_field(x: &Kept) -> bool { catch_unwind(A(|| x.to_string())).is_ok() }
