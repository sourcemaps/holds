//! Closures and functions that get away where only their type says which ones they are.
use std::any::Any;
use std::marker::PhantomData;
use std::sync::Mutex;
pub fn days(x: i32 /* holds: 1..=12 */) -> i32 { x }

pub fn w_once<'a>(x: &'a i32) -> impl FnOnce(i32) -> i32 + 'a {
    move |m| {
        days(m.wrapping_add(*x))
    }
}
pub fn w_once_moved(x: Box<i32>) -> impl FnOnce(i32) -> i32 {
    move |m| {
        let y = x;
        days(m.wrapping_add(*y))
    }
}
fn hide<F: Fn(i32) -> i32 + 'static>(f: F) -> Box<dyn Any> {
    f(3);
    Box::new(f)
}
pub fn w_any(k: i32) -> Box<dyn Any> {
    hide(move |a| days(a.wrapping_add(k)))
}
pub fn w_any_plain() -> Box<dyn Any> {
    hide(days)
}
pub trait Tag: Send {}
impl<T: Send> Tag for T {}
fn tag<F: Fn(i32) -> i32 + Send + 'static>(f: F) -> Box<dyn Tag> {
    f(3);
    Box::new(f)
}
pub fn w_tag() -> Box<dyn Tag> {
    tag(|a| days(a))
}
pub fn w_tag_plain() -> Box<dyn Tag> {
    tag(days)
}
static KEPT: Mutex<Option<Box<dyn Any + Send>>> = Mutex::new(None);
fn keep<F: Fn(i32) -> i32 + Send + 'static>(f: F) {
    f(3);
    *KEPT.lock().unwrap() = Some(Box::new(f));
}
pub fn w_kept() {
    keep(|a| days(a))
}
pub fn w_kept_plain() {
    keep(days)
}
pub struct Key<F>(PhantomData<F>);
fn key<F: Fn(i32) -> i32 + 'static>(f: F) -> (*mut (), Key<F>) {
    f(3);
    (Box::into_raw(Box::new(f)) as *mut (), Key(PhantomData))
}
pub fn w_key() -> (*mut (), Key<impl Fn(i32) -> i32>) {
    key(|a| days(a))
}
struct Both<F> { by: F, n: i32 }
fn both<F: Fn(i32) -> i32 + 'static>(by: F) -> Box<dyn Any> {
    let both = Both { by, n: 3 };
    (both.by)(both.n);
    Box::new(both)
}
pub fn w_inside() -> Box<dyn Any> {
    both(|a| days(a))
}
pub fn w_inside_plain() -> Box<dyn Any> {
    both(days)
}
// Nothing gets away here
fn uses(b: Box<dyn Any>) -> bool { b.is::<i32>() }
pub fn r_number() -> bool {
    days(3);
    uses(Box::new(5))
}
pub fn q_error(n: i32) -> Result<i32, Box<dyn std::error::Error>> {
    let all: Vec<i32> = (1..=n.clamp(1, 12)).map(|a| days(a)).collect();
    let one: i32 = "7".parse::<i32>()?;
    Ok(one + all.len() as i32)
}
fn call(f: &dyn Fn(i32) -> i32) -> i32 { f(5) }
pub fn r_calls() -> i32 {
    call(&days) + call(&|a| days(a + 1))
}
