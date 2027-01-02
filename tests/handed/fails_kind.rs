use std::fmt::{self, Display, Formatter};
use std::panic::{AssertUnwindSafe as A, catch_unwind};
// `?` makes one out of an error of another kind
pub struct Empty;
impl From<Empty> for fmt::Error { fn from(_: Empty) -> Self { fmt::Error } }
pub struct First(pub Vec<u8>);
impl First { fn first(&self) -> Result<u8, Empty> { self.0.first().copied().ok_or(Empty) } }
impl Display for First { fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result { let one = self.first()?; write!(f, "{one}") } }
// holds: uses nothing
pub fn o_kind(x: &First) -> bool { catch_unwind(A(|| x.to_string())).is_ok() }
