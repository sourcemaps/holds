#[cfg_attr(all(unix, test), path = "loud.rs")]
mod imp;
// holds: uses nothing
pub fn never_shared() { imp::go() }
