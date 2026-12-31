// Whoever uses a library can have its traits for types of their own. `w_`: that's not fine for all of these.
pub fn days(m: usize /* holds: 1..=12 */) -> usize { m }
pub trait Size {
    fn w_size(&self) -> usize { days(std::mem::size_of_val(self)) }
    fn w_other(&self) -> usize { days(self.count()) }
    fn w_static() -> usize where Self: Sized { days(std::mem::size_of::<Self>()) }
    fn w_generic<T>(&self, _: T) -> usize { days(std::mem::size_of::<T>()) }
    fn w_macro(&self) -> usize { sized!(self) }
    fn w_closure(&self) -> usize { (|| days(std::mem::size_of_val(self)))() }
    fn w_nested(&self) -> usize { fn inner(x: usize) -> usize { x % 12 } days(inner(self.count())) }
    // holds: gives 1..=12
    fn w_gives(&self) -> usize { std::mem::size_of_val(self) }
    fn count(&self) -> usize { 3 }
    fn r_fixed(&self) -> usize { days(3) }
    fn m_fixed(&self) -> usize { days(13) }
    fn r_input(&self, x: usize) -> usize { days(x % 12 + 1) }
}
#[macro_export] macro_rules! sized { ($x:expr) => { $crate::days(std::mem::size_of_val($x)) }; }
impl Size for u8 {}
pub trait Limited {
    fn deep(&self, n: u8 /* holds: 0..=5 */) -> u8;
    fn w_wide(&self) -> u8 { self.deep(3) }
}
impl Limited for u8 { fn deep(&self, n: u8 /* holds: 0..=5 */) -> u8 { n } }
pub trait Constant: Sized { const W_SIZE: fn() -> usize = || days(std::mem::size_of::<Self>());
    const R_FIXED: fn() -> usize = || days(3); }
impl Constant for u8 {}
macro_rules! make { ($name:ident) => { pub trait $name { fn w_made(&self) -> usize { days(std::mem::size_of_val(self)) } } impl $name for u8 {} }; }
make!(Made);

// Nobody else can have these
trait Private { fn r_private(&self) -> usize { days(std::mem::size_of_val(self)) } }
impl Private for u8 {}
pub(crate) trait Near { fn r_near(&self) -> usize { days(std::mem::size_of_val(self)) } }
impl Near for u8 {}
mod sealed { pub trait Sealed {} impl Sealed for u8 {} }
pub trait Shut: Copy + sealed::Sealed { fn r_shut(&self) -> usize { days(std::mem::size_of_val(self)) } }
impl Shut for u8 {}
// But these can come from outside
trait Blanket { fn w_blanket(&self) -> usize { days(std::mem::size_of_val(self)) } }
impl<T> Blanket for T {}
mod half { pub trait Half {} impl<T> Half for T {} }
pub trait Open: half::Half { fn w_open(&self) -> usize { days(std::mem::size_of_val(self)) } }
impl Open for u8 {}
mod shown { pub trait Shown {} impl Shown for u8 {} }
pub use shown::Shown;
pub trait Wide: Shown { fn w_wide_open(&self) -> usize { days(std::mem::size_of_val(self)) } }
impl Wide for u8 {}
pub fn all() {
    let x = 1u8;
    (x.w_size(), x.w_other(), u8::w_static(), x.w_generic(1u8), x.w_macro(), x.w_closure(), x.w_nested(), x.w_gives(), x.r_fixed(), x.m_fixed(), x.r_input(1));
    (x.w_wide(), (<u8 as Constant>::W_SIZE)(), (<u8 as Constant>::R_FIXED)(), x.w_made(), x.r_private(), x.r_near(), x.r_shut(), x.w_blanket(), x.w_open(), x.w_wide_open());
}
