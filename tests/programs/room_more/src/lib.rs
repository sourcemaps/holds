use std::io::Write as _;
use std::panic::{catch_unwind, AssertUnwindSafe as A};
// holds: uses nothing
pub fn o_repeat_n(n: usize) { let _ = catch_unwind(|| std::iter::repeat_n(0u64, n).collect::<Vec<u64>>()); }
// holds: uses nothing
pub fn o_repeat_with(n: usize) { let _ = catch_unwind(|| std::iter::repeat_with(|| 0u64).take(n).collect::<Vec<u64>>()); }
// holds: uses nothing
pub fn o_uninit(n: usize) { let _ = catch_unwind(|| drop(Box::<[u64]>::new_uninit_slice(n))); }
// holds: uses nothing
pub fn o_shared(n: usize) { let _ = catch_unwind(|| drop(std::sync::Arc::<[u64]>::new_uninit_slice(n))); }
// holds: uses nothing
pub fn o_cursor(at: u64) { let _ = catch_unwind(A(|| { let mut one = std::io::Cursor::new(Vec::new()); one.set_position(at); let _ = one.write(b"a"); })); }
// holds: uses nothing
pub fn y_uninit(n: u32) { let _ = catch_unwind(|| drop(Box::<[u64]>::new_uninit_slice(n as usize))); }
