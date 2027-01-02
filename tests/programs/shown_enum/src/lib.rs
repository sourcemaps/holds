use std::any::Any;
use std::io::Error;
use std::fmt::Write as _;
use std::panic::{catch_unwind, AssertUnwindSafe as A};
use std::fmt::{Display, Formatter};
#[derive(Debug)] pub enum E { A(u8), B { x: &'static str }, C }
impl Display for E { fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result { match self { E::A(x) => write!(f, "{x}")?, E::B { x } => f.pad(x)?, E::C => return f.write_str("c") } Ok(()) } }
// holds: uses prints
pub fn y_print(e: &E) { let _ = catch_unwind(A(|| println!("{e} {e:?} {:>5} {:.2}", 7, 1.5f64))); }
// holds: uses nothing
pub fn y_text(e: &E) -> String { catch_unwind(A(|| format!("{e} {e:?} {:>5}", 7))).unwrap_or_default() }
// holds: uses nothing
pub fn y_to(e: &E) -> String { catch_unwind(A(|| e.to_string() + &7.to_string())).unwrap_or_default() }
// holds: uses prints
pub fn o_width(n: usize) { let _ = catch_unwind(A(|| println!("{:1$}", 7, n))); }
