// Every function in here has to be in the answer, whatever the build does with it. See tests/count.py.
use std::cell::Cell;
use std::sync::LazyLock;
#[cfg(any(test, feature = "more"))] pub mod approx;
#[cfg(test)] mod naive;
#[cfg(windows)] pub mod system;
pub struct Guard<T, F> where F: FnOnce(T) { value: Option<T>, drops: Option<F> }
pub fn guard<T, F>(value: T, drops: F) -> Guard<T, F> where F: FnOnce(T) { Guard { value: Some(value), drops: Some(drops) } }
impl<T, F> Drop for Guard<T, F> where F: FnOnce(T) { fn drop(&mut self) { if let (Some(drops), Some(value)) = (self.drops.take(), self.value.take()) { drops(value) } } }
thread_local! { static LAST: Cell<u8> = const { Cell::new(0) } }
pub fn last() -> u8 { LAST.with(|one| one.get()) }
pub static LATER: LazyLock<u8> = LazyLock::new(|| { fn asks() -> u8 { 1 } asks() });
pub const ALWAYS: u8 = { const fn three() -> u8 { 3 } three() };
pub struct Few<const N: usize>;
impl Few<{ 1 + 1 }> { pub fn two(&self) -> u8 { fn inner() -> u8 { 2 } inner() } }
pub trait Shape { fn area(&self) -> u8; fn twice(&self) -> u8 { self.area() * 2 } }
impl Shape for u8 { fn area(&self) -> u8 { *self } }
fn nobody_calls_it() {}
pub async fn waits() -> u8 { 3 }
pub unsafe extern "C" fn for_others() {}
#[cfg(feature = "more")] pub fn more() -> u8 { 3 }
#[cfg(not(feature = "more"))] pub fn more() -> u8 { 4 }
#[cfg(debug_assertions)] pub fn only_there() {}
mod inner { pub(super) fn same() {} pub mod deep { pub fn same() {} } }
pub fn same() { inner::same(); inner::deep::same() }
#[test] fn alone() {}
#[cfg(test)]
mod tests {
    fn helps() -> u8 { 3 }
    #[test]
    fn works() { assert_eq!(helps(), 3) }
}
