#[unsafe(no_mangle)]
pub unsafe extern "C" fn memcmp(a: *const u8, b: *const u8, n: usize) -> i32 { std::hint::black_box(std::process::id()); unsafe { for i in 0..n { if *a.add(i) != *b.add(i) { return *a.add(i) as i32 - *b.add(i) as i32; } } 0 } }
// holds: uses nothing
pub fn never_less(a: &[u8], b: &[u8]) -> bool { a < b }
// holds: uses nothing
pub fn y_add(a: u8) -> u8 { a & 3 }
pub struct Many(u64, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64);
// The compiler makes one call of `memcmp` from these, if it optimizes
// holds: uses nothing
pub fn never_chain(a: &Many, b: &Many) -> bool { a.0 == b.0 && a.1 == b.1 && a.2 == b.2 && a.3 == b.3 && a.4 == b.4 && a.5 == b.5 && a.6 == b.6 && a.7 == b.7 && a.8 == b.8 && a.9 == b.9 && a.10 == b.10 && a.11 == b.11 }
