// A constant that can't become a function: what it's set to needs the kinds around it. That's no reason to ask nothing in this file any more.
pub const fn days(x: u8 /* holds: 1..=12 */) -> u8 { x }
pub struct Has<const N: u8>;
impl<const N: u8> Has<N> { const MOST: u8 = days(N); pub fn most() -> u8 { Self::MOST } }
pub type Month = u8 /* holds: 1..=12 */;
pub fn month(x: Month) -> u8 { x }
pub fn some(x: Option<u8> /* holds: None | Some(1..=5) */) -> u8 { x.unwrap_or(1) }
pub fn m_type() -> u8 { month(13) }
pub fn r_type() -> u8 { month(12) }
pub fn m_some() -> u8 { some(Some(6)) }
pub fn r_some(x: u8) -> u8 { some(Some(x % 5 + 1)) }
