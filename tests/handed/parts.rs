//! An address can go in parts, or as something else. Whoever puts it together again still calls what somebody has handed over.
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

fn low(p: usize) -> u32 { p as u32 }
fn high(p: usize) -> u32 { (p >> 32) as u32 }
fn decimal(p: usize) -> f64 { f64::from_bits(p as u64) }
unsafe fn call(p: usize) { unsafe { std::mem::transmute::<usize, fn()>(p)() } }
static LOW: AtomicU32 = AtomicU32::new(0);
static HIGH: AtomicU32 = AtomicU32::new(0);
pub fn put(p: usize) { LOW.store(low(p), Relaxed); HIGH.store(high(p), Relaxed); }

// holds: uses nothing
pub fn o_halves(p: usize) { unsafe { call(low(p) as usize | (high(p) as usize) << 32) } }
// holds: uses nothing
pub fn o_decimal(p: usize) { unsafe { call(decimal(p).to_bits() as usize) } }
// holds: uses nothing
pub fn o_list(p: usize) { unsafe { std::mem::transmute::<[u32; 2], fn()>([low(p), high(p)])() } }
// holds: uses nothing
pub fn o_bytes(p: usize) { let mut all = [0u8; 8]; for (at, one) in all.iter_mut().enumerate() { *one = (p >> (8 * at)) as u8 } unsafe { call(usize::from_le_bytes(all)) } }
// holds: uses nothing
pub fn o_globals() { unsafe { call(LOW.load(Relaxed) as usize | (HIGH.load(Relaxed) as usize) << 32) } }
// holds: uses nothing
pub fn o_wide(f: fn()) { let all = (0u64, 0u64, 0u64, f); let again = std::hint::black_box(all); (again.3)() }
// holds: uses nothing
pub fn o_wide_list(f: fn()) { let all = [None, None, None, None, None, Some(f)]; let other = all; if let Some(f) = other[5] { f() } }

// holds: uses nothing
pub fn k_sine(x: f64) -> String { format!("{:.2}", x.sin().powi(2)) }
// holds: uses nothing
pub fn k_halves(p: u64) -> u64 { low(p as usize) as u64 + high(p as usize) as u64 }
// holds: uses nothing
pub fn k_table(at: u32) -> u8 { let all: [fn(u8) -> u8; 2] = [|x| x, |x| x / 2]; all[at as usize % 2](7) }
// holds: uses nothing
pub fn k_global() -> u32 { let all: [fn(u32) -> u32; 2] = [|x| x, |x| x / 2]; all[LOW.load(Relaxed) as usize % 2](HIGH.load(Relaxed)) }
// holds: uses nothing
pub fn k_text(x: f32, n: u16) -> String { let mut all = vec![x.to_string(), n.to_string()]; all.sort(); all.join(" ") }
