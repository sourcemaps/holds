//! What Rust does without a word in the text: sums that wrap, `?`, `Drop`, operators, macros, default methods, and iterators that wait.
use std::cell::Cell;
use std::ops::Index;

pub fn shelf(number: u8 /* holds: 1..=20 */) -> u8 {
    number
}

// holds: gives 2..=255
pub fn next_ok(x: u8 /* holds: 1..=254 */) -> u8 {
    x + 1
}

// A release build makes 0 out of 255 + 1
// holds: gives 2..=255
pub fn next_wrong(x: u8 /* holds: 1..=255 */) -> u8 {
    x + 1
}

pub fn assert_ok(x: u8) -> u8 {
    assert!((1..=20).contains(&x));
    shelf(x)
}

pub fn debug_assert_wrong(x: u8) -> u8 {
    debug_assert!((1..=20).contains(&x));
    shelf(x)
}

pub fn question_ok(x: u8) -> Option<u8> {
    let before = x.checked_sub(1)?;
    Some(shelf(before % 20 + 1))
}

pub fn question_wrong(x: u8) -> Option<u8> {
    let before = x.checked_sub(1)?;
    Some(shelf(before % 20))
}

struct Empties<'a>(&'a Cell<u8>);

impl Drop for Empties<'_> {
    fn drop(&mut self) {
        self.0.set(0);
    }
}

pub fn drop_ok(x: u8) -> u8 {
    let number = Cell::new(x % 20 + 1);
    let _later = Empties(&number);
    shelf(number.get())
}

pub fn drop_wrong(x: u8) -> u8 {
    let number = Cell::new(x % 20 + 1);
    {
        let _now = Empties(&number);
    }
    shelf(number.get())
}

pub struct Boxes([u8; 4]);

impl Index<u8> for Boxes {
    type Output = u8;
    fn index(&self, at: u8 /* holds: ..=3 */) -> &u8 {
        &self.0[at as usize & 3]
    }
}

pub fn index_ok(x: u8) -> u8 {
    Boxes([1, 2, 3, 4])[x % 4]
}

pub fn index_wrong(x: u8) -> u8 {
    Boxes([1, 2, 3, 4])[x % 5]
}

fn twice<F: Fn(u8) -> u8>(step: F, x: u8) -> u8 {
    step(step(x))
}

pub fn closure_ok(x: u8) -> u8 {
    twice(|y| shelf(y % 20 + 1), x)
}

pub fn closure_wrong(x: u8) -> u8 {
    twice(|y| shelf(y % 21), x)
}

macro_rules! numbered {
    ($name:ident, $number:expr) => {
        pub fn $name() -> u8 {
            shelf($number)
        }
    };
}
numbered!(macro_ok, 5);
numbered!(macro_wrong, 0);

pub trait Room {
    const FIRST: u8;
    fn first(&self) -> u8 {
        shelf(Self::FIRST)
    }
}
pub struct Hall;
pub struct Cellar;
impl Room for Hall {
    const FIRST: u8 = 1;
}
impl Room for Cellar {
    const FIRST: u8 = 0;
}

struct Label(&'static str);

impl std::fmt::Display for Label {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(if std::env::var_os(self.0).is_some() { "set" } else { "empty" })
    }
}

// holds: uses nothing
pub fn display_wrong() -> String {
    Label("SHELF").to_string()
}

// Nobody asks the iterator for anything, so no file is gone
// holds: uses nothing
#[allow(unused_must_use)]
pub fn lazy_ok(paths: &[&str]) {
    paths.iter().map(|path| std::fs::remove_file(path).is_ok());
}

// holds: uses nothing
pub fn lazy_wrong(paths: &[&str]) -> usize {
    paths.iter().map(|path| std::fs::remove_file(path).is_ok()).filter(|gone| *gone).count()
}
