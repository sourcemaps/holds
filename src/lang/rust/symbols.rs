//! Names in compiled programs (v0, as the compiler writes them for the linker), taken apart. The text that everybody shows leaves out in which module an `impl` stands, and a list of the library needs that.
//!
//! Up to 1.86, the library itself was made with names of the older kind (`_ZN`), and everything that gets compiled in a project has the new ones.
//! Only the way down to the function is read. What stands beside it, such as the types for a generic one, gets stepped over, and so the longest name takes no longer than it has letters.

use super::library::{close_angle, shown, top_level, without_angles};
use super::units::{CAUGHT, DEBUG, plain_name};

/// Where a name begins in the text, and how deep we are in there: a place may lead back to an earlier one.
struct Reader<'a> {
    text: &'a [u8],
    at: usize,
    /// So many steps down, or back to an earlier place, may still come. Nobody writes longer ones.
    left: u32,
    deep: u32,
    /// How a type is called: by the module of its `impl`, or by its own.
    by_home: bool,
}

/// A type, with its last name alone and with its whole one.
struct Kind {
    sign: &'static str,
    last: String,
    home: String,
}

/// As the list has it: `std::fs::File::open`, `<std::fs::File as Read>::read`, `std::io::Read::read_to_end` for what a trait has itself, `std::env::var::{closure#0}`. The type stands there either in the module of its
/// `impl`, or in its own, so there can be two of them. None: it's no such name.
pub fn names(symbol: &str) -> Option<Vec<String>> {
    if is_older(symbol) {
        return Some(older_names(&shown(symbol)));
    }
    let read = |by_home| Reader::new(symbol, by_home)?.path();
    let (first, other) = (read(false)?, read(true)?);
    Some(if first == other { vec![first] } else { vec![first, other] })
}

/// `_ZN3std2fs4File4open17h0123456789abcdefE`, and not what C++ has. Only the library has such names: everything that gets compiled for a project here has the new ones.
pub fn is_older(symbol: &str) -> bool {
    let hash = symbol.strip_prefix("_ZN").and_then(|one| one.split(".llvm.").next()).and_then(|one| one.strip_suffix('E')).and_then(|one| one.get(one.len().checked_sub(19)?..));
    hash.is_some_and(|one| one.strip_prefix("17h").is_some_and(|one| one.bytes().all(|one| matches!(one, b'0'..=b'9' | b'a'..=b'f'))))
}

/// The same for what people see of an older name: `<std::fs::File as std::io::Read>::read`, `alloc::str::<impl alloc::borrow::ToOwned for str>::to_owned`. Closures have no number there, and the list has no line for one without.
fn older_names(text: &str) -> Vec<String> {
    let last_of = |path: &str| last(&without_angles(path)).to_string();
    if let Some(inside) = text.strip_prefix('<') {
        let close = close_angle(inside);
        let Some(at) = top_level(&inside[..close], " as ") else { return vec![] };
        let behind = inside.get(close + 1..).unwrap_or("");
        return vec![format!("<{} as {}>{}", without_angles(&inside[..at]), last_of(&inside[at + 4..close]), without_angles(behind))];
    }
    let Some((module, inside)) = text.split_once("::<impl ") else { return vec![without_angles(text)] };
    let close = close_angle(inside);
    let (one, behind) = (&inside[..close], without_angles(inside.get(close + 1..).unwrap_or("")));
    let (of, kind) = top_level(one, " for ").map_or((None, one), |at| (Some(last_of(&one[..at])), &one[at + 5..]));
    let called = |kind: String| of.as_ref().map_or_else(|| format!("{kind}{behind}"), |of| format!("<{kind} as {of}>{behind}"));
    vec![called(format!("{module}::{}", last_of(kind))), called(without_angles(kind))]
}

