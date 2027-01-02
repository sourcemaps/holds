use std::collections::HashMap as Many;
pub fn days(m: u8 /* holds: 1..=12 */) -> u8 { m }
pub struct Shelf;
impl Shelf { pub fn new(m: u8 /* holds: 1..=12 */) -> u8 { m } }
macro_rules! left { ($($e:tt)*) => { { #[cfg(feature = "on")] { let _ = { $($e)* }; } 3u8 } } }
macro_rules! show { ($e:expr) => { println!("{}", $e) } }
pub fn q_variable(days: u8) -> u8 { left!(days + 1) }
pub fn q_pair(x: (u8, u8)) -> u8 { let (days, _) = x; left!(days + 1) }
pub fn q_some(x: Option<u8>) -> u8 { if let Some(days) = x { left!(days + 1) } else { 0 } }
pub fn q_foreign() -> u8 { left!(Vec::<u8>::new()); left!(Many::<u8, u8>::new()) }
pub fn q_shown() { show!(days(3)); show!([1u8, 2].into_iter().map(days).count()); }
pub fn w_other(x: Option<u8>) -> Option<u8> { left!(x.map(days)); left!(x.map(|x| days(x + 100))); None }
