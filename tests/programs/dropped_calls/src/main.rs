macro_rules! left { ($e:expr) => { { #[cfg(feature = "on")] { return $e; } 3u8 } } }
pub fn w_crate_name() -> u8 { left!(dropped_calls::days(13)) }
fn main() { println!("{} {} {} {} {}", dropped_calls::w_map(), dropped_calls::w_val(), w_crate_name(), dropped_calls::w_struct(), dropped_calls::w_cfg_attr()); }
