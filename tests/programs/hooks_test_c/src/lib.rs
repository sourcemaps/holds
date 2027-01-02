pub fn ok() -> u8 { unsafe { 1 } }
// holds: uses environment
pub fn y_own() -> bool { std::env::var("X").is_ok() }
