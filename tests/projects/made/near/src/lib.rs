pub fn days(m: u8 /* holds: 1..=12 */) -> u8 { m }
#[macro_export]
macro_rules! make {
    ($name:ident) => { pub fn $name(x: u8) -> u8 { $crate::days(x) } };
    ($name:ident, $value:expr) => { pub fn $name() -> u8 { $crate::days($value) } };
}
make!(m_near);
