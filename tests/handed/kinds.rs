// What a library offers can get other kinds than those that it uses itself. `o_`: that's open.
use std::mem::size_of;
pub fn days(m: usize /* holds: 1..=12 */) -> usize { m }
pub trait Eff { fn x(&self); }
impl Eff for u8 { fn x(&self) {} }
pub struct S;
pub struct H<T>(T);
pub trait Own { fn o_own<T: Eff>(&self, t: T) { t.x() } fn plain(&self) {} }
impl Own for S {}
pub trait Of { type A: Eff; fn a(&self) -> Self::A; fn o_of(&self) { self.a().x() } }
impl<T: Eff + Copy> Of for H<T> { type A = T; fn a(&self) -> T { self.0 } }
pub trait Known { fn of(&self) -> u8; fn known(&self) -> u8 { self.of() } }
impl Known for H<u8> { fn of(&self) -> u8 { self.0 } }
pub fn all() { S.o_own(1u8); H(1u8).o_of(); H(1u8).known(); S.plain(); }

impl<T> H<T> { pub const W_RAW: fn() -> usize = || days(size_of::<r#T>()); }
impl<r#U> H<(U, u8)> { pub const W_RAW_TOO: fn() -> usize = || days(size_of::<U>()); }
impl<T> H<[T; 2]> { pub const W_VALUE: fn(u8) -> usize = |_| days(size_of::<T>()); }
pub fn values() -> usize { (H::<u8>::W_RAW)() + (H::<(u8, u8)>::W_RAW_TOO)() + (H::<[u8; 2]>::W_VALUE)(1) }

macro_rules! any { ($($x:tt)*) => { pub fn $($x)* }; }
any!(w_any<T>(_: &T) -> usize { days(size_of::<T>()) });
macro_rules! boxed { () => { pub fn w_boxed(x: Box<impl Has>) -> usize { days(x.has()) } }; }
boxed!();
macro_rules! of { ($n:ident, $t:ty) => { pub fn $n(x: $t) -> usize { days(x.has()) } }; }
of!(w_input, impl Has);
macro_rules! value { ($n:ident) => { impl<T> H<T> { pub const $n: fn(u8) -> usize = |_| days(size_of::<T>()); } }; }
value!(W_MACRO);
pub trait Has { fn has(&self) -> usize; }
impl Has for u8 { fn has(&self) -> usize { 1 } }
macro_rules! list { ($t:ty) => { impl Tells for Vec<$t> { fn r_tells(&self) -> usize { days(3) } } }; }
pub trait Tells { fn r_tells(&self) -> usize; }
list!(u8);
pub fn made() -> usize { w_any(&1u8) + w_boxed(Box::new(1u8)) + w_input(1u8) + (H::<u8>::W_MACRO)(1) + vec![1u8].r_tells() }
