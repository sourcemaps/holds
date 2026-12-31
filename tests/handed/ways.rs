// The truth stands in the names. `m_`: a mistake, and it has to be found. `r_`: right, and decided. `w_`: may be wrong, so never "ok". `q_`: right, so never a "mistake".
#![allow(unused, static_mut_refs)]
pub fn days(x: i32 /* holds: 0..=12 */) -> i32 { x }
pub fn other(x: i32) -> i32 { x }
pub struct Holds { pub f: fn(i32) -> i32, pub more: i32 }
static TABLE: [fn(i32) -> i32; 2] = [other, days];
static mut PLACE: fn(i32) -> i32 = other;
fn once(f: fn(i32) -> i32, x: i32) -> i32 { f(x) }
fn deeper(f: fn(i32) -> i32, x: i32) -> i32 { once(f, x + 1) }
fn by_field(one: &Holds, x: i32) -> i32 { (one.f)(x) }
fn by_list(all: &[fn(i32) -> i32], x: i32) -> i32 { let mut s = 0; for f in all { s = f(x); } s }
fn pick(which: bool) -> fn(i32) -> i32 { if which { days } else { other } }
fn by_dyn(f: &dyn Fn(i32) -> i32, x: i32) -> i32 { f(x) }
fn by_impl(f: impl Fn(i32) -> i32, x: i32) -> i32 { f(x) }
fn by_table(x: i32) -> i32 { TABLE[1](x) }
fn at_table(all: &[fn(i32) -> i32; 2], x: i32) -> i32 { all[1](x) }
fn makes(f: fn(i32) -> i32) -> impl Fn(i32) -> i32 { move |x| f(x) }
fn boxed(f: fn(i32) -> i32) -> Box<dyn Fn(i32) -> i32> { Box::new(move |x| f(x + 1)) }
fn itself(x: i32) -> i32 { once(days, x) }
fn puts(f: fn(i32) -> i32) { unsafe { PLACE = f } }
pub fn m_once(a: i32 /* holds: 0..=13 */) -> i32 { once(days, a) }
pub fn r_once_right(a: i32 /* holds: 0..=12 */) -> i32 { once(days, a) }
pub fn m_deeper(a: i32 /* holds: 0..=12 */) -> i32 { deeper(days, a) }
pub fn r_deeper_right(a: i32 /* holds: 0..=11 */) -> i32 { deeper(days, a) }
pub fn m_field(a: i32 /* holds: 0..=13 */) -> i32 { by_field(&Holds { f: days, more: 1 }, a) }
pub fn r_field_right(a: i32 /* holds: 0..=12 */) -> i32 { by_field(&Holds { f: days, more: 1 }, a) }
pub fn m_list(a: i32 /* holds: 0..=13 */) -> i32 { by_list(&[other, days], a) }
pub fn r_list_right(a: i32 /* holds: 0..=12 */) -> i32 { by_list(&[other, days], a) }
pub fn e_pick(a: i32 /* holds: 0..=13 */) -> i32 { once(pick(true), a) }
pub fn e_pick_here(a: i32 /* holds: 0..=13 */) -> i32 { pick(true)(a) }
pub fn m_dyn(a: i32 /* holds: 0..=13 */) -> i32 { by_dyn(&days, a) }
pub fn r_dyn_right(a: i32 /* holds: 0..=12 */) -> i32 { by_dyn(&days, a) }
pub fn m_dyn_closure(a: i32 /* holds: 0..=13 */) -> i32 { by_dyn(&|x| days(x), a) }
pub fn r_dyn_closure_right(a: i32 /* holds: 0..=12 */) -> i32 { by_dyn(&|x| days(x), a) }
pub fn m_impl(a: i32 /* holds: 0..=13 */) -> i32 { by_impl(days, a) }
pub fn r_impl_right(a: i32 /* holds: 0..=12 */) -> i32 { by_impl(days, a) }
pub fn m_table(a: i32 /* holds: 0..=13 */) -> i32 { at_table(&TABLE, a) }
pub fn r_table_right(a: i32 /* holds: 0..=12 */) -> i32 { at_table(&TABLE, a) }
pub fn m_table_here(a: i32 /* holds: 0..=13 */) -> i32 { once(TABLE[1], a) }
pub fn m_makes(a: i32 /* holds: 0..=13 */) -> i32 { makes(days)(a) }
pub fn r_makes_right(a: i32 /* holds: 0..=12 */) -> i32 { makes(days)(a) }
pub fn m_boxed(a: i32 /* holds: 0..=12 */) -> i32 { boxed(days)(a) }
pub fn r_boxed_right(a: i32 /* holds: 0..=11 */) -> i32 { boxed(days)(a) }
pub fn k_itself(a: i32 /* holds: 0..=59 */) -> i32 { itself(a) + by_table(a) }
pub fn w_puts(a: i32) { puts(days); }
pub fn l_calls(a: i32) -> i32 { unsafe { PLACE(a) } }
pub fn m_two(a: i32 /* holds: 0..=12 */) -> i32 {
    once(days, a) +
    once(days, a + 1)
}
pub fn m_option(a: i32 /* holds: 0..=13 */) -> i32 { let f: Option<fn(i32) -> i32> = Some(days); f.map_or(0, |f| once(f, a)) }
pub fn m_iter(a: i32 /* holds: 0..=13 */) -> i32 { [a].iter().map(|x| *x).map(days).sum() }
pub fn m_cast(a: i32 /* holds: 0..=13 */) -> i32 { let n = days as fn(i32) -> i32 as usize; let f: fn(i32) -> i32 = unsafe { std::mem::transmute(n) }; once(f, a) }
// a table: each line that names it answers for itself
fn twice_by(all: &[fn(i32) -> i32; 2], a: i32) -> i32 { all[0](a) + all[0](a) }
fn harmless(a: i32) -> i32 { a }
static BOTH: [fn(i32) -> i32; 2] = [days, harmless];
pub fn m_table_two_lines(a: i32 /* holds: 0..=12 */) -> i32 {
    let x = twice_by(&BOTH, a + 1);
    x + twice_by(&BOTH, a)
}
pub fn r_table_two_lines(a: i32 /* holds: 0..=11 */) -> i32 {
    let x = twice_by(&BOTH, a + 1);
    x + twice_by(&BOTH, a)
}
fn by_any(f: &dyn Fn(i32) -> i32, a: i32) -> i32 { f(a) }
pub fn m_dyn_two_lines(a: i32 /* holds: 0..=12 */) -> i32 {
    let x = by_any(&days, a + 1);
    x + by_any(&days, a)
}
pub fn r_same_table(a: bool) -> bool { let (x, y) = (&BOTH, &BOTH); std::ptr::eq(x, y) }
// Whoever cleans up may do that because of a crash, and can ask for it
pub fn w_cleans_up() -> i32 { if std::thread::panicking() { days(13) } else { 0 } }
pub struct Later<F: FnMut()>(F);
impl<F: FnMut()> Drop for Later<F> { fn drop(&mut self) { (self.0)() } }
pub fn w_later(x: u8) -> i32 { let _later = Later(|| if std::thread::panicking() { days(13); }); 3 / x as i32 }
// Whoever catches one goes on
pub fn m_goes_on() -> i32 { let _what = std::panic::catch_unwind(|| panic!()); days(13) }
pub fn w_caught(x: u8) -> i32 { if std::panic::catch_unwind(|| if x > 3 { panic!() }).is_err() { days(13) } else { 0 } }
// Where something is unsafe, an address that nobody knows can be a wrong one
pub fn q_caught(x: u8) -> i32 { if std::panic::catch_unwind(|| if x > 3 { panic!() }).is_err() { days(12) } else { days(3) } }
pub fn w_caught_again(x: u8) -> i32 { let all = || { let one = std::panic::catch_unwind(|| assert!(x < 3)); if let Err(what) = one { std::panic::resume_unwind(what) } }; if std::panic::catch_unwind(all).is_err() { days(13) } else { 0 } }
