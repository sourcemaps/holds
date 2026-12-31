// Functions with limits under other names, and what a build without them leaves out.
#[cfg_attr(all(), deprecated)]
pub fn days(m: u8 /* holds: 1..=12 */) -> u8 { m }
use crate::days as renamed_d;
pub fn w_renamed<T>(_: &T) -> u8 { renamed_d(99) }
#[cfg_attr(windows, deprecated(note = "x"))]
pub fn other(m: u8 /* holds: 1..=12 */) -> u8 { m }
use crate::other as renamed_o;
pub fn w_other<T>(_: &T) -> u8 { renamed_o(99) }
mod ren { pub fn out_days(m: u8 /* holds: 1..=12 */) -> u8 { m } pub mod more { pub use super::out_days as also; } }
pub use ren::{out_days as re_days, more::also as third};
#[cfg(feature = "extra")]
pub fn w_feat() -> u8 { re_days(99) }
#[cfg(feature = "extra")]
pub fn w_feat_third() -> u8 { third(99) }
pub fn r_named() -> u8 { re_days(9) + renamed_d(3) + renamed_o(2) + third(1) }
pub fn m_named() -> u8 { re_days(19) }
#[cfg_attr(all(), deprecated(since = "1", note = "x"), inline)]
pub fn w_again<T>(m: u8 /* holds: 1..=12 */, x: &T) -> u8 { if m > 1 { again(99, x) } else { m } }
pub use w_again as again;
