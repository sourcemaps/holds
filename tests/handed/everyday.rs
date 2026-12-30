// Limits on functions with everyday names. Others are called the same, and only the compiler knows who's meant. `n_`: nothing gets asked, and nothing
// without such a name is unsure in here.
pub struct Month(pub u8);
impl Month {
    pub fn new(m: u8 /* holds: 1..=12 */) -> Self { let all: Vec<u8> = Vec::new(); Month(m + all.len() as u8) }
    pub fn len(&self, more: u8 /* holds: ..=4 */) -> u8 { self.0 ^ more ^ "abc".len() as u8 }
}
impl From<u8> for Month { fn from(m: u8 /* holds: 1..=12 */) -> Self { Month(m) } }
pub fn n_new() -> Vec<u8> { Vec::new() }
pub fn n_len(a: &str) -> usize { a.len() }
pub fn n_from() -> String { String::from("a") }
pub fn r_both() -> (Month, String) { (Month::from(3), String::from("a")) }
pub fn m_both(x: u8) -> (Month, Vec<u8>) { (Month::new(x), Vec::new()) }
pub fn n_generic<T: Into<u32>>(x: T) -> String { String::from("a") + &x.into().to_string() }
pub fn w_generic<T>(_: T, x: u8) -> Month { Month::from(x) }
pub fn m_handed(x: u8) -> Option<Month> { Some(x).map(Month::from) }
pub fn w_handed<T>(_: T, x: u8) -> Option<Month> { Some(x).map(Month::from) }

// It hands on to one with the same name
pub struct Shelf(Vec<u8>);
impl Shelf { pub fn get(&self, at: usize /* holds: ..=9 */) -> Option<&u8> { self.0.get(at) } }
pub struct Any<T>(Vec<T>);
impl<T> Any<T> { pub fn get(&self, at: usize /* holds: ..=9 */) -> Option<&T> { self.0.get(at) } }
pub fn r_get(one: &Shelf) -> Option<&u8> { one.get(3) }
pub fn w_get<T>(one: &Any<T>) -> Option<&T> { one.get(10) }
pub fn w_again<T>(x: u8 /* holds: 1..=12 */, more: T) -> u8 { if x == 3 { w_again(13, more) } else { x } }

// In macros
macro_rules! month { ($x:expr) => { Month::from($x) }; }
macro_rules! list { () => { Vec::<u8>::new() }; }
#[macro_export] macro_rules! for_others { () => { $crate::Month::new(3) }; ($x:expr) => { $crate::Month::new($x) }; }
pub fn m_macro(x: u8) -> Month { month!(x) }
pub fn w_macro<T>(_: T, x: u8) -> Month { month!(x) }
pub fn n_macro<T>(_: T) -> Vec<u8> { list!() }
pub fn w_exported<T>(_: T) -> Month { for_others!(13) }

// The project has a function that's called like one of the library
pub fn into() {}
pub fn w_into<T>(_: T, x: u8) -> Month { x.into() }

// Generic functions that leave it to others which type it is, and one of those is generic itself
fn w_made<T: From<u8>>(x: u8) -> T { T::from(x) }
fn w_made_twice<T: From<u8>>() -> (T, T) { (w_made::<T>(13), w_made::<T>(14)) }
pub fn w_makes<T>(_: T) -> Month { w_made::<Month>(13) }
pub fn w_makes_two<T>(_: T) -> (Month, Month) { w_made_twice::<Month>() }
pub fn n_makes<T>(_: T) -> u32 { w_made::<u32>(13) }
pub fn m_makes() -> (Month, Month) { w_made_twice::<Month>() }
pub trait Shape { fn area(&self, x: u8) -> u8; fn twice(&self) -> u8 { self.area(4) } }
impl Shape for Month { fn area(&self, x: u8 /* holds: ..=4 */) -> u8 { self.0 ^ x } }
impl Shape for u8 { fn area(&self, x: u8) -> u8 { *self ^ x } }
pub fn n_area() -> u8 { 3u8.area(9) }
pub fn w_twice<T>(_: T) -> u8 { Month(3).twice() }
pub fn n_twice<T>(_: T) -> u8 { 3u8.twice() }

// Code that's there because of the machine
#[cfg(unix)] pub mod here {
    use super::Month as M;
    pub fn w_there<T>(_: T) -> M { M::new(13) }
    pub fn m_there() -> M { M::new(13) }
    pub fn n_there() -> Vec<u8> { Vec::new() }
}
