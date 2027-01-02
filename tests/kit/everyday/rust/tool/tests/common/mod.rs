//! Both tests have it, and each only uses a part.
#![allow(dead_code)]

// holds: uses nothing
pub fn start() -> i32 {
    super::begin();
    1
}

// holds: uses nothing
pub fn three() -> i32 {
    3
}
