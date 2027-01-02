#[macro_export] macro_rules! load { ($p:literal) => { #[path = $p] mod shared; }; }
pub mod shared;
pub fn hook() {}