/// The crate in which the function's text stands, and the number that tells it from others with that name.
pub fn crate_of(symbol: &str) -> Option<(&str, u64)> {
    let mut reader = Reader::new(symbol, false)?;
    loop {
        match reader.next()? {
            b'C' => {
                let number = reader.which()?;
                return Some((reader.name()?, number));
            }
            b'N' => _ = reader.next()?,
            b'I' => {}
            b'M' | b'X' => _ = reader.which()?,
            b'Y' => reader.pass()?,
            b'B' => reader.at = reader.back()?,
            _ => return None,
        }
    }
}

fn is_basic(one: u8) -> Option<&'static str> {
    const ALL: [&str; 26] = ["i8", "bool", "char", "f64", "str", "f32", "", "u8", "isize", "usize", "", "i32", "u32", "i128", "u128", "_", "", "", "i16", "u16", "()", "...", "", "i64", "u64", "!"];
    ALL.get(one.checked_sub(b'a')? as usize).copied().filter(|one| !one.is_empty())
}

impl<'a> Reader<'a> {
    fn new(symbol: &'a str, by_home: bool) -> Option<Self> {
        let symbol = symbol.strip_prefix(CAUGHT).unwrap_or(symbol);
        let symbol = plain_name(symbol.strip_prefix(DEBUG).unwrap_or(symbol));
        let text = symbol.strip_prefix(DEBUG).unwrap_or(symbol).strip_prefix("_R")?.as_bytes();
        Some(Reader { text, at: text.iter().take_while(|one| one.is_ascii_digit()).count(), left: 500, deep: 0, by_home })
    }

    fn next(&mut self) -> Option<u8> {
        self.at += 1;
        self.text.get(self.at - 1).copied()
    }

    fn eat(&mut self, one: u8) -> bool {
        let is_it = self.text.get(self.at) == Some(&one);
        self.at += is_it as usize;
        is_it
    }

    fn number(&mut self) -> Option<u64> {
        if self.eat(b'_') {
            return Some(0);
        }
        let mut all = 0_u64;
        loop {
            let digit = match self.next()? {
                b'_' => return all.checked_add(1),
                one @ b'0'..=b'9' => one - b'0',
                one @ b'a'..=b'z' => one - b'a' + 10,
                one @ b'A'..=b'Z' => one - b'A' + 36,
                _ => return None,
            };
            all = all.checked_mul(62)?.checked_add(digit as u64)?;
        }
    }

    fn which(&mut self) -> Option<u64> {
        if self.eat(b's') { self.number()?.checked_add(1) } else { Some(0) }
    }

