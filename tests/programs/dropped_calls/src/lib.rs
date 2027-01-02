pub fn days(m: u8 /* holds: 1..=12 */) -> u8 { m }
macro_rules! left { ($e:expr) => { { #[cfg(feature = "on")] { return $e; } 3u8 } } }
macro_rules! tricky { ($e:expr) => { { #[cfg_attr(unix, cfg(feature = "on"))] { return $e; } 3u8 } } }
macro_rules! make_struct { ($n:ident) => { pub struct $n; } }
make_struct!(Month);
impl Month { pub fn new(m: u8 /* holds: 1..=12 */) -> u8 { m } }

pub fn w_map() -> u8 { left!([13u8].into_iter().map(days).sum::<u8>()) }
pub fn w_val() -> u8 { left!({ let f = days; f(13) }) }
pub fn w_struct() -> u8 { left!(Month::new(13)) }
pub fn w_cfg_attr() -> u8 { tricky!(days(13)) }
