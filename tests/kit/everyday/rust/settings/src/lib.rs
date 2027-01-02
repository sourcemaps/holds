//! What these functions do depends on `Cargo.toml`, on `build.rs` and on a file of text.
mod made {
    include!(concat!(env!("OUT_DIR"), "/made.rs"));
}

macro_rules! note {
    ($text:expr) => {
        #[cfg(feature = "loud")]
        eprintln!("{}", $text);
    };
}

const MOST: i32 = if cfg!(feature = "far") { 100 } else { 20 };
const TEXT: &[u8] = include_bytes!("../most.txt");

// holds: uses nothing
pub fn noted(n: i32) -> i32 {
    note!("noted");
    n
}

// holds: uses nothing
pub fn quietly(n: i32) -> i32 {
    #[cfg(not(feature = "loud"))]
    println!("{n}");
    n
}

// holds: gives 1..=10
pub fn cut(n: i32) -> i32 {
    n.clamp(1, MOST)
}

// holds: gives 1..=20
pub fn cut_far(n: i32) -> i32 {
    n.clamp(1, MOST)
}

// holds: uses nothing
pub fn by_the_build(n: i32) -> i32 {
    if cfg!(made) {
        println!("made");
    }
    n
}

// holds: uses nothing
pub fn from_the_build(n: i32) -> i32 {
    made::made(n)
}

// holds: gives 4..=6
pub fn in_the_table(n: usize) -> i32 {
    made::MADE[n % 3]
}

// holds: gives 4..=30
pub fn in_the_table_far(n: usize) -> i32 {
    made::MADE[n % 3]
}

// holds: gives 50..=50
pub fn from_a_text() -> u8 {
    TEXT[0]
}

// holds: gives 49..=49
pub fn from_a_text_wrong() -> u8 {
    TEXT[0]
}

/// Two numbers that are never the same.
pub struct Pair {
    pub a: i32,
    pub b: i32,
}

impl Drop for Pair {
    fn drop(&mut self) {
        if self.a == self.b {
            eprintln!("the same");
        }
    }
}

// holds: uses nothing
pub fn in_a_pair(n: i32) -> i32 {
    let one = Pair { a: n, b: 7 };
    one.a
}
