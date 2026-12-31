// A constant of a generic `impl` has a function in it: for each type it's another one.
use std::marker::PhantomData;
pub fn days(m: usize /* holds: 1..=12 */) -> usize { m }
pub struct Boxed<T>(PhantomData<T>);
impl<T> Boxed<T> {
    pub const W_FN: fn(u8) -> usize = |_| days(std::mem::size_of::<T>());
    pub const R_FN: fn(u8) -> usize = |_| days(3);
}
pub fn r_use() -> usize { (Boxed::<u8>::W_FN)(0) + (Boxed::<u8>::R_FN)(0) }
macro_rules! imp { ($t:ident) => { impl<T> $t<T> { pub const W_MAC: fn(u8) -> usize = |_| days(std::mem::size_of::<T>()); } } }
imp!(Boxed);
pub fn r_mac() -> usize { (Boxed::<u8>::W_MAC)(0) }
