use std::fmt::{self, Display, Formatter, Write};
use std::panic::{AssertUnwindSafe as A, catch_unwind};
// Each of these only hands on what it hears, or has nothing to do with any `fmt`
pub struct Tiny { left: usize }
impl Write for Tiny {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.left = self.left.checked_sub(text.len()).ok_or(fmt::Error)?;
        Ok(())
    }
}
struct Indented<'a, 'b>(&'a mut Formatter<'b>, bool);
impl Write for Indented<'_, '_> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        if self.1 { self.0.write_str("    ")?; }
        self.0.write_str(text)
    }
}
pub struct Row { all: Vec<u8>, loud: bool, name: Option<String> }
fn last(_: bool, one: fmt::Result) -> fmt::Result { one }
impl Display for Row {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        if self.loud { f.write_str("!")?; }
        write!(Indented(f, self.loud), "{}\n{}", self.all.len(), self.loud)?;
        match &self.name { Some(one) if one.len() > 3 => f.pad(one), Some(one) => Display::fmt(one, f), None => Ok(()) }?;
        for one in &self.all { last(self.loud, write!(f, "{one:>3}"))?; }
        self.all.iter().try_for_each(|one| write!(f, "{one}"))
    }
}
// Something in them has the same number as an error, or might have it. And this `Error` is one of ours
pub struct Error;
fn half(x: u8) -> Result<u8, Error> { if x % 2 == 1 { Err(Error) } else { Ok(x / 2) } }
pub struct Wide(u8);
impl Wide {
    fn many(&self, f: &mut Formatter<'_>) -> Result<usize, fmt::Error> { f.write_str("abc")?; Ok(3) }
    fn is_long(&self, f: &mut Formatter<'_>) -> Result<bool, fmt::Error> { f.write_str("!")?; Ok(self.0 > 9) }
    fn text<'a>(&self, f: &mut Formatter<'_>, text: &'a str) -> Result<&'a str, fmt::Error> { f.write_str("?")?; Ok(text) }
}
impl Display for Wide {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let text = if self.is_long(f)? { self.text(f, "long")? } else { "short" };
        let mut many: Result<usize, fmt::Error> = Ok(7);
        if half(self.0).is_ok() { many = self.many(f); }
        let many = many?;
        write!(f, "{text} {many}")
    }
}
// Somebody else's flags are no news about the `Formatter`
struct Steps { left: u8, is_done: bool }
impl Iterator for Steps { type Item = u8; fn next(&mut self) -> Option<u8> { if self.left == 0 { self.is_done = true; return None; } self.left = self.left.wrapping_sub(1); Some(self.left) } }
pub struct Many(pub u8);
impl fmt::Debug for Many { fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result { f.debug_list().entries(Steps { left: self.0, is_done: false }).finish() } }
// holds: uses nothing
pub fn y_tiny(x: u8) -> bool { write!(Tiny { left: 3 }, "{x}").is_ok() }
// holds: uses nothing
pub fn y_row(x: u8) -> usize { let row = Row { all: vec![x], loud: x > 3, name: None }; catch_unwind(A(|| format!("{row}"))).map_or(0, |one| one.len()) }
// holds: uses nothing
pub fn y_wide(x: u8) -> usize { catch_unwind(A(|| Wide(x).to_string())).map_or(0, |one| one.len()) }
// holds: uses nothing
pub fn y_many(x: u8) -> usize { let text = catch_unwind(|| format!("{:?}", Many(x))); text.map_or(0, |one| one.len()) }
