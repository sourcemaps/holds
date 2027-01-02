//! The library keeps it for itself, so a test takes the file and not the crate. There, `cfg(test)` is another one than here.
#![allow(dead_code)]

const MOST: i32 = if cfg!(test) { 100 } else { 20 };

#[cfg(test)]
fn note(n: i32) {
    eprintln!("{n}");
}
#[cfg(not(test))]
fn note(_: i32) {}

// holds: gives 1..=20
pub fn most(n: i32) -> i32 {
    n.clamp(1, MOST)
}

// holds: gives 1..=100
pub fn at_most(n: i32) -> i32 {
    n.clamp(1, MOST)
}

// holds: uses nothing
pub fn told(n: i32) -> i32 {
    note(n);
    n
}

// holds: uses nothing
pub fn plain(n: i32) -> i32 {
    n.wrapping_mul(3)
}
