// A `Vec` or a `String` goes away before a call. In the library of 1.85 and 1.86, `drop` of a `Vec<u8>` is only another name for a function with the same code.
pub fn days(m: u8 /* holds: 1..=12 */) -> u8 { m }
pub fn r_input(all: Vec<u8>) -> u8 { drop(all); days(3) }
pub fn m_input(all: Vec<u8>) -> u8 { let n = all.len(); drop(all); days(n as u8) }
pub fn r_numbers(all: Vec<u32>) -> u8 { drop(all); days(3) }
pub fn r_text(all: String) -> u8 { drop(all); days(3) }
pub fn m_text(all: String) -> u8 { let n = if all.is_empty() { 0 } else { 3 }; drop(all); days(n) }
pub fn r_own() -> u8 { drop(vec![1u8]); days(3) }
pub fn r_both(all: (Vec<u8>, String)) -> u8 { drop(all); days(3) }
pub fn r_copy(all: &[u8]) -> u8 { let copy = all.to_vec(); drop(copy); days(3) }
