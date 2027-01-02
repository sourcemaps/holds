// holds: uses nothing
pub fn y_shared() { }
#[cfg(test)] mod tests { use super::*; #[test] fn t() { y_shared() } }
