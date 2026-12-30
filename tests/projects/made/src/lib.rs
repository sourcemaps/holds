pub fn days(m: u8 /* holds: 1..=12 */) -> u8 { m }
#[macro_use]
mod macros {
    macro_rules! one {
        ($name:ident, $value:expr) => {
            #[derive(Clone, PartialEq)]
            pub struct Of(u8);
            pub fn $name() -> u8 {
                let f = |x: u8| crate::days(x);
                f($value)
            }
        };
    }
}
mod a { one!(m_made, 13); }
mod b { one!(r_made, 12); }
macro_rules! only { () => { pub fn m_only(x: u8) -> u8 { days(x) } }; } // m_twice
only!(); // m_only
pub struct A;
pub struct B;
macro_rules! has { ($($ty:ident $n:literal),*) => { $(impl $ty { pub fn u_has(&self) -> u8 { days($n) } })* }; }
has!(A 13, B 1); // u_has
macro_rules! named { ($a:ident) => { pub mod $a { pub fn m_same() -> u8 { crate::days(14) } } }; }
named!(first); // m_same
named!(second); // m_same
macro_rules! inside { ($n:literal) => { pub fn m_inside(&self) -> u8 { days($n) } }; }
impl A { inside!(13); } // m_inside
impl B { inside!(14); } // m_inside
pub trait Is { fn u_tie(&self) -> u8; }
// Nobody can tell from the names which of the two it is, so they stay in the text of the macro
macro_rules! tie { ($ty:ty) => { impl Is for $ty { fn u_tie(&self) -> u8 { days(self.len() as u8) } } }; }
tie!([u8; 3]);
tie!([u8; 14]);
near::make!(m_far);
near::make! { r_far, 3 }
outer::make!(m_outside, 25);
outer::make!(r_outside, 24);
// Like the function that a `thread_local!` has, but only one of these is in one
macro_rules! begins { () => { pub fn __init() -> u8 { let deep = |x| { fn m_deep() -> u8 { days(13) } m_deep() ^ x }; deep(3) } }; }
begins!(); // __init m_deep
thread_local! { static M_LOCAL: u8 = days(13); }
pub fn k_local() -> u8 { M_LOCAL.with(|one| *one) }
mod below;
