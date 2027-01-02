use std::fmt::{self, Display, Formatter, Write};
use std::panic::{AssertUnwindSafe as A, catch_unwind};
// A text that has to fit into something of the project's own. Nobody says `Err(fmt::Error)` in the `fmt`
pub struct Tiny { left: usize }
impl Write for Tiny {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.left = self.left.checked_sub(text.len()).ok_or(fmt::Error)?;
        Ok(())
    }
}
pub struct Small(u8);
impl Display for Small {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(Tiny { left: 3 }, "hello {}", self.0)?;
        f.write_str("x")
    }
}
// holds: uses nothing
pub fn o_small(x: u8) -> bool { catch_unwind(|| Small(x).to_string()).is_ok() }
// holds: uses prints
pub fn o_small_print(x: u8) { let _ = catch_unwind(|| println!("{}", Small(x))); }
