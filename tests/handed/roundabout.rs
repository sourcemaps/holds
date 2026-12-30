// The truth stands in the names. `m_`: a mistake, and it has to be found. `r_`: right, and decided. `w_`: may be wrong, so never "ok". `q_`: right, so never a "mistake".
#![allow(unused, static_mut_refs)]
use std::collections::HashMap;
pub fn days(x: i32 /* holds: 0..=12 */) -> i32 { x }
pub fn other(x: i32) -> i32 { x }
type F = fn(i32) -> i32;
pub struct Holds { pub f: F }
static TABLE: [F; 2] = [other, days];
static DEEP: &[&[F]] = &[&[other], &[days]];
static mut PLACE: F = days;
const HERE: F = days;
static LOCK: std::sync::Mutex<F> = std::sync::Mutex::new(days);
fn once(f: F, x: i32) -> i32 { f(x) }
fn at_table(all: &[F; 2], x: i32) -> i32 { all[1](x) }
fn own_table(all: &[F; 2], x: i32) -> i32 { TABLE[1](x) }
fn puts(h: &mut Holds) { h.f = days; panic!() }
fn wrap<G: Fn(i32) -> i32>(g: G) -> impl Fn(i32) -> i32 { move |x| g(x + 1) }
fn run<G: Fn(i32) -> i32>(g: G, x: i32) -> i32 { g(x) }
fn run_run<G: Fn(i32) -> i32>(g: G, x: i32) -> i32 { run(g, x) }
fn rec(f: F, n: i32) -> i32 { if n > 1000 { f(n) } else { rec(f, n + 1) } }
fn pick(n: i32) -> F { match n { 0 => other, _ => days } }
fn keep(f: F) -> F { f }
fn iter_all(f: F, all: &[i32]) -> i32 { let mut s = 0; for x in all { s ^= f(*x); } s }
trait Asks { fn ask(&self, x: i32) -> i32; }
impl Asks for F { fn ask(&self, x: i32) -> i32 { self(x) } }
fn by_trait(a: &dyn Asks, x: i32) -> i32 { a.ask(x) }
// 1. after a crash
pub fn says_puts(a: i32) -> i32 { let mut h = Holds { f: other }; let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| puts(&mut h))); (h.f)(a) }
// 2. something that others can change
pub fn w_place(a: i32) -> i32 { unsafe { PLACE(a) } }
pub fn w_lock(a: i32) -> i32 { (LOCK.lock().unwrap())(a) }
pub fn m_const(a: i32) -> i32 { HERE(a) }
pub fn m_const_on(a: i32) -> i32 { once(HERE, a) }
// 3. tables
pub fn w_table_two(a: i32) -> i32 {
    at_table(&TABLE, 3) +
    at_table(&TABLE, a)
}
pub fn q_table_own(a: i32) -> i32 { own_table(&TABLE, a) }
pub fn m_deep(a: i32) -> i32 { once(DEEP[1][0], a) }
// 4. heap and collections
pub fn m_vec(a: i32) -> i32 { let v: Vec<F> = vec![other, days]; let mut s = 0; for f in &v { s ^= f(a); } s }
pub fn m_box(a: i32) -> i32 { let b: Box<dyn Fn(i32) -> i32> = Box::new(wrap(days)); b(a) }
pub fn w_map(a: i32) -> i32 { let mut m: HashMap<i32, F> = HashMap::new(); m.insert(1, days); m[&1](a) }
pub fn m_rc(a: i32) -> i32 { let r: std::rc::Rc<dyn Fn(i32) -> i32> = std::rc::Rc::new(days); let q = r.clone(); q(a) }
// 5. again and again
pub fn w_rec(a: i32 /* holds: 0..=5 */) -> i32 { rec(days, a) }
pub fn m_iter(a: i32) -> i32 { iter_all(days, &[1, a]) }
pub fn m_loop(a: i32 /* holds: 0..=100 */) -> i32 { let mut f: F = other; for i in 0..a { f = days; } f(a) }
// 6. others in between
pub fn w_thread(a: i32) -> i32 { std::thread::spawn(move || days(a)).join().unwrap_or(0) }
pub fn w_thread_on(a: i32) -> i32 { let f: F = days; std::thread::spawn(move || f(a)).join().unwrap_or(0) }
pub fn m_keep(a: i32) -> i32 { keep(days)(a) }
pub fn m_keep_twice(a: i32) -> i32 { once(keep(keep(days)), a) }
pub fn m_sort(a: &mut Vec<i32>) { a.sort_by_key(|x| days(*x)) }
pub fn m_sort_on(a: &mut Vec<i32>) { a.sort_by_key(|x| once(days, *x)) }
// 7. generic
pub fn m_run_run(a: i32) -> i32 { run_run(days, a) }
pub fn r_run_run(a: i32 /* holds: 0..=12 */) -> i32 { run_run(days, a) }
pub fn m_run_later(a: i32) -> i32 {
    let f = days;
    run(f, a)
}
pub fn m_wrap(a: i32 /* holds: 0..=12 */) -> i32 { run(wrap(days), a) }
pub fn r_wrap(a: i32 /* holds: 0..=11 */) -> i32 { run(wrap(days), a) }
pub fn w_give() -> impl Fn(i32) -> i32 { wrap(days) }
pub fn w_give_plain() -> impl Fn(i32) -> i32 { days }
pub fn m_uses(a: i32) -> i32 { w_give()(a) + w_give_plain()(a) }
// 8. as something else
pub fn m_trait(a: i32) -> i32 { by_trait(&(days as F), a) }
pub fn w_number(a: i32) -> i32 { let n = days as F as usize ^ 1; let f: F = unsafe { std::mem::transmute(n ^ 1) }; f(a) }
pub fn m_bytes(a: i32) -> i32 { let b: [u8; 8] = unsafe { std::mem::transmute(days as F) }; let f: F = unsafe { std::mem::transmute(b) }; once(f, a) }
pub fn m_union(a: i32) -> i32 { union U { f: F, n: usize } let u = U { f: days }; let v = U { n: unsafe { u.n } }; once(unsafe { v.f }, a) }
pub fn m_option(a: i32) -> i32 { let f: Option<F> = if a > 3 { Some(days) } else { None }; match f { Some(f) => once(f, a), None => 0 } }
pub fn m_partial(a: i32) -> i32 { let add = |f: F, n: i32| move |x: i32| f(x + n); add(days, 5)(a) }
pub fn m_default(a: i32) -> i32 { Some(a).map_or_else(|| 0, days) }
pub fn m_cell(a: i32) -> i32 { let c = std::cell::Cell::new(other as F); c.set(days); c.get()(a) }
pub fn w_refcell(a: i32) -> i32 { let c = std::cell::RefCell::new(vec![other as F]); c.borrow_mut().push(days); let f = c.borrow()[1]; f(a) }

