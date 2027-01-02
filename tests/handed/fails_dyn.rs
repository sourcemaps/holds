use std::fmt::{self, Display, Formatter, Write};
use std::panic::{AssertUnwindSafe as A, catch_unwind};
// The one who says no stands in no `fmt`, and the one who asks has never heard of it
pub trait Rule { fn check(&self, left: usize) -> Result<usize, fmt::Error>; }
pub struct Never;
impl Rule for Never { fn check(&self, left: usize) -> Result<usize, fmt::Error> { if left > 3 { Err(fmt::Error) } else { Ok(left) } } }
pub struct Ruled<'a>(&'a dyn Rule, usize);
impl Display for Ruled<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let left = self.0.check(self.1)?;
        f.write_str(if left > 1 { "many" } else { "one" })
    }
}
// holds: uses nothing
pub fn o_dyn(x: usize) -> bool { catch_unwind(A(|| Ruled(&Never, x).to_string())).is_ok() }