    fn name(&mut self) -> Option<&'a str> {
        self.eat(b'u');
        let (from, mut size) = (self.at, 0_usize);
        while let Some(one) = self.text.get(self.at).filter(|one| one.is_ascii_digit() && (self.at == from || self.text[from] != b'0')) {
            size = size.checked_mul(10)?.checked_add((one - b'0') as usize)?;
            self.at += 1;
        }
        if self.at == from {
            return None;
        }
        self.eat(b'_');
        let name = self.text.get(self.at..self.at.checked_add(size)?)?;
        self.at += size;
        std::str::from_utf8(name).ok()
    }

    /// The place that this one leads back to. It always lies in front of it.
    fn back(&mut self) -> Option<usize> {
        let here = self.at;
        self.left = self.left.checked_sub(1)?;
        self.number().map(|one| one as usize).filter(|one| *one < here)
    }

    /// Reads what stands at an earlier place, and then goes on here.
    fn there<T>(&mut self, read: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        let to = self.back()?;
        let here = std::mem::replace(&mut self.at, to);
        let found = read(self);
        self.at = here;
        found
    }

    fn path(&mut self) -> Option<String> {
        self.left = self.left.checked_sub(1)?;
        match self.next()? {
            b'C' => {
                self.which()?;
                self.name().map(Into::into)
            }
            b'N' => {
                let sort = self.next()?;
                let above = self.path()?;
                let number = self.which()?;
                let name = self.name()?;
                Some(match sort {
                    b'C' => format!("{above}::{{closure#{number}}}"),
                    b'A'..=b'Z' => format!("{above}::{{{name}#{number}}}"),
                    _ => format!("{above}::{name}"),
                })
            }
            b'I' => {
                let of = self.path()?;
                self.pass_all()?;
                Some(of)
            }
            b'M' => {
                self.which()?;
                let module = self.path()?;
                let one = self.kind()?;
                Some(self.called(&module, &one))
            }
            b'X' => {
                self.which()?;
                let module = self.path()?;
                let one = self.kind()?;
                let called = self.called(&module, &one);
                Some(format!("<{called} as {}>", last(&self.path()?)))
            }
            b'Y' => {
                self.pass()?;
                self.path()
            }
            b'B' => self.there(Self::path),
            _ => None,
        }
    }

    fn called(&self, module: &str, one: &Kind) -> String {
        if self.by_home && !one.home.is_empty() { format!("{}{}", one.sign, one.home) } else { format!("{}{module}::{}", one.sign, one.last) }
    }

    /// A type, and its own name without what it's made with.
    fn kind(&mut self) -> Option<Kind> {
        self.left = self.left.checked_sub(1)?;
        let own = |last: &str| Some(Kind { sign: "", last: last.into(), home: String::new() });
        let here = self.at;
        match self.next()? {
            b'R' => {
                if self.eat(b'L') {
                    self.number()?;
                }
                self.kind().map(|one| Kind { sign: "&", ..one })
            }
            b'B' => self.there(Self::kind),
            b'C' | b'M' | b'X' | b'Y' | b'N' | b'I' => {
                self.at = here;
                let home = self.path()?;
                Some(Kind { sign: "", last: last(&home).into(), home })
            }
            one => {
                self.at = here;
                self.pass()?;
                own(is_basic(one).unwrap_or(match one {
                    b'A' => "[;]",
                    b'S' => "[]",
                    b'T' => "()",
                    b'Q' => "&mut",
                    b'P' => "*const",
                    b'O' => "*mut",
                    b'F' => "fn",
                    _ => "dyn",
                }))
            }
        }
    }

    /// Steps over what stands in a list of types, up to its end.
    fn pass_all(&mut self) -> Option<()> {
        while !self.eat(b'E') {
            if self.eat(b'L') {
                self.number()?;
            } else if self.eat(b'K') {
                self.pass_constant()?;
            } else {
                self.pass()?;
            }
        }
        Some(())
    }

    /// Steps over a type or a path. What leads back to an earlier place is as short as that.
    fn pass(&mut self) -> Option<()> {
        self.deep += 1;
        let is_passed = if self.deep > 1000 { None } else { self.pass_one() };
        self.deep -= 1;
        is_passed
    }

    fn pass_one(&mut self) -> Option<()> {
        let one = self.next()?;
        if is_basic(one).is_some() {
            return Some(());
        }
        match one {
            b'C' => {
                self.which()?;
                self.name()?;
            }
            b'N' => {
                self.next()?;
                self.pass()?;
                self.which()?;
                self.name()?;
            }
            b'M' | b'X' => {
                self.which()?;
                self.pass()?;
                self.pass()?;
                if one == b'X' {
                    self.pass()?;
                }
            }
            b'Y' => {
                self.pass()?;
                self.pass()?;
            }
            b'I' => {
                self.pass()?;
                self.pass_all()?;
            }
            b'B' => _ = self.number()?,
            b'A' => {
                self.pass()?;
                self.pass_constant()?;
            }
            b'S' | b'P' | b'O' => self.pass()?,
            b'T' => self.pass_all()?,
            b'R' | b'Q' => {
                if self.eat(b'L') {
                    self.number()?;
                }
                self.pass()?;
            }
            b'F' => {
                if self.eat(b'G') {
                    self.number()?;
                }
                self.eat(b'U');
                if self.eat(b'K') && !self.eat(b'C') {
                    self.name()?;
                }
                self.pass_all()?;
                self.pass()?;
            }
            b'D' => {
                if self.eat(b'G') {
                    self.number()?;
                }
                while !self.eat(b'E') {
                    self.pass()?;
                    while self.eat(b'p') {
                        self.name()?;
                        if self.eat(b'K') { self.pass_constant()? } else { self.pass()? }
                    }
                }
                if self.eat(b'L') {
                    self.number()?;
                }
            }
            b'W' => {
                self.pass()?;
                self.pass_limits()?;
            }
            _ => return None,
        }
        Some(())
    }

    fn pass_limits(&mut self) -> Option<()> {
        match self.next()? {
            b'R' => {
                self.pass_constant()?;
                self.pass_constant()
            }
            b'O' => {
                while !self.eat(b'E') {
                    self.pass_limits()?;
                }
                Some(())
            }
            b'N' => Some(()),
            _ => None,
        }
    }

    fn pass_constant(&mut self) -> Option<()> {
        match self.next()? {
            b'p' => {}
            b'B' => _ = self.number()?,
            b'R' | b'Q' => {
                if self.eat(b'e') { self.pass_digits()? } else { self.pass_constant()? }
            }
            b'A' | b'T' => {
                while !self.eat(b'E') {
                    self.pass_constant()?;
                }
            }
            b'V' => {
                self.pass()?;
                match self.next()? {
                    b'U' => {}
                    b'T' => {
                        while !self.eat(b'E') {
                            self.pass_constant()?;
                        }
                    }
                    b'S' => {
                        while !self.eat(b'E') {
                            self.which()?;
                            self.name()?;
                            self.pass_constant()?;
                        }
                    }
                    _ => return None,
                }
            }
            one if is_basic(one).is_some() => self.pass_digits()?,
            _ => return None,
        }
        Some(())
    }

    fn pass_digits(&mut self) -> Option<()> {
        self.eat(b'n');
        while self.next()? != b'_' {}
        Some(())
    }
}

