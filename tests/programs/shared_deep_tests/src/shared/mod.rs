pub struct S;
// holds: uses nothing
pub fn never_shared() { let _s = S; }
#[cfg(test)] mod tests;
