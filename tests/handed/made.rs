// What a macro writes stands nowhere in the text, also not whether it's generic.
use std::marker::PhantomData;
pub fn days(m: usize /* holds: 1..=12 */) -> usize { m }
macro_rules! make { ($n:ident, $t:ident) => {
    pub struct $n<$t>(PhantomData<$t>);
    impl<$t> $n<$t> { pub fn w_size(&self) -> usize { days(std::mem::size_of::<$t>()) } }
} }
make!(One, T);
pub fn use_one(x: One<u8>) -> usize { x.w_size() }
macro_rules! gives { ($n:ident) => { pub fn $n<T>(_: T) -> usize { days(std::mem::size_of::<T>()) } } }
gives!(w_gives);
pub fn use_gives() -> usize { w_gives(3u8) }
macro_rules! plain { ($n:ident, $m:expr) => { pub fn $n() -> usize { days($m) } } }
plain!(r_plain, 12);
plain!(m_plain, 13);
pub trait Tell { fn r_tell(&self) -> usize; }
macro_rules! tells { ($($t:ty),*) => { $(impl Tell for $t { fn r_tell(&self) -> usize { days(std::mem::align_of::<$t>()) } })* } }
tells!(Vec<u8>);
pub trait Say { fn w_say(&self) -> usize; }
macro_rules! says { ($t:ident, $of:ty) => { impl<$t> Say for $of { fn w_say(&self) -> usize { days(std::mem::size_of::<$t>()) } } } }
says!(T, Option<T>);
pub fn use_say() -> usize { Some(3u8).w_say() }
