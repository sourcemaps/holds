// What the compiler gets isn't always what stands here: `#[cfg(..)]` takes inputs away, and macros write them in another order or make the function generic.
#![allow(unexpected_cfgs, unused, async_fn_in_trait)]
pub struct S { v: u8 }
impl S {
    // holds: gives 0..=4
    pub fn r_method(&self, #[cfg(any())] _d: u8, x: u8 /* holds: 0..=4 */, #[cfg(all())] y: u8) -> u8 { x }
    // holds: gives 0..=4
    pub fn m_method(&self, #[cfg(any())] _d: u8, x: u8 /* holds: 0..=4 */, #[cfg(all())] y: u8) -> u8 { y }
}
// holds: gives 0..=4
pub fn w_gone(#[cfg(any())] _d: u8 /* holds: 0..=4 */, b: u8) -> u8 { b }
// holds: x is 0..=4
// holds: gives 0..=4
pub fn r_above(#[cfg(any())] x: u16, #[cfg(all())] x: u8) -> u8 { x as u8 }
pub fn r_calls_above() -> u8 { r_above(3) }
pub fn m_calls_above() -> u8 { r_above(5) }
// holds: gives 0..=4
pub fn w_two(#[cfg(any())] x: u8 /* holds: 0..=4 */, #[cfg(all())] x: u8 /* holds: 0..=9 */, y: u8) -> u8 { x }
// holds: gives 0..=9
pub fn two(#[cfg(any())] x: u8 /* holds: 0..=4 */, #[cfg(all())] x: u8 /* holds: 0..=9 */, y: u8) -> u8 { x }
pub fn r_calls_two() -> u8 { two(9, 0) }
pub fn m_calls_two() -> u8 { two(10, 0) }
// holds: gives 0..=4
pub fn w_only_the_compiler_knows(#[cfg_attr(all(), cfg(any()))] _d: u8, a: u8, x: u8 /* holds: 0..=4 */, y: u8) -> u8 { y }
// holds: gives 0..=4
pub fn m_in_debug(#[cfg(debug_assertions)] _d: u8, #[cfg(not(debug_assertions))] z: u8, x: u8 /* holds: 0..=4 */, y: u8) -> u8 { y }
#[derive(Clone, Copy, PartialEq)] pub enum E { A, B, C }
// holds: gives E::A
pub fn r_kind(#[cfg(any())] _d: E, e: E /* holds: E::A */, f: E) -> E { e }
// holds: gives E::A
pub fn m_kind(#[cfg(any())] _d: E, e: E /* holds: E::A */, f: E) -> E { f }
pub fn m_calls_kind() -> E { r_kind(E::B, E::A) }
pub fn r_calls_kind() -> E { r_kind(E::A, E::B) }
// holds: gives 0..=4
pub async fn m_later(#[cfg(any())] _d: u8, x: u8 /* holds: 0..=4 */, y: u8) -> u8 { y }
pub fn m_calls_later() { drop(m_later(9, 1)); }
pub fn r_calls_later() { drop(m_later(1, 9)); }
pub type Month = u8; // holds: 1..=12
// holds: gives 1..=12
pub fn m_alias(#[cfg(any())] a: Month, b: u8) -> u8 { b }
// holds: gives 1..=12
pub fn r_alias(#[cfg(any())] a: u8, b: Month, c: u8) -> u8 { b }
pub fn m_calls_alias() -> u8 { r_alias(0, 5) }
// holds: gives 0..=4
pub fn r_tuple(#[cfg(any())] _d: u8, p: (u8, u8) /* holds: (0..=4, _) */, y: u8) -> u8 { p.0 }

pub trait Kind { fn tweak(x: u8) -> u8; fn get(&self) -> u8 { 1 } }
pub struct Safe; impl Kind for Safe { fn tweak(x: u8) -> u8 { x } }
pub struct Shelf<T>(T);

macro_rules! swap { ($(#[$m:meta])* pub fn $n:ident($a:ident: u8, $b:ident: u8) -> u8 $c:block) => { $(#[$m])* pub fn $n($b: u8, $a: u8) -> u8 $c }; }
swap! {
    // holds: gives 0..=4
    pub fn m_swapped(a: u8 /* holds: 0..=4 */, b: u8) -> u8 { b }
}
swap! {
    // holds: gives 0..=4
    pub fn r_swapped(a: u8 /* holds: 0..=4 */, b: u8) -> u8 { a }
}
pub fn m_calls_swapped() -> u8 { r_swapped(1, 9) }
pub fn r_calls_swapped() -> u8 { r_swapped(9, 1) }
macro_rules! front { ($(#[$m:meta])* pub fn $n:ident($p:ident: u8) -> u8 $b:block) => { $(#[$m])* pub fn $n(_tag: u8, mut $p: u8) -> u8 $b }; }
front! {
    // holds: gives 1..=5
    pub fn r_front(x: u8 /* holds: 0..=4 */) -> u8 { x += 1; x }
}
front! { pub fn one_line(x: u8 /* holds: 0..=4 */) -> u8 { x } }
pub fn m_calls_front() -> u8 { r_front(0, 50) }
pub fn r_calls_front() -> u8 { r_front(50, 0) + one_line(50, 0) }
// Two different ones have the same name here
macro_rules! same_name { ($(#[$m:meta])* pub fn $n:ident($p:ident: u8) -> u8 $b:block) => { $(#[$m])* pub fn $n(x: u8, $p: u8) -> u8 $b }; }
same_name! {
    // holds: gives 0..=4
    pub fn w_same_name(x: u8 /* holds: 0..=4 */) -> u8 { x }
}
pub fn w_calls_same_name() -> u8 { w_same_name(1, 9) }
macro_rules! half { ($(#[$m:meta])* pub fn $n:ident($p:ident: u8) -> u8 $b:block) => { $(#[$m])* pub fn $n(x: u8) -> u8 { let $p = x * 2; $b } }; }
macro_rules! outer { ($($all:tt)*) => { half! { $($all)* } }; }
outer! {
    // holds: gives 0..=4
    pub fn w_half(x: u8 /* holds: 0..=4 */) -> u8 { x }
}
macro_rules! later { ($(#[$m:meta])* pub async fn $n:ident($a:ident: u8, $b:ident: u8) -> u8 $c:block) => { $(#[$m])* pub async fn $n($b: u8, $a: u8) -> u8 $c }; }
later! {
    // holds: gives 0..=4
    pub async fn w_swapped_later(a: u8 /* holds: 0..=4 */, b: u8) -> u8 { b }
}
pub fn m_calls_swapped_later() { drop(w_swapped_later(1, 9)); }
pub fn r_calls_swapped_later() { drop(w_swapped_later(9, 1)); }

macro_rules! kind { ($(#[$m:meta])* pub fn $n:ident($p:ident: u8) -> u8 $b:block) => { $(#[$m])* pub fn $n<T: Kind>($p: u8) -> u8 { T::tweak($p).wrapping_add($b) } }; }
kind! {
    // holds: gives 0..=10
    // holds: uses nothing
    pub fn o_kind(x: u8 /* holds: 0..=4 */) -> u8 { 1 }
}
macro_rules! with { ($t:ident, $k:ident, $($all:tt)*) => { impl<$t: $k> Shelf<$t> { $($all)* } }; }
with! { T, Kind,
    // holds: gives 0..=4
    // holds: uses nothing
    pub fn o_impl(&self, x: u8 /* holds: 0..=4 */) -> u8 { self.0.get() }
}
macro_rules! number { ($(#[$m:meta])* pub fn $n:ident($p:ident: u8) -> u8 $b:block) => { $(#[$m])* pub fn $n<const K: u8>($p: u8) -> u8 { K } }; }
number! {
    // holds: gives 0..=4
    // holds: uses nothing
    pub fn o_number(x: u8 /* holds: 0..=4 */) -> u8 { x }
}
macro_rules! same { ($($all:tt)*) => { $($all)* }; }
same! {
    // holds: gives 0..=4
    pub fn r_same(x: u8 /* holds: 0..=4 */, (a, b): (u8, u8), y: u8) -> u8 { x }
    impl S {
        // holds: gives 0..=4
        pub fn r_in_impl(&self, x: E /* holds: E::A */, y: u8 /* holds: 0..=4 */) -> u8 { y }
        // holds: gives 0..=4
        pub fn r_borrows<'a>(&'a self, x: &'a u8 /* holds: 0..=4 */) -> u8 { *x }
    }
}
pub fn m_calls_kinds(s: Shelf<Safe>) -> u8 { o_kind::<Safe>(1) + s.o_impl(9) + o_number::<3>(1) }
