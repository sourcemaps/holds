pub fn hours(x: i32 /* holds: 0..=24 */) -> i32 { x }
pub fn now() -> bool { std::time::SystemTime::now().elapsed().is_ok() }
#[macro_export]
macro_rules! make { ($name:ident, $value:expr) => { pub fn $name() -> i32 { $crate::hours($value) } }; }