fn last(path: &str) -> &str {
    path.trim_end_matches('>').rsplit("::").next().unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::super::units::ASKED_BY_US;
    use super::*;

    fn shown_names(symbol: &str) -> String {
        names(symbol).map_or("none".into(), |one| one.join(" or "))
    }

    /// Out of the files of 1.97.1 and 1.85.0, and out of projects. A type stands there by the module of its `impl`, or by its own.
    #[test]
    fn a_name_says_where_its_impl_stands() {
        for (symbol, wanted) in [
            ("_RNvNtCs9ltgdHTiPiY_3std3env6getenv", "std::env::getenv"),
            ("_RINvNtCs9ltgdHTiPiY_3std3env3varReECs1_3app", "std::env::var"),
            ("_RNvMs1_NtCs9ltgdHTiPiY_3std2fsNtB5_4File4sync", "std::fs::File::sync"),
            ("_RNvXs2_NtCs9ltgdHTiPiY_3std2fsNtB5_4FileNtNtB7_2io4Read4read", "<std::fs::File as Read>::read"),
            ("_RNvXs2_NtCs9ltgdHTiPiY_3std2fsRNtB5_4FileNtNtB7_2io4Read4read", "<&std::fs::File as Read>::read"),
            // The `impl` stands in another module than the type
            ("_RNvXs2_NtNtCs9ltgdHTiPiY_3std2io5stdioNtNtB9_2fs4FileNtB5_10IsTerminal11is_terminal", "<std::io::stdio::File as IsTerminal>::is_terminal or <std::fs::File as IsTerminal>::is_terminal"),
            // What a trait has itself, for some type
            ("_RNvYNtNtCs9ltgdHTiPiY_3std2fs4FileNtNtB6_2io4Read10read_exactCs1_3app", "std::io::Read::read_exact"),
            ("_RNCNvNtCs9ltgdHTiPiY_3std3env6setenvs_0B5_", "std::env::setenv::{closure#1}"),
            ("_ZN3std2fs4File4open17h0123456789abcdefE", "std::fs::File::open"),
            ("_ZN47_$LT$std..fs..File$u20$as$u20$std..io..Read$GT$4read17h0123456789abcdefE", "<std::fs::File as Read>::read"),
            ("_ZN51_$LT$$RF$std..fs..File$u20$as$u20$std..io..Read$GT$4read17h0123456789abcdefE", "<&std::fs::File as Read>::read"),
            ("_ZN3std3sys3one44_$LT$impl$u20$std..process..two..Command$GT$5spawn17h0123456789abcdefE", "std::sys::one::Command::spawn or std::process::two::Command::spawn"),
            ("getenv", "none"),
            ("main", "none"),
        ] {
            assert_eq!(shown_names(symbol), wanted, "{symbol}");
        }
        // What `holds` itself puts in front of a name doesn't change whose it is
        let plain = "_RNvNtCs9ltgdHTiPiY_3std3env6getenv";
        for one in [format!("{CAUGHT}{plain}"), format!("{DEBUG}{plain}"), format!("holds::in app-1 {plain}"), format!("{ASKED_BY_US}{DEBUG}{plain}"), format!("{ASKED_BY_US}{plain}")] {
            assert_eq!(shown_names(&one), "std::env::getenv", "{one}");
            assert_eq!(crate_of(&one).map(|one| one.0), Some("std"), "{one}");
        }
    }

    #[test]
    fn only_rust_has_names_with_a_hash() {
        assert!(is_older("_ZN3std2fs4File4open17h0123456789abcdefE") && is_older("_ZN4core9core_arch4simd5i8x163new17h39266261fa8a884bE.llvm.123"));
        assert!(!["_ZN3std2fs4File4openEv", "_ZN3std2fs4File4open17h0123456789abcdefEv", "_ZNE", "_ZN", "_RNvCs_3std1a", "", "_ZN3std17h0123456789abcdeé1E"].into_iter().any(is_older));
    }

    /// Two crates with the same name have different numbers, also if the name leads back to it.
    #[test]
    fn a_crate_has_a_number() {
        let of = |symbol| crate_of(symbol).unwrap();
        assert_ne!(of("_RNvCs9ltgdHTiPiY_3std1a"), of("_RNvCs9ltgdHTiPiZ_3std1a"));
        // The function belongs to where its text stands, and that's the trait here
        assert_eq!(of("_RNvYNtCs1_3app3OneNtNtCs9ltgdHTiPiY_3std2io4Read10read_exactB4_").0, "std");
        assert_eq!(of("_RNvXCs1_3appNtB2_3OneNtNtCs9ltgdHTiPiY_3std2io4Read4read").0, "app");
    }

    /// Nobody has to have written these by himself. They end, and quickly.
    #[test]
    fn what_is_no_name_ends() {
        let whole = "_RNvXs2_NtNtCs9ltgdHTiPiY_3std2io5stdioNtNtB9_2fs4FileNtB5_10IsTerminal11is_terminal";
        for end in 0..whole.len() {
            _ = (names(&whole[..end]), crate_of(&whole[..end]));
        }
        // It leads to itself, to what comes later, or doubles with each step; the last ones are deep, and have a number that's too large
        let doubles = format!("_RINvC1a1f{}E", (0..60).map(|at| if at == 0 { "Thh".into() } else { format!("TB{}_B{}_", at % 10, at % 10) }).collect::<String>());
        for one in ["_RB_", "_RNvB_1a", "_RNvBz_1a", &doubles, &format!("_RINvC1a1f{}hE", "R".repeat(100_000)), &format!("_R{}", "Nv".repeat(100_000)), "_RNvC99999999999999999999a", "_RNvCszzzzzzzzzzzzzzzzzz_1a1b"] {
            _ = (names(one), crate_of(one));
        }
    }
}
