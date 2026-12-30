pub fn days(x: i32 /* holds: 0..=12 */) -> i32 { x }
// holds: gives 1..=12
pub fn r_month(x: i32) -> i32 { x.rem_euclid(12) + 1 }
// holds: gives 1..=12
pub fn m_month(x: i32) -> i32 { x }
pub fn says(x: i32) -> i32 { debug_assert!({ println!("x"); true }); x }
pub struct Low(pub i32);
impl Low { pub fn new(x: i32 /* holds: 0..=12 */) -> Low { Low(x) } }
impl From<i32> for Low { fn from(x: i32 /* holds: 0..=12 */) -> Low { Low(x) } }
impl std::ops::Index<usize> for Low { type Output = i32; fn index(&self, _: usize /* holds: 0..=12 */) -> &i32 { &self.0 } }
// The root says how a release gets built, also if somebody only asks about this file
// holds: gives 1..
pub fn r_checked(a: u8) -> u8 { a + 1 }
#[macro_export]
macro_rules! near_macro { ($e:expr) => { $crate::days($e) }; }
#[macro_export]
macro_rules! near_debug { () => { debug_assert!({ println!("x"); true }) }; }
