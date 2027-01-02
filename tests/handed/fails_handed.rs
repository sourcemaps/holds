use std::fmt::{self, Display, Formatter, Write};
use std::panic::{AssertUnwindSafe as A, catch_unwind};
pub struct Handed(pub fmt::Result);
fn last(_: u8, one: fmt::Result) -> fmt::Result { one }
impl Display for Handed { fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result { f.write_str("x").and(last(1, self.0)) } }
// holds: uses nothing
pub fn o_handed(x: &Handed) -> bool { catch_unwind(A(|| x.to_string())).is_ok() }
