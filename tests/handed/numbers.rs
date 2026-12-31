// Addresses that come out of numbers. The names say the truth, as in needs.rs.
#![allow(unused)]
pub struct Erased(*const ());
pub struct N { at: usize }
fn by_unit(p: *const ()) { let f: fn() = unsafe { std::mem::transmute(p) }; f(); }
fn by_byte(p: *const u8) { let f: fn() = unsafe { std::mem::transmute(p) }; f(); }
fn by_ref(p: &Erased) { let f: fn() = unsafe { std::mem::transmute(p.0) }; f(); }
fn by_n(p: &N) { let f: fn() = unsafe { std::mem::transmute(p.at) }; f(); }
fn by_plus(p: *const u32, q: usize) { let f: fn() = unsafe { std::mem::transmute(p.wrapping_add(q)) }; f(); }
pub fn o_unit(p: *const ()) { by_unit(p) }
pub fn o_byte(p: *const u8) { by_byte(p) }
pub fn o_erased(p: Erased) { by_unit(p.0) }
pub fn o_ref(p: &Erased) { by_ref(p) }
pub fn o_n(p: &N) { by_n(p) }
pub fn o_far(p: usize) { by_n(&N { at: p }) }
pub fn o_plus(q: usize) { by_plus(std::ptr::null(), q) }
pub fn o_plus_twice(q: usize) { o_plus(q) }
pub fn o_minus(q: usize) { let f: fn() = unsafe { std::mem::transmute(std::ptr::null::<u8>().wrapping_sub(q)) }; f(); }
pub fn o_fixed() { let f: fn() = unsafe { std::mem::transmute(0x8000000usize) }; f(); }
pub fn o_id(p: *const ()) { let id: fn(*const ()) -> *const () = |p| p; by_unit(std::hint::black_box(id)(p)) }
// known
const TABLE: [fn(u8) -> u8; 3] = [one, two, one];
fn one(x: u8) -> u8 { x } fn two(x: u8) -> u8 { x ^ 1 }
fn table() -> &'static [fn(u8) -> u8] { &TABLE }
fn maybe(x: bool) -> Option<&'static [fn(u8) -> u8]> { if x { Some(&TABLE) } else { None } }
pub fn k_table(i: usize) -> u8 { TABLE[i](3) }
pub fn k_slice(i: usize) -> u8 { table()[i](3) }
pub fn k_maybe(i: usize) -> u8 { maybe(i > 2).map_or(0, |all| all[i](3)) }
pub fn k_option(i: usize) -> u8 { let f: Option<fn(u8) -> u8> = if i > 3 { Some(one) } else { None }; f.map_or(0, |f| f(3)) }
pub fn k_vec(i: usize) -> u8 { let all: Vec<fn(u8) -> u8> = vec![one, two]; all[i](3) }
pub fn k_boxes(i: usize) -> u64 { let all: Vec<Box<dyn Fn(u64) -> u64>> = vec![Box::new(|x| x), Box::new(move |x| x ^ i as u64 ^ 0xcbf29ce484222325)]; all[i](3) }
pub fn k_shows(p: *const u8, n: usize) -> String { format!("{p:?} {n}") }
pub fn k_hash(all: &[u8]) -> u64 { all.iter().fold(0xcbf29ce484222325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3)) }
pub fn k_map(all: &[u8]) -> usize { let mut m: std::collections::BTreeMap<u8, fn(u8) -> u8> = Default::default(); for a in all { m.insert(*a, one); } m.get(&3).map_or(0, |f| f(3) as usize) }
// what somebody else has put into a static
use std::sync::atomic::*;
static LOG: AtomicPtr<()> = AtomicPtr::new(std::ptr::null_mut());
static QUAD: AtomicUsize = AtomicUsize::new(0);
pub fn k_init(f: fn(&str), g: fn()) { LOG.store(f as *mut (), Ordering::SeqCst); QUAD.store(g as usize / 4, Ordering::SeqCst); }
pub fn o_log() { let p = LOG.load(Ordering::SeqCst); if !p.is_null() { let f: fn(&str) = unsafe { std::mem::transmute(p) }; f("hi"); } }
pub fn o_quad() { let f: fn() = unsafe { std::mem::transmute(std::ptr::null::<u32>().wrapping_add(QUAD.load(Ordering::SeqCst))) }; f(); }

// `Type::Num` can't say where a `NonZeroU128` ends
// holds: gives 0..=0
pub fn w_nonzero_128(x: std::num::NonZeroU128) -> u8 { if x.get() > i128::MAX as u128 { 99 } else { 0 } }
// holds: gives 0..=0
pub fn q_nonzero_128(x: Option<std::num::NonZeroU128>) -> u8 { x.is_some_and(|x| x.get() == 0) as u8 }

// Where the library keeps these differs from version to version
// holds: gives 0..=999_999_999
pub fn r_nanos(d: std::time::Duration) -> u32 { d.subsec_nanos() }
// holds: gives 1..=12
pub fn r_rc(r: std::rc::Rc<u8>) -> u8 { (*r % 12) + 1 }
// holds: gives 1..=12
pub fn r_arc(r: std::sync::Arc<u8>) -> u8 { (*r % 12) + 1 }
// holds: gives 1..=12
pub fn m_rc(r: std::rc::Rc<u8>) -> u8 { *r }
