//! What somebody has read about single functions of Rust's library: `library.tsv`, one line for each. It goes before what `library.rs` finds out from the compiled code and says by module.
//!
//! The two stay apart: `=` in a column says "as the compiled code shows", and only what's written out is somebody's claim. Where the code shows more than such a claim, the line names what
//! that is (`but`). `no_line_says_less_than_the_code` holds both against the compiled code of the compiler that it runs with.

use super::super::{Calls, Has, Keeps, Outside, Writes};
use crate::core::words::Needs;
use rustc_hash::FxHashMap;
use std::sync::OnceLock;

const LINES: &str = include_str!("library.tsv");

#[derive(Debug, PartialEq)]
pub struct Line {
    pub calls: Option<Calls>,
    pub has: Option<Has>,
    pub writes: Option<Writes>,
    pub keeps: Option<Keeps>,
    pub is_alone: Option<bool>,
    pub needs: Option<Needs>,
    /// What the compiled code shows beyond this line, and `why` says how that fits together: words for needs, functions behind which nobody follows it,
    /// and with a `*` functions of which only their own call by a register is meant. One that ends with `with 1.91 1.92` only says so for these versions.
    pub but: Vec<&'static str>,
    /// Who has read that where, or has decided it.
    pub why: &'static str,
}

pub type Lines = FxHashMap<&'static str, Line>;

impl Line {
    /// What the compiled code shows about a function, and what this line says about it.
    pub fn on(&self, shown: Outside) -> Outside {
        Outside {
            calls: self.calls.unwrap_or(shown.calls),
            has: self.has.unwrap_or(shown.has),
            writes: self.writes.unwrap_or(shown.writes),
            keeps: self.keeps.unwrap_or(shown.keeps),
            is_alone: self.is_alone.unwrap_or(shown.is_alone),
            needs: self.needs.unwrap_or(shown.needs),
            ..shown
        }
    }

    /// For a function that has its body in the project, where no compiled code of the library says anything. `None`: this line leaves something to that code.
    pub fn alone(&self) -> Option<Outside> {
        let is_whole = self.calls.is_some() && self.has.is_some() && self.writes.is_some() && self.keeps.is_some() && self.is_alone.is_some() && self.needs.is_some();
        is_whole.then(|| self.on(Outside { by_types: true, ..Outside::quiet_with_functions() }))
    }
}

