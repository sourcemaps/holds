// A name can mean something else than its text says: a type that stands for another one, a variable, a function in a trait. `n_`: nothing gets asked.
pub mod units {
    pub type Month = u8; // holds: 1..=12
    pub type Plain = u8;
}
use units::Month;
use units::Month as M;
pub fn m_direct(x: u8) -> units::Month { x }
pub fn m_used(x: u8) -> Month { x }
pub fn m_renamed(x: u8) -> M { x }
pub mod deep { use super::units::*; pub fn m_glob(x: u8) -> Month { x } pub fn n_plain(x: u8) -> Plain { x } }
pub mod shadow { type Month = u8; pub fn n_other(x: u8) -> Month { x } }
pub fn need(x: Month) -> u8 { x }
pub fn m_calls(x: u8) -> u8 { need(x) }
pub fn r_calls() -> u8 { need(3) }
pub fn m_some(x: u8) -> Option<Month> { Some(x) }
pub fn r_some(x: u8) -> Option<Month> { x.checked_sub(5).map(|x| x % 12 + 1) }
pub fn m_pair(x: u8) -> (Month, u8) { (x, x) }
pub fn w_vec(x: u8) -> Vec<Month> { vec![x] }
pub fn w_local() -> u8 {
    type Day = u8; // holds: 1..=31
    fn inner(x: Day) -> u8 { x }
    inner(99)
}
macro_rules! takes { ($of:ty) => { pub struct Taken(pub $of); } }
takes!(Month);

// Variables and fields with the name of a function
pub fn days(m: u8 /* holds: 1..=12 */) -> u8 { m }
pub struct P { pub days: u8 }
pub fn r_let(m: u8) -> u8 {
    let days = days(m % 12 + 1);
    let more = days ^ 1;
    more
}
pub fn n_field(p: &P) -> u8 { p.days }
pub fn n_new(x: u8) -> P { P { days: x } }
pub fn n_closure(v: &[u8]) -> u32 { v.iter().map(|days| *days as u32).fold(0, |a, b| a ^ b) }
pub fn n_for(v: &[u8]) -> u8 {
    let mut s = 0;
    for days in v {
        s ^= *days;
    }
    s
}
pub fn n_match(v: Option<u8>) -> u8 {
    match v {
        Some(days) => days,
        None => 0,
    }
}

// Two with one name in one line
pub mod left { pub fn r_same() -> u8 /* holds: 1 */ { 1 } } pub mod right { pub mod deep { pub fn r_same() -> u8 /* holds: 2 */ { 2 } } }
// The second one begins in the line of the first one
pub mod one { pub fn r_split() -> u8 /* holds: 1 */ { 1 } } pub mod two { pub mod deep { pub
fn r_split() -> u8 /* holds: 2 */ { 2 } } }
pub fn r_both() -> u8 /* holds: 3 */ { left::r_same() + right::deep::r_same() }

// Functions that are called like the one that they call
pub struct Inner;
pub struct Outer(Inner);
impl Inner { pub fn m_write(&self, i: u8 /* holds: ..=4 */) -> u8 { if i > 3 { self.m_write(9) } else { i } } }
impl Outer { pub fn m_write(&self, i: u8) -> u8 { self.0.m_write(i) } }
pub struct Any<T>(pub T, pub Inner);
impl<T> Any<T> { pub fn w_take(&self, i: u8 /* holds: ..=4 */) -> u8 { if i > 100 { self.w_take(9) } else { i } } }
pub struct More<T>(pub Any<T>);
impl<T> More<T> { pub fn w_take(&self, i: u8) -> u8 { self.0.w_take(i) } }
pub fn grow(x: u8 /* holds: ..=4 */) -> u8 { x }
#[test]
fn w_alone() { grow(72); }
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn w_grow() { super::grow(72); }
    fn w_helper() -> u8 { self::grow(3) }
    // holds: gives ..=3
    fn w_gives() -> u8 { 200 }
    fn n_nothing() -> u8 { 200 }
}

// What counts is the release build
// holds: gives ..=9
#[cfg(debug_assertions)]
pub fn w_debug() -> u8 { 3 }
// holds: gives ..=9
pub fn m_release() -> u8 { if cfg!(debug_assertions) { 3 } else { 13 } }
// holds: gives ..=9
pub fn r_release() -> u8 { if cfg!(debug_assertions) { 13 } else { 3 } }

// Numbers that don't fit are an error on their own, see whole.rs. These patterns are inside of others
pub fn w_nested(a: u8) -> u8 { fn inner(x: Option<u8> /* holds: Some(1..=9) */) -> u8 { x.unwrap_or(1) } inner(Some(a)) }
#[cfg(debug_assertions)]
pub fn w_debug_calls() -> u8 { days(13) }
pub fn w_debug_inside(x: u8) -> u8 { #[cfg(debug_assertions)] { days(13); } x }
pub fn w_debug_macro(x: u8) -> u8 { debug_assert!(days(x) > 0); x }
pub fn w_debug_if(x: u8) -> u8 { if cfg!(debug_assertions) { days(x) } else { x } }

// Inputs without a name, and one that's called like its function
// holds: gives Some(1..=12)
pub fn m_apart((a, _b): (u8, u8)) -> Option<u8> { Some(a) }
// holds: gives Some(1..=12)
pub fn m_under(_: u8, x: u8) -> Option<u8> { Some(x) }
// holds: gives Some(1..=12)
pub fn m_same(m_same: u8) -> Option<u8> { Some(m_same) }
