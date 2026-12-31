// The compiled program doesn't show what the compiler works out itself, and a macro can write the same call twice.
pub const fn days(m: usize /* holds: 1..=12 */) -> usize { m }
macro_rules! twice { ($x:expr) => { $x + $x }; }
macro_rules! hid { ($x:expr) => { const { $x } }; }
macro_rules! no { ($x:expr) => { 1 }; }
pub fn w_const() -> usize { twice!(days(3)) + const { days(99) } }
pub fn w_len() -> usize { twice!(days(3)) + [0u8; days(99)].len() }
pub fn w_mac() -> usize { twice!(days(3)) + hid!(days(99)) }
pub fn r_twice() -> usize { twice!(days(3)) }
pub fn r_no() -> usize { days(3) + no!(days(99)) }
pub fn r_vec() -> Vec<usize> { vec![days(1), days(2)] }
