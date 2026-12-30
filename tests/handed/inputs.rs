// How inputs come in, and what's in them that was never set. The names say what's true, as in `own.rs`.
#![allow(unused)]

// 1. Halves of an input without names, because the function takes it apart right away
pub fn r_pair(a: (u8, bool), b: bool) -> u8 /* holds: 0..=100 */ { let (x, y) = a; if b && y { x % 101 } else { 100 } }
pub fn r_maybe(a: Option<u8>, b: bool) -> u32 /* holds: 0..=256 */ { b as u32 + if let Some(v) = a { v as u32 } else { 7 } }
pub fn m_maybe(a: Option<u8>, b: bool) -> u32 /* holds: 0..=255 */ { b as u32 + if let Some(v) = a { v as u32 } else { 7 } }
pub fn r_list(a: Option<&[u8]>, n: usize) -> usize /* holds: 0..=9 */ { match a { Some([_, _, ..]) => 2, Some(v) => v.len(), _ => 9 } }
pub fn m_list(a: Option<&[u8]>, n: usize) -> usize /* holds: 0..=9 */ { match a { Some([_, _, ..]) => n, Some(v) => v.len(), _ => 9 } }
pub fn r_far(a: [u8; 16], n: Option<u8>) -> u32 /* holds: 0..=300 */ { match n { Some(x) => x as u32, None => 300 } }
pub fn r_three(a: (&u8, u8, u8), n: (u8, u32)) -> u32 /* holds: 0..=255 */ { let (x, y) = n; if y > 7 { x as u32 } else { y } }
pub fn m_decimal(a: (u16, u32), n: (f32, u8)) -> u32 /* holds: 0..=9 */ { let (x, y) = n; let (p, q) = a; if q == 1 { p as u32 } else { 9 } }
// Nobody can say what's behind the first one, but where its two halves lie
pub fn r_hidden(mut a: &dyn std::fmt::Display, n: u8) -> u8 /* holds: 1..=12 */ { let held = &mut a; let _ = &held; n % 12 + 1 }
pub fn m_hidden(mut a: &dyn std::fmt::Display, n: u8) -> u8 /* holds: 1..=12 */ { let held = &mut a; let _ = &held; n % 12 }
pub fn r_nested(mut a: std::fmt::Arguments, n: u8) -> u8 /* holds: 1..=12 */ { let held = &mut a; let _ = &held; n % 12 + 1 }

// 2. `Small` leaves a byte unset, and the compiler still hands all of it over as one number
#[derive(Clone, Copy, PartialEq)]
pub enum Kind { Small, Big(u8), Pair { a: u8, b: bool } }
pub fn r_match(a: Kind) -> u32 /* holds: 0..=300 */ { match a { Kind::Small => 300, Kind::Big(n) => n as u32, Kind::Pair { a, b } => if b { a as u32 } else { 0 } } }
pub fn m_match(a: Kind) -> u32 /* holds: 0..=254 */ { match a { Kind::Small => 1, Kind::Big(n) => n as u32, Kind::Pair { a, b } => if b { a as u32 } else { 0 } } }
pub fn r_same(a: Kind, b: Kind) -> u8 /* holds: 0..=1 */ { (a == b) as u8 }
pub fn m_same(a: Kind) -> u8 /* holds: 0..=0 */ { (a == Kind::Big(7)) as u8 }
fn give(n: u8) -> Kind { if n > 9 { Kind::Small } else { Kind::Big(n) } }
pub fn r_given(n: u8) -> u8 /* holds: 0..=9 */ { match give(n) { Kind::Big(n) => n, _ => 0 } }
// Nobody may look at what was never set
pub fn w_unset(n: u8) -> u8 /* holds: 0..=255 */ { let k = give(n); unsafe { *(&k as *const Kind as *const u8).add(1) } }
pub fn w_unset_number(n: u8) -> u32 /* holds: 0..=65535 */ { let k = give(n); unsafe { std::mem::transmute::<Kind, u16>(k) as u32 } }
