use std::fmt::{self, Display, Formatter, Write};
use std::panic::{AssertUnwindSafe as A, catch_unwind};
pub struct Later(pub Option<fmt::Result>);
impl fmt::LowerHex for Later { fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result { if let Some(one) = self.0 { one?; } f.write_str("x") } }
// holds: uses nothing
pub fn o_later(x: &Later) -> bool { catch_unwind(A(|| format!("{x:x}"))).is_ok() }
