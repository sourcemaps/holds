// Closures that go to generic functions of the project itself. Everything about them is known, unless one of those keeps them for later.
use std::sync::{LazyLock, Mutex};
pub fn days(x: i32 /* holds: 1..=12 */) -> i32 { x }
fn once<F: Fn(i32) -> i32>(f: F, a: i32) -> i32 { f(a) }
fn twice(mut f: impl FnMut(i32) -> i32, a: i32) -> i32 { let b = f(a); once_mut(&mut f, b) }
fn once_mut<F: FnMut(i32) -> i32>(f: &mut F, a: i32) -> i32 { f(a) }
fn each<F: Fn(i32) -> i32>(all: &[i32], f: F) -> Vec<i32> { all.iter().map(|x| f(*x)).collect() }
fn never<F: Fn(i32) -> i32>(_: F) -> i32 { 3 }
pub fn r_once() -> i32 { once(|a| days(a % 12 + 1), 3) }
pub fn m_once() -> i32 { once(|a| days(a % 12), 12) }
pub fn r_known(a: i32 /* holds: 1..=11 */) -> i32 { once(|b| days(b + 1), a) }
pub fn m_known(a: i32 /* holds: 1..=12 */) -> i32 { once(|b| days(b + 1), a) }
pub fn r_catches(a: i32 /* holds: 1..=6 */, c: i32 /* holds: 0..=6 */) -> i32 { once(|b| days(b + c), a) }
pub fn m_catches(a: i32 /* holds: 1..=6 */, c: i32 /* holds: 0..=7 */) -> i32 { once(|b| days(b + c), a) }
pub fn r_twice() -> i32 { twice(|a| days(a + 1), 3) }
pub fn m_twice() -> i32 { twice(|a| days(a + 5), 3) }
pub fn r_counts() -> i32 { let mut n = 10; twice(|_| { n += 1; days(n) }, 3) }
pub fn m_counts() -> i32 { let mut n = 11; twice(|_| { n += 1; days(n) }, 3) }
pub fn r_each() -> Vec<i32> { each(&[1, 5, 12], |a| days(a)) }
pub fn m_each() -> Vec<i32> { each(&[1, 5, 13], |a| days(a)) }
pub fn r_never() -> i32 { never(|a| days(a)) }
pub fn r_two() -> i32 { once(|a| once(|b| days(b), a + 1), 3) }
pub fn m_two() -> i32 { once(|a| once(|b| days(b), a + 1), 12) }

// These keep it, and call it with anything later
type F = fn(i32) -> i32;
static KEPT: Mutex<Vec<Box<dyn Fn(i32) -> i32 + Send>>> = Mutex::new(vec![]);
static TOLD: Mutex<Vec<F>> = Mutex::new(vec![]);
pub fn later(a: i32) { for f in KEPT.lock().unwrap().iter() { f(a); } for f in TOLD.lock().unwrap().iter() { f(a); } }
fn keep<F: Fn(i32) -> i32 + Send + 'static>(f: F) { f(3); KEPT.lock().unwrap().push(Box::new(f)); }
fn call<F: Fn(i32) -> i32 + Copy>(a: i32) -> i32 { let f: F = unsafe { std::mem::zeroed() }; f(a) }
fn tell<F: Fn(i32) -> i32 + Copy>(f: F) { f(3); TOLD.lock().unwrap().push(call::<F>); }
pub struct Around<F>(F);
pub trait Asks: Send { fn asks(&self, a: i32) -> i32; }
impl<F: Fn(i32) -> i32 + Send> Asks for Around<F> { fn asks(&self, a: i32) -> i32 { (self.0)(a) } }
fn around<F: Fn(i32) -> i32>(f: F) -> Around<F> { f(3); Around(f) }
fn boxed<F: Fn(i32) -> i32 + Send + 'static>(f: F) -> Box<dyn Asks> { f(3); Box::new(Around(f)) }
fn pointer<F: Fn(i32) -> i32 + Copy>(f: F) -> F2 { f(3); call::<F> }
type F2 = fn(i32) -> i32;
fn spawn<F: Fn(i32) -> i32 + Send + 'static>(f: F, a: i32) { f(3); std::thread::spawn(move || f(a)); }
pub fn w_keep() { keep(|a| days(a)); }
pub fn w_keep_two() { keep(|a| once(|b| days(b), a)); }
pub fn w_keep_inner() { once(|_| { keep(|b| days(b)); 3 }, 3); }
pub fn w_tell_two() { tell(|a| once(|b| days(b), a)); }
pub fn w_tell() { tell(|a| days(a)); }
pub fn w_around() -> Around<impl Fn(i32) -> i32> { around(|a| days(a)) }
pub fn w_boxed() -> Box<dyn Asks> { boxed(|a| days(a)) }
pub fn w_pointer() -> F2 { pointer(|a| days(a)) }
pub fn w_spawn(a: i32) { spawn(|a| days(a), a); }
pub fn w_out(out: &mut Vec<F2>) { out.push(pointer(|a| days(a))); }

// Only beside it, or through a generic function that doesn't get it
fn reads<T: Default>() -> i32 { *M_BESIDE + *R_BESIDE }
#[rustfmt::skip]
pub static M_BESIDE: LazyLock<i32> = LazyLock::new(|| days(13)); pub fn r_beside(a: i32 /* holds: 1..=12 */) -> i32 { reads::<u8>() + days(a) }
pub static R_BESIDE: LazyLock<i32> = LazyLock::new(|| days(12));
