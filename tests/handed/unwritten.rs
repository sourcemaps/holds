// Calls that stand nowhere in the text, in code that's generic: only the compiler's own words for it (MIR) show them.
use std::ops::{Add, AddAssign, Deref, Index, IndexMut, Neg, Not};
pub trait Way { const MOST: usize; }
pub struct Ring<T, const CAP: usize, B: Way> { all: [T; CAP], way: std::marker::PhantomData<B> }
impl<T, const CAP: usize, B: Way> Index<usize> for Ring<T, CAP, B> { type Output = T; fn index(&self, at: usize /* holds: 1..=9 */) -> &T { &self.all[at] } }
impl<T, const CAP: usize, B: Way> IndexMut<usize> for Ring<T, CAP, B> { fn index_mut(&mut self, at: usize /* holds: 1..=9 */) -> &mut T { &mut self.all[at] } }
impl<T, const CAP: usize, B: Way> Ring<T, CAP, B> {
    pub fn w_front(&self) -> &T { &self[0] }
    pub fn w_front_mut(&mut self) -> &mut T { &mut self[0] }
    pub fn w_loop(&self, f: fn(&T)) { for i in 0..CAP { f(&self[i]) } }
    pub fn w_closure(&self) -> impl Fn(usize) -> bool + '_ { move |i| std::mem::size_of_val(&self[i]) > 0 }
}
pub struct Sum<T>(pub T, pub u8);
impl<T> Add<u8> for Sum<T> { type Output = Self; fn add(self, by: u8 /* holds: 1..=9 */) -> Self { Sum(self.0, self.1 ^ by) } }
impl<T> AddAssign<u8> for Sum<T> { fn add_assign(&mut self, by: u8 /* holds: 1..=9 */) { self.1 ^= by } }
impl<T> Neg for Sum<T> { type Output = u8; fn neg(self /* holds: Sum(_, 1..=9) */) -> u8 { self.1 } }
impl<T> Not for Sum<T> { type Output = u8; fn not(self /* holds: Sum(_, 1..=9) */) -> u8 { self.1 } }
pub fn w_adds<T>(one: Sum<T>) -> Sum<T> { one + 0 }
pub fn w_adds_to<T>(one: &mut Sum<T>) { *one += 0 }
pub fn w_turns<T>(one: Sum<T>) -> u8 { -one }
pub fn w_nots<T>(one: Sum<T>) -> u8 { !one }
pub struct Low(pub u8);
impl From<u8> for Low { fn from(one: u8 /* holds: 1..=9 */) -> Low { Low(one) } }
pub struct Bad(pub u8);
impl From<u8> for Bad { fn from(one: u8 /* holds: 1..=9 */) -> Bad { Bad(one) } }
pub fn w_into<T>(_: T) -> Low { 0u8.into() }
pub fn w_question<T>(_: T, one: Result<u8, u8>) -> Result<u8, Bad> { Ok(one? ^ 1) }
pub fn w_all<T>(_: T, all: Vec<u8>) -> Vec<Low> { all.into_iter().map(Into::into).collect() }
pub struct Gone(pub u8);
impl Drop for Gone { fn drop(&mut self /* holds: Gone(1..=9) */) {} }
pub fn w_drops<T>(_: T) { let _gone = Gone(0); }
pub fn w_drops_vec<T>(_: T, n: u8) { let _gone = vec![Gone(n)]; }
pub struct Points(pub u8);
impl Deref for Points { type Target = str; fn deref(&self /* holds: Points(1..=9) */) -> &str { "a" } }
pub fn w_points<T>(_: T) -> usize { Points(0).len() }
pub struct Steps(pub u8);
impl Iterator for Steps { type Item = u8; fn next(&mut self /* holds: Steps(1..=9) */) -> Option<u8> { None } }
pub fn w_for<T>(_: T) { for _ in Steps(0) {} }
pub struct Same(pub u8);
impl PartialEq<u8> for Same { fn eq(&self, other: &u8 /* holds: 1..=9 */) -> bool { self.0 == *other } }
impl PartialOrd<u8> for Same { fn partial_cmp(&self, other: &u8 /* holds: 1..=9 */) -> Option<std::cmp::Ordering> { self.0.partial_cmp(other) } }
pub fn w_same<T>(_: T) -> bool { Same(1) == 0 }
pub fn w_less<T>(_: T) -> bool { Same(1) < 0 }
pub trait Named { fn at(&self) -> &Ring<u8, 4, Few>; fn w_default(&self) -> u8 { self.at()[0] } }
pub struct Few; impl Way for Few { const MOST: usize = 1; }
pub struct Text(pub u8);
impl std::fmt::Display for Text { fn fmt(&self /* holds: Text(1..=9) */, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("a") } }
pub fn w_shows<T>(_: T) -> String { format!("{}", Text(0)) }
pub fn w_shown<T>(_: T) -> String { Text(0).to_string() }
pub fn m_plain(one: &Ring<u8, 4, Few>) -> u8 { one[0] }
pub fn r_plain(one: &Ring<u8, 4, Few>) -> u8 { one[1] }
