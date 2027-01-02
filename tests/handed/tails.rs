//! Lists with something of their own around them. In front of the list may stand something, and then an address and a number say nothing about a list alone.
use std::{ffi::{CStr, OsStr}, path::Path};
pub struct Tail<T: ?Sized> { pub size: u8, pub rest: T }
pub struct Name([u16]);
pub struct Word(str);
pub struct Two { pub a: (), pub b: Name }
// holds: gives 0..=255
pub fn q_size(x: &Tail<[u8]>) -> u8 { x.size }
// holds: gives 0..=255
pub fn q_boxed(x: Box<Tail<[u16]>>) -> u8 { x.size }
// holds: gives 0..=9
pub fn w_len(x: &Tail<[u8]>) -> usize { x.rest.len() }
// holds: gives 0..=10
pub fn m_first(x: &Name) -> u16 { if x.0.len() == 2 && x.0[0] == 1 && x.0[1] == 2 { 11 } else { 3 } }
// holds: gives 0..=10
pub fn m_two(x: &Two) -> u16 { if x.b.0.len() == 2 && x.b.0[0] == 1 && x.b.0[1] == 2 { 11 } else { 3 } }
// holds: gives 0..=1
pub fn m_text(x: &OsStr) -> usize { x.len() }
// holds: gives 0..=3
pub fn r_path(x: &Path) -> usize { x.as_os_str().len().min(3) }
// Each of them ends with a 0, so there's no empty one
// holds: gives 0..=1
pub fn q_c(x: &CStr) -> usize { (x.to_bytes_with_nul().len() == 0) as usize * 3 }
// Only what's no text gives 9 here
// holds: gives 0..=3
pub fn q_word(x: &Word) -> usize { if x.0.as_bytes().first() == Some(&255) { 9 } else { 3 } }
pub struct Zero([[u8; 0]]);
pub struct Four([[u8; 4]]);
pub struct Flags([bool]);
// holds: gives 0..=1
pub fn m_flags(x: &Flags) -> u8 { x.0.first().map_or(0, |x| *x as u8 * 2) }
// holds: gives 0..=1
pub fn r_flags(x: &Flags) -> u8 { x.0.first().map_or(0, |x| *x as u8) }
// holds: gives 0..=3
pub fn m_zero(x: &Zero) -> usize { x.0.len() }
// holds: gives 0..=254
pub fn m_four(x: &Four) -> u8 { x.0.last().map_or(0, |x| x[3]) }