/// What a line names in `but`, if that goes for this version, such as `1.91`.
#[cfg(test)]
pub fn in_version(one: &'static str, version: &str) -> Option<&'static str> {
    match one.split_once(" with ") {
        Some((name, versions)) => versions.split(' ').any(|one| one == version).then_some(name),
        None => Some(one),
    }
}

/// The name without what differs from version to version. Since 1.100, `io::Error` is in `core`; up to 1.86, what drops something is called `drop_in_place`, and a type in front of its
/// function has no angles around it. **All types stay in there:** `From<ErrorKind>` makes an error, and `From<IntoInnerError<W>>` hands on one that anybody may have made.
pub fn usual(shown: &str) -> String {
    let name = shown.replace("core::io::error::", "std::io::error::").replace("core::ptr::drop_in_place::<", "core::ptr::drop_glue::<").replace("core::ptr::drop_in_place<", "core::ptr::drop_glue::<");
    match name.strip_prefix('<').and_then(|rest| rest.split_once(">::")) {
        Some((of, function)) if !of.contains(['<', ' ', '&', '[', '(']) => format!("{of}::{function}"),
        _ => name,
    }
}

/// `None`, or "=": that's for the code to say.
fn cell<T>(text: &str, read: impl Fn(&str) -> Option<T>) -> Result<Option<T>, ()> {
    if text == "=" { Ok(None) } else { read(text).map(Some).ok_or(()) }
}

fn line(text: &'static str) -> Result<(&'static str, Line), ()> {
    let parts: Vec<&str> = text.split('\t').collect();
    let [name, calls, has, writes, keeps, is_alone, needs, but, why] = parts[..] else { return Err(()) };
    let line = Line {
        calls: cell(calls, |one| Some(match one { "Always" => Calls::Always, "Now" => Calls::Now, "Nobody" => Calls::Nobody, _ => return None }))?,
        has: cell(has, |one| Some(match one { "Anything" => Has::Anything, "Functions" => Has::Functions, "Inputs" => Has::Inputs, "New" => Has::New, "Empty" => Has::Empty, _ => return None }))?,
        writes: cell(writes, |one| Some(match one { "Anything" => Writes::Anything, "Typed" => Writes::Typed, "Numbers" => Writes::Numbers, "Nothing" => Writes::Nothing, _ => return None }))?,
        keeps: cell(keeps, |one| Some(match one { "Everything" => Keeps::Everything, "Bytes" => Keeps::Bytes, "Nothing" => Keeps::Nothing, _ => return None }))?,
        is_alone: cell(is_alone, |one| Some(match one { "alone" => true, "others" => false, _ => return None }))?,
        needs: cell(needs, |one| if one == "-" { Some(Needs::NOTHING) } else { one.split(' ').map(Needs::word).try_fold(Needs::NOTHING, |all, one| Some(all | one?)) })?,
        but: if but == "-" { Vec::new() } else { but.split("; ").collect() },
        why,
    };
    if name != usual(name) || why.trim().is_empty() { Err(()) } else { Ok((name, line)) }
}

fn read(text: &'static str) -> Lines {
    let mut all = Lines::default();
    for one in text.lines().filter(|one| !one.starts_with('#') && !one.is_empty()) {
        let Ok((name, line)) = line(one) else { panic!("`library.tsv`: nobody understands `{one}`") };
        assert!(all.insert(name, line).is_none(), "`library.tsv` has two lines for `{name}`");
    }
    all
}

pub fn lines() -> &'static Lines {
    static ALL: OnceLock<Lines> = OnceLock::new();
    ALL.get_or_init(|| read(LINES))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_the_same_in_all_versions() {
        for (of, wanted) in [
            ("<std::fs::OpenOptions>::_open", "std::fs::OpenOptions::_open"),
            ("std::fs::OpenOptions::_open", "std::fs::OpenOptions::_open"),
            ("core::ptr::drop_in_place::<std::io::error::Error>", "core::ptr::drop_glue::<std::io::error::Error>"),
            ("core::ptr::drop_in_place<std::io::error::Error>", "core::ptr::drop_glue::<std::io::error::Error>"),
            ("core::ptr::drop_glue::<core::io::error::Error>", "core::ptr::drop_glue::<std::io::error::Error>"),
            // These have to stay apart from each other
            ("<std::io::error::Error as core::convert::From<shop::Mine>>::from", "<std::io::error::Error as core::convert::From<shop::Mine>>::from"),
            ("<alloc::vec::Vec<shop::Mine>>::push", "<alloc::vec::Vec<shop::Mine>>::push"),
            ("core::ptr::drop_glue::<core::result::Result<u32, std::io::error::Error>>", "core::ptr::drop_glue::<core::result::Result<u32, std::io::error::Error>>"),
        ] {
            assert_eq!(usual(of), wanted);
        }
    }

    /// What's true for one version excuses nothing in another one.
    #[test]
    fn a_name_counts_in_its_versions() {
        for (one, version, wanted) in [("a::b", "1.91", Some("a::b")), ("a::b* with 1.91 1.92", "1.92", Some("a::b*")), ("a::b with 1.91 1.92", "1.9", None), ("a::b with 1.91 1.92", "1.97", None), ("a::b with 1.91", "", None)] {
            assert_eq!(in_version(one, version), wanted, "{one} {version}");
        }
    }

    #[test]
    fn a_line_that_nobody_understands_is_none() {
        let good = "a::b\tNobody\t=\tNumbers\tBytes\tothers\tfiles waits\tfolder; a::c\tread there";
        let (name, one) = line(good).unwrap();
        assert_eq!((name, one.calls, one.has, one.is_alone, &*one.but), ("a::b", Some(Calls::Nobody), None, Some(false), &["folder", "a::c"][..]));
        // With a `=` in it, it says nothing about a body that the project has
        assert!(one.alone().is_none());
        for bad in ["a::b\tNobody", "a::b\tnobody\t=\t=\t=\t=\t=\t-\twhy", "a::b\t=\t=\t=\t=\t=\tfile\t-\twhy", "a::b\t=\t=\t=\t=\t=\t=\t-\t ", "<a::B>::c\t=\t=\t=\t=\t=\t=\t-\twhy"] {
            assert!(line(bad).is_err(), "{bad}");
        }
    }
}
