// Constants in a generic `impl` or a trait: another one for each type.
use std::marker::PhantomData; use std::mem::size_of;
pub const fn days(m: usize /* holds: 1..=12 */) -> usize { m }
pub struct Boxed<T>(PhantomData<T>);
impl<T> Boxed<T> {
    pub const W_N: usize = days(size_of::<T>());
    pub const R_THREE: usize = days(3);
    pub const M_THIRTEEN: usize = days(13);
    pub const W_SELF: usize = days(size_of::<Self>());
    pub const R_CLOSED: fn() -> usize = || days(4);
}
pub fn use_fn() -> usize { Boxed::<u8>::W_N }
pub fn use_self() -> usize { Boxed::<[u8; 12]>::R_THREE }
pub struct Arr<const N: usize>;
impl<const N: usize> Arr<N> { pub const W_ARR: usize = days(N); pub const W_ARRF: fn() -> usize = || days(N); }
pub fn use_arr() -> usize { Arr::<3>::W_ARR + (Arr::<3>::W_ARRF)() }
pub trait Has { const N: usize = 3; const W_TWICE: usize = days(Self::N * 2); const W_LATE: fn() -> usize = || days(Self::N); const R_SURE: usize = days(5);
    fn name(&self) -> usize { Self::W_TWICE + (Self::W_LATE)() + Self::R_SURE } }
pub struct A; impl Has for A {} impl Has for u8 { const N: usize = 6; }
pub fn use_a() -> usize { A.name() + 3u8.name() }
pub struct Plain; impl Plain { const K: usize = 5; pub const Q_PLAIN: usize = days(Self::K); pub const M_PLAIN: fn() -> usize = || days(Self::K + 8); }
impl<'a> Has for &'a Plain { const R_SURE: usize = 1; }
pub fn gen_in<T>() -> usize { const R_IN: usize = days(3); R_IN + const { days(size_of::<T>()) } }
pub fn use_gen() -> usize { gen_in::<u8>() }
