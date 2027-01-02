//! 1
//! 2
#[macro_export]
macro_rules! loud { ($n:ident) => {
    pub fn $n() -> u8 {
        println!("LOUD"); 99 } } }
#[macro_export]
macro_rules! wrap { ($v:vis fn $n:ident() -> u8 $b:block) => { pub mod inner { $v fn $n() -> u8 {
        println!("LOUD"); 99 } } } }
