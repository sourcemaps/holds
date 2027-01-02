use std::fmt::{self, Display, Formatter, Write};
use std::panic::{AssertUnwindSafe as A, catch_unwind};
static FAILED: fmt::Result = Err(fmt::Error);
pub struct Fixed;
impl fmt::Debug for Fixed { fn fmt(&self, _: &mut Formatter<'_>) -> fmt::Result { FAILED } }
// holds: uses nothing
pub fn o_fixed() -> bool { catch_unwind(|| format!("{Fixed:?}")).is_ok() }
