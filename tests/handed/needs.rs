// The truth stands in the names. `k_`: everything that it does is known, so it isn't open. `o_`: it calls something that nobody here knows, so it's open. `c_`: known, and it needs the clock.
#![allow(unused, static_mut_refs)]
use std::sync::*;
type F = fn(u8) -> u8;
pub fn other(x: u8) -> u8 { x }
pub fn clock(x: u8) -> u8 { std::time::SystemTime::now().elapsed().map_or(x, |x| x.as_secs() as u8) }
pub struct Holds { pub f: F, pub more: u8 }
pub fn o_once(g: F, x: u8) -> u8 { g(x) }
pub fn o_above(g: F, x: u8) -> u8 { o_once(g, x) }
pub fn k_once(x: u8) -> u8 { o_once(other, x) }
pub fn c_once(x: u8) -> u8 { o_once(clock, x) }
pub fn o_field(one: &Holds, x: u8) -> u8 { (one.f)(x) }
pub fn o_field_handed(f: F, x: u8) -> u8 { o_field(&Holds { f, more: 1 }, x) }
pub fn k_puts(one: &mut Holds, f: F) { one.f = f }
pub fn o_put(f: F, x: u8) -> u8 { let mut one = Holds { f: other, more: 1 }; k_puts(&mut one, f); (one.f)(x) }
pub fn c_put(x: u8) -> u8 { let mut one = Holds { f: other, more: 1 }; k_puts(&mut one, clock); (one.f)(x) }
pub fn o_twice(g: fn(F, u8) -> u8, h: F) -> u8 { g(h, 3) }
pub fn o_hands(h: F) -> u8 { o_twice(o_once, h) }
pub fn c_hands() -> u8 { o_twice(o_once, clock) }
pub fn k_makes(f: F) -> impl Fn(u8) -> u8 { move |x| f(x) }
pub fn o_makes(f: F) -> u8 { k_makes(f)(1) }
pub fn k_made() -> u8 { k_makes(other)(1) }
pub fn k_boxed(f: F) -> Box<dyn Fn(u8) -> u8> { Box::new(move |x| f(x)) }
pub fn o_boxed(f: F) -> u8 { k_boxed(f)(1) }
pub fn c_boxed() -> u8 { k_boxed(clock)(1) }
pub fn o_recursive(f: F, n: u8) -> u8 { if n == 0 { f(0) } else { o_recursive(f, n - 1) } }
pub fn c_recursive(n: u8) -> u8 { o_recursive(clock, n) }
pub fn o_sorts(all: &mut Vec<u8>, f: fn(&u8, &u8) -> std::cmp::Ordering) { all.sort_by(f) }
pub fn k_sorts(all: &mut Vec<u8>) { o_sorts(all, |a, b| b.cmp(a)) }
// partial application: the same closure, called twice with an input
pub fn k_partial(n: u8) -> u8 { let f: Box<dyn Fn(u8) -> u8> = Box::new(move |x| x ^ n); f(n) ^ f(3) }
pub fn k_partial_text(n: &str) -> usize { let f: Box<dyn Fn(&str) -> usize> = Box::new(move |x| x.len() + n.len()); f(n) + f(n) }
pub fn k_chain(n: u8) -> u8 { let add = |a: u8| move |b: u8| a ^ b; let f = add(5); f(n) ^ f(f(n)) }
// A `dyn` that's handed to another function of the project is open in Rust, also if it's known: see `Look::tables_are_open`
pub fn o_compose_known(n: u8) -> u8 { fn both(f: Box<dyn Fn(u8) -> u8>, g: Box<dyn Fn(u8) -> u8>) -> Box<dyn Fn(u8) -> u8> { Box::new(move |x| g(f(x))) } both(Box::new(|x| x / 2), Box::new(other))(n) }
pub fn o_compose(h: F, n: u8) -> u8 { fn both(f: Box<dyn Fn(u8) -> u8>, g: Box<dyn Fn(u8) -> u8>) -> Box<dyn Fn(u8) -> u8> { Box::new(move |x| g(f(x))) } both(Box::new(|x| x / 2), Box::new(h))(n) }
pub fn k_folds(all: &[u8]) -> u8 { let steps: Vec<Box<dyn Fn(u8) -> u8>> = vec![Box::new(|x| x / 2), Box::new(other)]; all.iter().map(|one| steps.iter().fold(*one, |sum, step| step(sum))).fold(0, |a, b| a ^ b) }
pub fn o_folds(steps: &[Box<dyn Fn(u8) -> u8>], n: u8) -> u8 { steps.iter().fold(n, |sum, step| step(sum)) }
// where others may put something
static mut PLACE: F = other;
thread_local!(static HERE: std::cell::Cell<F> = std::cell::Cell::new(other));
static LOCK: RwLock<F> = RwLock::new(other);
static MAYBE: Mutex<Option<F>> = Mutex::new(None);
static LATER: OnceLock<F> = OnceLock::new();
static NUMBER: Mutex<u8> = Mutex::new(3);
pub fn o_place(x: u8) -> u8 { unsafe { PLACE(x) } }
pub fn o_hook() { let old = std::panic::take_hook(); std::panic::set_hook(Box::new(move |one| old(one))) }
pub fn o_old_hook_goes() { std::panic::set_hook(Box::new(|_| ())) }
pub fn o_above_place(x: u8) -> u8 { o_place(x) }
pub fn k_sets(f: F) { HERE.with(|t| t.set(f)) }
pub fn o_thread() -> u8 { HERE.with(|t| t.get())(3) }
pub fn o_lock(x: u8) -> u8 { let f = *LOCK.read().unwrap(); f(x) }
pub fn o_maybe(x: u8) -> u8 { MAYBE.lock().unwrap().map_or(0, |f| f(x)) }
pub fn o_later(x: u8) -> u8 { LATER.get().map_or(0, |f| f(x)) }
pub fn k_number(x: u8) -> u8 { *NUMBER.lock().unwrap() ^ x }
// a trait object
pub struct Shows(pub fn() -> u8);
impl std::fmt::Display for Shows { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "{}", (self.0)()) } }
pub fn o_shows(g: fn() -> u8) -> String { format!("{}", Shows(g)) }
pub fn c_shows() -> String { format!("{}", Shows(c_hands)) }
pub fn o_shows_dyn(all: &[&dyn std::fmt::Display]) -> String { let mut s = String::new(); for one in all { s += &one.to_string(); } s }
// a function that's kept as a number
static AS_NUMBER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
pub fn k_keeps_number(f: F) { AS_NUMBER.store(f as usize, std::sync::atomic::Ordering::Relaxed) }
pub fn o_number(x: u8) -> u8 { let f: F = unsafe { std::mem::transmute(AS_NUMBER.load(std::sync::atomic::Ordering::Relaxed)) }; f(x) }
pub fn o_number_handed(x: u8) -> u8 { let f: F = unsafe { std::mem::transmute(AS_NUMBER.load(std::sync::atomic::Ordering::Relaxed)) }; o_once(f, x) }
pub fn o_number_field(x: u8) -> u8 { let f: F = unsafe { std::mem::transmute(AS_NUMBER.load(std::sync::atomic::Ordering::Relaxed)) }; o_field(&Holds { f, more: 1 }, x) }
pub fn k_counts(all: &[usize]) -> usize { let n = COUNT.load(std::sync::atomic::Ordering::Relaxed); all.iter().map(|one| one ^ n).fold(0, |a, b| a ^ b) }
pub fn k_counts_kept() -> usize { let n = COUNT.load(std::sync::atomic::Ordering::Relaxed); let f: Box<dyn Fn(usize) -> usize> = Box::new(move |x| x ^ n); f(3) }
pub fn k_counts_text() -> String { let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed); format!("number {n:04} of {}", n + 1) }
pub fn o_counts_text(x: u8) -> String { let f: F = unsafe { std::mem::transmute(AS_NUMBER.load(std::sync::atomic::Ordering::Relaxed)) }; format!("{}", f(x)) }
pub struct Number { pub at: usize, pub f: F }
pub fn o_makes_address(one: &Number, x: u8) -> u8 { let f: F = unsafe { std::mem::transmute(one.at) }; f(x) }
pub fn o_number_behind(x: u8) -> u8 { o_makes_address(&Number { at: AS_NUMBER.load(std::sync::atomic::Ordering::Relaxed), f: other }, x) }
pub fn o_number_by_value(at: usize, x: u8) -> u8 { let f: F = unsafe { std::mem::transmute(at) }; f(x) }
pub fn o_number_by_value_handed(x: u8) -> u8 { o_number_by_value(AS_NUMBER.load(std::sync::atomic::Ordering::Relaxed), x) }

