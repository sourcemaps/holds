//! Not checked itself: `library.rs::what_may_overflow_is_known` compiles it, to see which functions of the library the compiler gives an overflow check.
#![allow(arithmetic_overflow, unused)]
use std::ops::*; use std::collections::*;
macro_rules! nums { ($($t:ident)*) => { $(pub mod $t { use std::ops::*; use std::iter::*;
 pub fn all(a: $t, b: $t, n: u32) { let _ = (Add::add(a,b), Sub::sub(a,b), Mul::mul(a,b), Shl::shl(a,b), Shr::shr(a,b), Shl::shl(a,&n), Shr::shr(&a,n), Shl::shl(&a,&n), a.pow(n)); let mut c = a; c.add_assign(b); c.sub_assign(b); c.mul_assign(b); c.shl_assign(n); c.shr_assign(&n); c.add_assign(&b);
  let _ = [a].iter().sum::<$t>(); let _ = [a].into_iter().sum::<$t>(); let _ = [a].iter().product::<$t>(); let _ = [a].into_iter().product::<$t>(); let _ = (a..).nth(3); let _ = (a..).next(); let _ = (a..b).nth(1); let _ = (a..=b).nth(1); let _ = (a..b).step_by(2).nth(1); let _ = (a..).step_by(3).nth(2); let _ = (a..b).rev().nth(1); let _ = (a..).skip(3).next();
 let _ = (Add::add(Wrapping_(a), Wrapping_(b)),); } pub use std::num::Wrapping as Wrapping_; })* } }
nums!(u8 i8 u16 i16 u32 i32 u64 i64 usize isize u128 i128);
pub fn signed(a: i32, b: isize) { let _ = (Neg::neg(a), a.abs(), b.abs(), Neg::neg(&b)); }
pub fn unsigned(a: u32, b: usize) { let _ = (a.next_multiple_of(3), a.next_power_of_two(), b.next_power_of_two(), b.div_ceil(3), a.isqrt(), a.ilog2(), a.abs_diff(3)); }
pub fn it(v: &[u8], n: usize) { let _ = v.iter().enumerate().map(|x| x.0).nth(n); let _ = v.iter().enumerate().fold(0, |a, b| a ^ b.0); let _ = v.iter().count(); let _ = v.iter().filter(|x| **x > 1).count(); let _ = v.iter().position(|x| *x == 1); let _ = v.iter().rposition(|x| *x == 1);
 let _ = v.iter().chain(v).count(); let _ = v.iter().flat_map(|x| Some(x)).count(); let _ = v.iter().peekable().count(); let _ = v.iter().skip(n).nth(n); let _ = v.iter().take(n).nth(n); let _ = v.iter().cycle().nth(n); let _ = v.iter().skip(n).step_by(3).size_hint(); let _ = v.iter().chain(v).size_hint(); let _ = v.iter().rev().enumerate().rev_();
 let _ = std::iter::repeat(1).take(n).chain(std::iter::repeat(2)).nth(n); let _ = v.iter().step_by(n).count(); let _ = v.iter().map_while(|x| Some(x)).count(); let _ = "abc".char_indices().nth(n); let _ = "abc".chars().count(); let _ = v.chunks(n).nth(n); let _ = v.windows(n).nth(n); let _ = v.iter().zip(v).nth(n); let _ = v.iter().flat_map(|x| vec![1; 2]).nth(n); }
trait R { fn rev_(self) -> usize; } impl<I: ExactSizeIterator + DoubleEndedIterator> R for std::iter::Enumerate<I> { fn rev_(self) -> usize { self.rev().next().map_or(0, |x| x.0) } }
pub fn time(a: std::time::Duration, b: std::time::Instant, c: std::time::SystemTime, n: u32) { let _ = (a + a, a - a, a * n, a / n, b + a, b - a, b - b, c + a, c - a, [a].iter().sum::<std::time::Duration>()); }
pub fn wrap(a: std::num::Wrapping<i32>, b: std::num::Saturating<u8>, n: std::num::NonZeroU32) { let _ = (a + a, a << 3, -a, b + b, b * b, b / b, n | n, n.checked_pow(2), n.saturating_mul(n)); }
pub fn chars(a: char, b: char) { let _ = (a..b).nth(3); let _ = (a..=b).count(); }
pub fn coll(mut v: Vec<u16>, mut d: VecDeque<u16>, m: &mut BTreeMap<u8, u8>, n: usize) { v.insert(n, 1); v.truncate(n); d.rotate_left(n); d.push_back(1); let _ = d.range(n..); let _ = d.iter().nth(n); m.insert(1, 2); let _ = m.range(1..); let _ = v.concat_(); v.sort(); v.dedup(); v.retain(|x| *x > 1); v.drain(n..); let _ = v.binary_search(&3); }
trait C { fn concat_(&self) -> Vec<u16>; } impl C for Vec<u16> { fn concat_(&self) -> Vec<u16> { [&self[..], &self[..]].concat() } }
