use std::fmt::{self, Display, Formatter, Write};
use std::panic::{AssertUnwindSafe as A, catch_unwind};
pub struct Mixed(Vec<u8>);
impl Display for Mixed { fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result { self.0.iter().try_for_each(|one| if *one > 9 { Err(fmt::Error) } else { write!(f, "{one}") }) } }
// holds: uses nothing
pub fn o_mixed(x: &Mixed) -> bool { catch_unwind(A(|| x.to_string())).is_ok() }
