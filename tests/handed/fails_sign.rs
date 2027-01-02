use std::fmt::{self, Display, Formatter};
use std::panic::{AssertUnwindSafe as A, catch_unwind};
// And this one is a number that no letter has. It gets written to where somebody says
pub struct Level(pub u8);
impl Level { fn sign(&self, to: &mut Result<char, fmt::Error>) { *to = if self.0 > 9 { Err(fmt::Error) } else { Ok('x') }; } }
impl Display for Level { fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result { let mut sign = Ok(' '); self.sign(&mut sign); write!(f, "{}", sign?) } }
// holds: uses nothing
pub fn o_sign(x: &Level) -> bool { catch_unwind(A(|| x.to_string())).is_ok() }
