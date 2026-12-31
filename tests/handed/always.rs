// `#[inline(always)]`: the compiler puts these into whoever calls them, also without optimizing. The calls still have to be there.
#[inline(always)] pub fn days(x: u8 /* holds: 1..=12 */) -> u8 { x }
pub fn m_plain() -> u8 { days(13) }
pub fn r_plain(x: u8) -> u8 { days(x % 12 + 1) }
#[inline(always)] pub fn through(x: u8) -> u8 { days(x % 13) }
pub fn n_through(x: u8) -> u8 { through(x) }
pub struct One(u8);
impl One { #[inline(always)] pub fn set(&mut self, x: u8 /* holds: 1..=12 */) { self.0 = x } }
pub fn m_method(one: &mut One) { one.set(0) }
pub fn r_method(one: &mut One) { one.set(7) }
#[inline(always)] pub fn size<T>(_: &T, x: u8 /* holds: 1..=12 */) -> u8 { x }
pub fn m_generic() -> u8 { size(&1u8, 13) }
pub fn r_generic() -> u8 { size(&"x", 12) }