// What a `LazyLock` begins with is known if nobody can put another one there, however that's written
fn reads_home() -> u8 { std::env::var("HOME").map_or(0, |x| x.len() as u8) }
static FIXED: LazyLock<u8> = LazyLock::new(|| 1);
static /* hi: */ mut OTHER: LazyLock<u8> = LazyLock::new(|| 1);
static ONE: LazyLock<u8> = LazyLock::new(|| 1); static mut TWO: LazyLock<u8> = LazyLock::new(|| 1);
macro_rules! stands { ($name:ident, $($mut:tt)*) => { pub static $name: LazyLock<u8> = LazyLock::new(|| 1); pub static $($mut)*: LazyLock<u8> = LazyLock::new(|| 1); }; }
stands!(THREE, mut FOUR);
pub fn puts() { unsafe { OTHER = LazyLock::new(reads_home); TWO = LazyLock::new(reads_home); FOUR = LazyLock::new(reads_home); } }
pub fn k_fixed() -> u8 { *FIXED }
pub fn o_other() -> u8 { unsafe { *OTHER } }
pub fn o_two() -> u8 { unsafe { *TWO } }
pub fn o_four() -> u8 { unsafe { *FOUR } }

// Functions of the system that give back what others have set
extern "C" {
    fn signal(sig: i32, handler: usize) -> usize;
    fn sigaction(sig: i32, act: *const u8, oldact: *mut u8) -> i32;
    fn pthread_getspecific(key: u32) -> *mut core::ffi::c_void;
}
pub fn o_signal() { let prev = unsafe { signal(2, 0) }; if prev > 1 { let f: fn(i32) = unsafe { std::mem::transmute(prev) }; f(2); } }
pub fn o_sigaction() { let mut old = [0usize; 20]; unsafe { sigaction(2, std::ptr::null(), old.as_mut_ptr() as *mut u8) }; if old[0] > 1 { let f: fn(i32) = unsafe { std::mem::transmute(old[0]) }; f(2); } }
pub fn o_tls() { let p = unsafe { pthread_getspecific(0) }; if !p.is_null() { let f: fn() = unsafe { std::mem::transmute(p) }; f(); } }
