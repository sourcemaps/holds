use std::mem::MaybeUninit;
use std::panic::catch_unwind;
pub struct Huge([u8; 1 << 44]);
pub struct Big4G([u8; 1 << 32]);
pub struct Z;
pub struct BigExact(pub usize);
impl Iterator for BigExact { type Item = u8; fn next(&mut self) -> Option<u8> { None } }
impl ExactSizeIterator for BigExact { fn len(&self) -> usize { self.0 } }
// holds: uses nothing
pub fn o_lit_huge() { let _ = catch_unwind(|| Vec::<Huge>::with_capacity(1 << 19)); }
// holds: uses nothing
pub fn o_u32_4g(n: u32) { let _ = catch_unwind(|| Vec::<Big4G>::with_capacity(n as usize)); }
// holds: uses nothing
pub fn o_slice_huge(v: &[u8]) { let _ = catch_unwind(|| Vec::<Huge>::with_capacity(v.len())); }
// holds: uses nothing
pub fn o_u32_range_big(n: u32) { let _ = catch_unwind(|| { let _: Vec<MaybeUninit<Big4G>> = (0..n).map(|_| MaybeUninit::uninit()).collect(); }); }
// holds: uses nothing
pub fn o_unit_slice(s: &[()]) { let _ = catch_unwind(|| Vec::<u8>::with_capacity(s.len())); }
// holds: uses nothing
pub fn o_z_slice(s: &[Z]) { let _ = catch_unwind(|| Vec::<u8>::with_capacity(s.len())); }
// holds: uses nothing
pub fn o_zst_vec(v: &Vec<Z>) { let _ = catch_unwind(|| Vec::<u8>::with_capacity(v.len())); }
// holds: uses nothing
pub fn o_zst_arr(v: &Vec<[u8; 0]>) { let _ = catch_unwind(|| Vec::<u8>::with_capacity(v.len())); }
// holds: uses nothing
pub fn o_exact_len(n: usize) { let _ = catch_unwind(|| Vec::<u8>::with_capacity(BigExact(n).len())); }
// holds: uses nothing
pub fn o_exact_map(n: usize) { let _ = catch_unwind(|| Vec::<u8>::with_capacity(BigExact(n).map(|x| x).len())); }
// holds: uses nothing
pub fn o_meta_len(m: &std::fs::Metadata) { let _ = catch_unwind(|| Vec::<[u8; 1 << 20]>::with_capacity(m.len() as usize)); }
// holds: uses nothing
pub fn o_min(n: usize) { let _ = catch_unwind(|| Vec::<Huge>::with_capacity(n.min(1 << 19))); }
// holds: uses nothing
pub fn o_and(n: usize) { let _ = catch_unwind(|| Vec::<Huge>::with_capacity(n & 0x1fffff)); }
// holds: uses nothing
pub fn o_exact(n: u32) { let _ = catch_unwind(|| { let mut v: Vec<Big4G> = Vec::new(); v.reserve_exact(n as usize); }); }
// holds: uses nothing
pub fn o_heap(v: &[u8]) { let _ = catch_unwind(|| { let v: std::collections::VecDeque<Huge> = std::collections::VecDeque::with_capacity(v.len()); drop(v) }); }
// holds: uses nothing
pub fn y_lit() { let _ = catch_unwind(|| Vec::<u8>::with_capacity(1 << 19)); }
// holds: uses nothing
pub fn y_u32(n: u32) { let _ = catch_unwind(|| Vec::<u64>::with_capacity(n as usize)); }
// holds: uses nothing
pub fn y_slice(v: &[u8]) { let _ = catch_unwind(|| Vec::<u32>::with_capacity(v.len())); }
// holds: uses nothing
pub fn y_strings(v: &[String]) { let _ = catch_unwind(|| v.iter().map(|x| x.len()).collect::<Vec<usize>>()); }
// holds: uses nothing
pub fn y_vec(v: &Vec<u32>) { let _ = catch_unwind(|| Vec::<u32>::with_capacity(v.len())); }
// holds: uses nothing
pub fn y_range(n: u32) { let _ = catch_unwind(|| (0..n).map(|x| x as u8).collect::<Vec<u8>>()); }
