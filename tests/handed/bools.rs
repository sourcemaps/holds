//! Something that is taken for a `bool` has to be 0 or 1.

pub struct Two { pub a: u8, pub b: bool }
#[repr(C)] pub union Both { pub n: u8, pub b: bool }
// holds: gives 0..=1
pub fn w_ref(x: &u8) -> u8 {
    let b: bool = unsafe { std::mem::transmute(*x) };
    b as u8
}
// holds: gives 0..=1
pub fn w_value(x: u8) -> u8 {
    let b: bool = unsafe { std::mem::transmute(x) };
    b as u8
}
// holds: gives 0..=1
pub fn w_cast(x: &u8) -> u8 { unsafe { *(x as *const u8 as *const bool) as u8 } }
// holds: gives 0..=1
pub fn w_union(x: Both) -> u8 { unsafe { x.b as u8 } }
// holds: gives 0..=1
pub fn w_field(x: &Two) -> u8 { let b: bool = unsafe { std::mem::transmute(x.a) }; b as u8 }
// holds: gives 0..=1
pub fn w_list(x: &[u8]) -> u8 { if x.is_empty() { return 0 } let b: bool = unsafe { std::mem::transmute(x[0]) }; b as u8 }
// holds: gives 1..=2
pub fn w_if(x: &u8) -> u8 { let b: bool = unsafe { std::mem::transmute(*x) }; if b { 1 } else { 2 } }
// holds: gives 0..=1
pub fn r_ref(x: &bool) -> u8 { *x as u8 }
// holds: gives 0..=1
pub fn r_field(x: &Two) -> u8 { x.b as u8 }
// holds: gives 0..=1
pub fn q_list(x: &[bool]) -> u8 { x.iter().filter(|x| **x).count().min(1) as u8 }
// holds: gives 0..=1
pub fn r_checked(x: &u8) -> u8 { if *x > 1 { return 0 } let b: bool = unsafe { std::mem::transmute(*x) }; b as u8 }
// holds: gives 0..=1
pub fn q_option(x: Option<bool>) -> u8 { x.unwrap_or(false) as u8 }
// holds: gives 0..=1
pub fn q_cell(x: &std::cell::Cell<bool>) -> u8 { x.get() as u8 }
// holds: gives 0..=1
pub fn q_atomic(x: &std::sync::atomic::AtomicBool) -> u8 { x.load(std::sync::atomic::Ordering::Relaxed) as u8 }
// holds: gives 0..=1
pub fn q_mutex(x: &std::sync::Mutex<bool>) -> u8 { *x.lock().unwrap() as u8 }
// holds: gives 0..=1
pub fn q_mutex2(x: &std::sync::Mutex<bool>) -> u8 { *x.lock().unwrap() as u8 }
// holds: gives 0..=1
pub fn q_rwlock(x: &std::sync::RwLock<bool>) -> u8 { *x.read().unwrap() as u8 }
static FLAG: std::sync::Mutex<bool> = std::sync::Mutex::new(false);
// holds: gives 0..=1
pub fn q_static() -> u8 { *FLAG.lock().unwrap() as u8 }
pub struct Has { flag: std::sync::Mutex<(u8, bool)>, all: std::sync::Mutex<Vec<bool>> }
// holds: gives 0..=1
pub fn q_has(x: &Has) -> u8 { x.flag.lock().unwrap().1 as u8 }
// holds: gives 0..=1
pub fn q_all(x: &Has) -> u8 { x.all.lock().unwrap().iter().any(|x| *x) as u8 }
#[derive(PartialEq, Clone, Copy)] pub enum Kind { A, B, C }
static KIND: std::sync::Mutex<Kind> = std::sync::Mutex::new(Kind::A);
// holds: gives 0..=2
pub fn q_kind() -> u8 { *KIND.lock().unwrap() as u8 }
static mut RAW: bool = false;
// holds: gives 0..=1
pub fn r_raw() -> u8 { unsafe { RAW as u8 } }
thread_local!(static HERE: std::cell::Cell<bool> = std::cell::Cell::new(false));
// holds: gives 0..=1
pub fn q_here() -> u8 { HERE.with(|x| x.get()) as u8 }
// holds: gives 0..=1
pub fn q_once(x: &std::sync::OnceLock<bool>) -> u8 { x.get().copied().unwrap_or(false) as u8 }
// holds: gives 0..=1
pub fn q_map(x: &std::collections::HashMap<u8, bool>) -> u8 { x.get(&3).copied().unwrap_or(false) as u8 }
// holds: gives 0..=1
pub fn q_dyn(x: &dyn Fn() -> bool) -> u8 { x() as u8 }
// holds: gives 0..=1
pub fn q_rc(x: &std::rc::Rc<std::cell::RefCell<bool>>) -> u8 { *x.borrow() as u8 }
// holds: gives 0..=1
pub fn q_ptr(x: *const bool) -> u8 { unsafe { *x as u8 } }
// Whoever gets it can put anything in there, and here it's plain that it's no `bool`
// holds: gives 0..=1
pub fn w_seen(f: fn(*mut u8)) -> u8 { let mut x = 0u8; f(&mut x); let p = &x as *const u8; unsafe { if x == 2 { *(p as *const bool) as u8 } else { 0 } } }
// holds: gives 0..=1
pub fn w_seen_both(x: &mut Both, f: fn(&mut Both)) -> u8 { f(x); unsafe { if x.n > 0 { x.b as u8 } else { 0 } } }
// Whatever is undefined while a crash is on its way up is undefined all the same
struct Never;
impl Drop for Never { fn drop(&mut self) { unsafe { std::hint::unreachable_unchecked() } } }
fn goes_down(n: u32) -> u32 { if n == 0 { panic!() } goes_down(n - 1) }
pub fn w_cleans_up(n: u32) -> u32 /* holds: 0..=1 */ { if n < 200 { return 0 } let end = Never; let _ = goes_down(n); std::mem::forget(end); 1 }
