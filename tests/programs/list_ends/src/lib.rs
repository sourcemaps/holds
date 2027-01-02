use std::ffi::CStr;
pub struct WrapCStr(pub CStr);
pub struct DeepCStr(pub WrapCStr);
// holds: gives 1..=1
pub fn q_non_empty(x: &WrapCStr) -> usize { (!x.0.to_bytes_with_nul().is_empty()) as usize }
// holds: gives 0..=0
pub fn q_last_nul(x: &WrapCStr) -> u8 { *x.0.to_bytes_with_nul().last().unwrap() }
// holds: gives 1..=1
pub fn q_deep(x: &DeepCStr) -> usize { (!x.0.0.to_bytes_with_nul().is_empty()) as usize }
// holds: gives 1..=1
pub fn q_plain(x: &CStr) -> usize { (!x.to_bytes_with_nul().is_empty()) as usize }
