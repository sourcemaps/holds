#[macro_export]
macro_rules! both {
    ($t:ident) => {
        pub fn u_helper() -> $t { 5u8.into() }
        pub mod sub { pub fn u_helper<T>(_: T) -> super::$t { 13u8.into() } }
    };
}
