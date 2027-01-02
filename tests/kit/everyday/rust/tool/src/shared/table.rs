use crate::log;

// holds: uses nothing
pub fn row(n: i32) -> i32 {
    if n > 100 {
        log::note("far down");
    }
    n % 7
}

// holds: uses nothing
// holds: gives -6..=6
pub fn rest(n: i32) -> i32 {
    n % 7
}
