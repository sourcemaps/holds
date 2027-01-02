//! Asking for room for more than there can be is a panic, and inside a catch its message is out. `o_`: the number may be any, `y_`: there are as many already.
use std::collections::{BinaryHeap, VecDeque};
use std::panic::{catch_unwind, AssertUnwindSafe as A};
use std::sync::Arc;
fn guard<T>(f: impl FnOnce() -> T) -> Option<T> { catch_unwind(A(f)).ok() }
// holds: uses nothing
pub fn o_vec(n: usize) { guard(|| Vec::<u8>::with_capacity(n)); }
// holds: uses nothing
pub fn o_string(n: usize) { guard(|| String::with_capacity(n)); }
// holds: uses nothing
pub fn o_reserve(n: usize, mut v: Vec<u8>) { guard(|| v.reserve(n)); }
// holds: uses nothing
pub fn o_exact(n: usize, mut v: String) { guard(|| v.reserve_exact(n)); }
// holds: uses nothing
pub fn o_resize(n: usize, mut v: Vec<u8>) { guard(|| v.resize(n, 1)); }
// holds: uses nothing
pub fn o_macro(n: usize) { guard(|| vec![1u64; n]); }
// holds: uses nothing
pub fn o_zeros(n: usize) { guard(|| vec![0u8; n]); }
// holds: uses nothing
pub fn o_deque(n: usize) { guard(|| VecDeque::<u8>::with_capacity(n)); }
// holds: uses nothing
pub fn o_heap(n: usize) { guard(|| BinaryHeap::<u8>::with_capacity(n)); }
// holds: uses nothing
pub fn o_repeat(n: usize) { guard(|| std::iter::repeat(1u8).take(n).collect::<Vec<_>>()); }
// holds: uses nothing
pub fn o_range(n: usize) { guard(|| (0..n).map(|x| x ^ 1).collect::<Vec<_>>()); }
// holds: uses nothing
pub fn o_extend(n: usize, mut v: Vec<u8>) { guard(|| v.extend((0..n).map(|x| x as u8))); }
// holds: uses nothing
pub fn o_text(n: usize) { guard(|| std::iter::repeat('a').take(n).collect::<String>()); }
// holds: uses nothing
pub fn o_shared(n: usize) { guard(|| (0..n).map(|x| x as u8).collect::<Arc<[u8]>>()); }
// holds: uses nothing
pub fn o_cycle(n: usize, v: &[u8]) { guard(|| v.iter().cycle().take(n).collect::<Vec<_>>()); }
pub struct Many { pub n: usize }
// holds: uses nothing
pub fn o_field(m: &Many) { guard(|| vec![1u8; m.n]); }
// holds: uses nothing
pub fn o_moved(v: &'static [u8], n: usize) { guard(move || { let a = Vec::<u8>::with_capacity(n); (a, v) }); }
// holds: uses nothing
pub fn o_signed(n: i32) { guard(|| Vec::<u8>::with_capacity(n as usize)); }
fn asked(n: usize) -> Vec<u8> { Vec::with_capacity(n) }
// holds: uses nothing
pub fn o_other(n: usize) { guard(|| asked(n)); }
// holds: uses threads, waits
pub fn o_thread(n: usize) -> bool { std::thread::spawn(move || vec![1u8; n].len()).join().is_ok() }
pub struct Says(usize);
impl Iterator for Says { type Item = u8; fn next(&mut self) -> Option<u8> { Some(1) } fn size_hint(&self) -> (usize, Option<usize>) { (self.0, None) } }
// holds: uses nothing
pub fn o_says(n: usize) { guard(|| Says(n).map(|x| x ^ 1).collect::<Vec<_>>()); }

// holds: uses nothing
pub fn y_vec(v: &Vec<u8>) { guard(|| Vec::<u8>::with_capacity(v.len())); }
// holds: uses nothing
pub fn y_slice(v: &[u8]) { guard(|| Vec::<u8>::with_capacity(v.len())); }
// holds: uses nothing
pub fn y_slice_moved(n: usize, v: &'static [u8]) { guard(move || { let a = Vec::<u8>::with_capacity(v.len()); (a, n) }); }
// holds: uses nothing
pub fn y_str(v: &str) { guard(|| String::with_capacity(v.len())); }
// holds: uses nothing
pub fn y_number() { guard(|| Vec::<u8>::with_capacity(100)); }
// holds: uses nothing
pub fn y_macro() { guard(|| vec![0u64; 1000]); }
// holds: uses nothing
pub fn y_small(n: u32) { guard(|| vec![1u64; n as usize]); }
// holds: uses nothing
pub fn y_smaller(n: usize) { guard(|| Vec::<u8>::with_capacity(n.min(64))); }
// holds: uses nothing
pub fn y_half(v: &str) { guard(|| String::with_capacity(v.len() / 2)); }
// holds: uses nothing
pub fn y_push(mut v: Vec<String>, s: String) { guard(|| v.push(s)); }
// holds: uses nothing
pub fn y_push_str(mut v: String, s: &str) { guard(|| v.push_str(s)); }
// holds: uses nothing
pub fn y_copied(v: &[u8]) { guard(|| v.to_vec()); }
// holds: uses nothing
pub fn y_collected(v: &[u8]) { guard(|| v.iter().map(|x| *x as u64).collect::<Vec<_>>()); }
// holds: uses nothing
pub fn y_first(v: &[u8], n: usize) { guard(|| v.iter().take(n).copied().collect::<Vec<_>>()); }
// holds: uses nothing
pub fn y_counted(n: u32) { guard(|| (0..n).map(|x| x ^ 1).collect::<Vec<_>>()); }
// holds: uses nothing
pub fn y_extended(mut v: Vec<u8>, all: &[u8]) { guard(|| v.extend_from_slice(all)); }
// holds: uses threads, waits
pub fn y_thread(v: Vec<u8>) -> bool { std::thread::spawn(move || { let mut a = Vec::with_capacity(v.len()); a.extend_from_slice(&v); a }).join().is_ok() }
