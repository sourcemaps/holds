#[macro_export]
macro_rules! only_plain { ($t:ident) => { pub fn w_plain() -> $t { 13u8.into() } }; }
