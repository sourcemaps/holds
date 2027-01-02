pub struct Month(pub u8);
impl From<u8> for Month { fn from(x: u8 /* holds: 1..=12 */) -> Month { Month(x) } }
macro_rules! both {
    ($t:ident) => {
        pub fn u_helper() -> $t { 5u8.into() }
        pub mod sub { pub fn u_helper<T>(_: T) -> super::$t { 13u8.into() } }
    };
}
both!(Month);