// Two answers that nobody works out, one on each path. What's known of the first (it's a bool) says nothing about the second.
fn is_even(n: u32) -> bool { if n == 0 { true } else { !is_even(n - 1) } }
fn counted(n: u32) -> u8 { if n == 0 { 0 } else { (counted(n - 1) + 1).min(200) } }

// holds: gives 2..=30
pub fn w_bool_or_number(a: bool, n: u32) -> u32 {
    if a {
        return 2 + is_even(n) as u32;
    }
    if counted(n) > 150 { 31 } else { 12 }
}

// holds: gives 2..=30
pub fn w_number_or_bool(a: bool, n: u32) -> u32 {
    if a {
        return if counted(n) > 150 { 31 } else { 12 };
    }
    2 + is_even(n) as u32
}
pub fn r_box(a: i32 /* holds: 1..=12 */) -> i32 { days(*Box::new(a)) }
pub fn r_pushed(a: i32 /* holds: 1..=12 */) -> i32 { let mut all = Vec::new(); all.push(a); all.push(40); days(all[0]) }
pub fn m_pushed(a: i32 /* holds: 1..=12 */) -> i32 { let mut all = Vec::new(); all.push(a); all.push(40); days(all[1]) }
pub fn r_string() -> i32 { let mut all = String::from("ab"); all.push('c'); days(all.len() as i32) }
