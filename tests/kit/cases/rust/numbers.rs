// holds: gives -2147483647..
pub fn one_more(n: i32) -> i32 { n + 1 } // calm: pub fn one_more(n: i32) -> i32 { if n < 0 { n + 1 } else { n } }
// holds: gives 1
pub fn shifted(n: i32 /* holds: 32..=40 */) -> i32 { 1i32.wrapping_shl(n as u32) } // calm: pub fn shifted(n: i32 /* holds: 32..=40 */) -> i32 { 1i32.wrapping_shl((n > 40) as u32) }
// holds: gives ..=2147483646
pub fn divided(n: i32 /* holds: -1 */) -> i32 { i32::MIN.wrapping_div(n) }
// holds: gives 0..=10
pub fn not_a_number(x: f64) -> i32 { let y = if x < 0.0 { 0.0 } else if x > 10.0 { 10.0 } else { x }; if y >= 0.0 { y as i32 } else { -1 } } // calm: pub fn not_a_number(x: f64) -> i32 { let y = if x < 0.0 { 0.0 } else if x > 10.0 { 10.0 } else { x }; if y >= 0.0 { y as i32 } else { 0 } }
pub fn try_not_a_number(n: i32) -> i32 { not_a_number(if n == 1 { f64::NAN } else { 5.0 }) }
// holds: gives 1
pub fn too_exact(_: i32) -> i32 { let x = 9007199254740992.0f64 + 1.0; (x as i64 == 9007199254740993) as i32 } // calm: pub fn too_exact(_: i32) -> i32 { let x = 9007199254740992.0f64 + 1.0; (x as i64 == 9007199254740992) as i32 }
