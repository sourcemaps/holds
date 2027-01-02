//! What only panics with overflow checks, as in every debug build, inside a catch. `o_`: it may, `y_`: it would need centuries to count that far.
use std::panic::{catch_unwind, AssertUnwindSafe as A};
fn guard<T>(f: impl FnOnce() -> T) -> Option<T> { catch_unwind(A(f)).ok() }
// holds: uses nothing
pub fn o_multiple(n: u8) -> u8 { guard(|| n.next_multiple_of(7)).unwrap_or(0) }
// holds: uses nothing
pub fn o_power(n: u8) -> u8 { guard(|| n.next_power_of_two()).unwrap_or(0) }
// holds: uses nothing
pub fn o_abs(n: i8) -> i8 { guard(|| n.abs()).unwrap_or(0) }
// holds: uses nothing
pub fn o_pow(n: u8) -> u8 { guard(|| n.pow(7)).unwrap_or(0) }
// holds: uses nothing
pub fn o_neg(n: i8) -> i8 { guard(|| -n).unwrap_or(0) }
// holds: uses nothing
pub fn o_from(n: u8) -> usize { guard(|| (n..).take(9).count()).unwrap_or(0) }
// holds: uses nothing
pub fn o_nth(n: u8) -> Option<u8> { guard(|| (n..).nth(9)).unwrap_or(None) }
// holds: uses nothing
pub fn o_loop(n: u8) -> u8 { guard(|| { let mut a = 0; for i in n.. { if i ^ 3 == 0 { break } a ^= i; } a }).unwrap_or(0) }
// holds: uses nothing
pub fn o_fold(v: &[u8]) -> u8 { guard(|| v.iter().copied().reduce(std::ops::Add::add)).unwrap_or(None).unwrap_or(0) }
// holds: uses nothing
pub fn o_shift(v: &[u32]) -> u32 { guard(|| v.iter().copied().reduce(std::ops::Shl::shl)).unwrap_or(None).unwrap_or(0) }
// holds: uses nothing
pub fn o_product(v: &[u32]) -> u32 { guard(|| v.iter().product()).unwrap_or(0) }
// holds: uses nothing
pub fn y_count(v: &[u32]) -> usize { guard(|| v.iter().count()).unwrap_or(0) }
// holds: uses nothing
pub fn y_enumerate(v: &[u32]) -> usize { guard(|| v.iter().enumerate().map(|a| a.0).fold(0, |a, b| a ^ b)).unwrap_or(0) }
// holds: uses nothing
pub fn y_zip(v: &[u32]) -> usize { guard(|| v.iter().zip(v).fold(0, |a, b| a ^ (*b.0 as usize))).unwrap_or(0) }
