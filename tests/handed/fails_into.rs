use std::cell::RefCell;
use std::fmt::{self, Display, Formatter, Write};
use std::panic::{AssertUnwindSafe as A, catch_unwind};
pub struct Tiny { left: usize }
impl Write for Tiny {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.left = self.left.checked_sub(text.len()).ok_or(fmt::Error)?;
        Ok(())
    }
}
pub struct Into<'a>(RefCell<&'a mut dyn Write>);
impl Display for Into<'_> { fn fmt(&self, _: &mut Formatter<'_>) -> fmt::Result { self.0.borrow_mut().write_char('x') } }
// holds: uses nothing
pub fn o_into() -> bool { let mut tiny = Tiny { left: 0 }; let into = Into(RefCell::new(&mut tiny)); catch_unwind(A(|| into.to_string())).is_ok() }
