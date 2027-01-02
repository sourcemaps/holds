//! The library of a small tool. `main.rs` has the same files once more, as people do it who have begun with only one of the two.
mod limits;
pub mod shared;

mod log {
    pub const MOST: i32 = 10;
    pub fn note(_: &str) {}
}

pub fn run(n: i32) -> i32 {
    shared::noted(limits::most(n)).wrapping_add(shared::table::row(n))
}

// holds: uses nothing
pub fn run_quietly(n: i32) -> i32 {
    log::note("quietly");
    shared::doubled(n)
}
