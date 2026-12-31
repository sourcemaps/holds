//! What stands where in a file of Rust: functions and their inputs, constants, macros, and the lines with `holds:`. What a name means, which type
//! something has and what's really there come from the compiler (`copy.rs`). Only where it leaves something out, the text has to do.

use super::super::{Loose, On, Trouble};
use crate::core::form::Text;
use crate::core::lines::{self, Pattern, Said};
use crate::core::words::Needs;
use super::rounds::{NO_KIND, OF_TRAIT};
use std::collections::BTreeSet;
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Is {
    Word,
    /// A number, a text, a letter or a lifetime.
    Value,
    Sign,
    Comment,
}

#[derive(Clone, Copy, Debug)]
pub struct Token {
    pub is: Is,
    pub line: u32,
    pub from: usize,
    pub to: usize,
}

/// Everything but spaces.
pub fn tokens(text: &str) -> Vec<Token> {
    let bytes = text.as_bytes();
    // Some editors put a mark in front of the first word
    let (mut found, mut at, mut line) = (vec![], if text.starts_with('\u{feff}') { 3 } else { 0 }, 1);
    let is_name = |one: u8| one.is_ascii_alphanumeric() || one == b'_' || one >= 0x80;
    let word_end = |from: usize| bytes[from..].iter().position(|one| !is_name(*one)).map_or(bytes.len(), |more| from + more);
    while at < bytes.len() {
        let from = at;
        let rest = &text[at..];
        let is = match bytes[at] {
            one if one.is_ascii_whitespace() => {
                line += (one == b'\n') as u32;
                at += 1;
                continue;
            }
            b'/' if rest.starts_with("//") => {
                at = rest.find('\n').map_or(bytes.len(), |more| at + more);
                Is::Comment
            }
            b'/' if rest.starts_with("/*") => {
                let mut depth = 0;
                while at < bytes.len() {
                    let (opens, closes) = (bytes[at..].starts_with(b"/*"), bytes[at..].starts_with(b"*/"));
                    depth += opens as i32 - closes as i32;
                    at += 1 + (opens || closes) as usize;
                    if depth == 0 {
                        break;
                    }
                }
                Is::Comment
            }
            b'"' => {
                at = text_end(bytes, at);
                Is::Value
            }
            b'\'' => {
                at = quote_end(text, at, word_end);
                Is::Value
            }
            one if is_name(one) => {
                at = word_end(at);
                let marks = bytes[at..].iter().take_while(|one| **one == b'#').count();
                if matches!(&text[from..at], "r" | "br" | "cr") && bytes.get(at + marks) == Some(&b'"') {
                    let end = format!("\"{}", "#".repeat(marks));
                    at += marks + 1;
                    at = text[at..].find(&end).map_or(bytes.len(), |more| at + more + end.len());
                    Is::Value
                } else if matches!(&text[from..at], "b" | "c") && bytes.get(at) == Some(&b'"') {
                    at = text_end(bytes, at);
                    Is::Value
                } else if &text[from..at] == "b" && bytes.get(at) == Some(&b'\'') {
                    at = quote_end(text, at, word_end);
                    Is::Value
                } else if &text[from..at] == "r" && marks == 1 {
                    at = word_end(at + 1);
                    Is::Word
                } else if one.is_ascii_digit() {
                    if bytes.get(at) == Some(&b'.') && bytes.get(at + 1).is_some_and(u8::is_ascii_digit) {
                        at = word_end(at + 1);
                    }
                    Is::Value
                } else {
                    Is::Word
                }
            }
            _ => {
                let is_pair = ["->", "=>", "::"].iter().any(|one| rest.starts_with(one));
                at += if is_pair { 2 } else { rest.chars().next().map_or(1, char::len_utf8) };
                Is::Sign
            }
        };
        at = at.min(bytes.len());
        found.push(Token { is, line, from, to: at });
        line += text[from..at].matches('\n').count() as u32;
    }
    found
}

fn quote_end(text: &str, at: usize, word_end: impl Fn(usize) -> usize) -> usize {
    let bytes = text.as_bytes();
    let one = text[at + 1..].chars().next().map_or(0, char::len_utf8);
    if bytes.get(at + 1) != Some(&b'\\') && bytes.get(at + 1 + one) != Some(&b'\'') {
        return word_end(at + 1); // a lifetime
    }
    let from = at + 1 + if bytes[at + 1] == b'\\' { 2 } else { one };
    bytes[from.min(bytes.len())..].iter().position(|one| *one == b'\'').map_or(bytes.len(), |more| from + more + 1)
}

fn text_end(bytes: &[u8], from: usize) -> usize {
    let mut at = from + 1;
    while at < bytes.len() && bytes[at] != b'"' {
        at += 1 + (bytes[at] == b'\\') as usize;
    }
    at + 1
}

/// From this token to that one, and the second one doesn't belong to it.
pub type Part = (usize, usize);

/// The text without its comments.
#[derive(Clone, Copy)]
pub struct Code<'a> {
    text: &'a str,
    all: &'a [Token],
}

impl<'a> Code<'a> {
    pub fn token(self, at: usize) -> Token {
        let line = self.all.last().map_or(1, |one| one.line);
        self.all.get(at).copied().unwrap_or(Token { is: Is::Sign, line, from: self.text.len(), to: self.text.len() })
    }

    pub fn word(self, at: usize) -> &'a str {
        let one = self.token(at);
        &self.text[one.from..one.to]
    }

    fn is_name(self, at: usize) -> bool {
        self.token(at).is == Is::Word
    }

    /// Behind this token, or behind the bracket that closes the one here.
    fn next(self, from: usize, end: usize) -> usize {
        let mut depth = 0;
        for at in from..end {
            depth += matches!(self.word(at), "(" | "[" | "{") as i32 - matches!(self.word(at), ")" | "]" | "}") as i32;
            if depth <= 0 {
                return at + 1;
            }
        }
        end
    }

    /// The same in a type, where `<` is a bracket, too.
    pub fn next_in_type(self, from: usize, end: usize) -> usize {
        if self.word(from) != "<" {
            return self.next(from, end);
        }
        let mut at = from + 1;
        while at < end && self.word(at) != ">" {
            at = self.next_in_type(at, end);
        }
        (at + 1).min(end)
    }

    /// The first of these words that stands in no brackets, or where the brackets around it all close, or the end.
    fn find(self, at: usize, end: usize, what: &[&str]) -> usize {
        self.find_with((at, end), what, false)
    }

    pub fn find_in_type(self, part: Part, what: &[&str]) -> usize {
        self.find_with(part, what, true)
    }

    fn find_with(self, (mut at, end): Part, what: &[&str], in_type: bool) -> usize {
        while at < end && !what.contains(&self.word(at)) && !self.closes(at) {
            at = if in_type { self.next_in_type(at, end) } else { self.next(at, end) };
        }
        at.min(end)
    }

    fn closes(self, at: usize) -> bool {
        matches!(self.word(at), ")" | "]" | "}")
    }

    /// Behind the item or the statement that begins here.
    fn behind(self, mut at: usize, end: usize) -> usize {
        while at < end {
            let is_block = self.word(at) == "{";
            if matches!(self.word(at), ";" | ",") {
                return at + 1;
            }
            if self.closes(at) {
                return at;
            }
            at = self.next(at, end);
            if is_block && !matches!(self.word(at), "else" | "." | "?" | ";" | "," | "=") {
                return at;
            }
        }
        end
    }

    /// How it stands there, in one line and without comments.
    pub fn plain(self, (from, to): Part) -> String {
        let mut out = String::new();
        for at in from..to {
            let is_near = at > from && self.token(at - 1).to == self.token(at).from;
            out += if at == from || is_near { "" } else { " " };
            out += self.word(at);
        }
        out
    }
}

/// Can a macro around this function bring this name along by itself, and not only take it from the function? `reads`: all files of the crate.
pub fn may_write(name: &str, read: &Read, of: &Function, reads: &[Arc<Read>]) -> bool {
    let code = read.code();
    let mut todo: Vec<&str> = read.uses_of((0, read.code.len())).filter(|one| of.macros_at.contains(&code.token(one.0).line)).map(|one| one.1).collect();
    let mut seen = FxHashSet::default();
    while let Some(one) = todo.pop() {
        if !seen.insert(one) {
            continue;
        }
        let mut all = reads.iter().flat_map(|read| read.macros.iter().filter(|item| item.name == one).map(move |item| (read, item.part))).peekable();
        if all.peek().is_none() && !OF_STD.contains(&one) {
            return true;
        }
        for (read, (from, to)) in all {
            let code = read.code();
            let is_from_outside = |at: usize| code.word(at - 1) == "$";
            if (from + 1..to).any(|at| bare(code.word(at)) == name && !is_from_outside(at) || code.uses_macro(at) && is_from_outside(at)) {
                return true;
            }
            todo.extend((from + 1..to).filter(|at| code.uses_macro(*at)).map(|at| code.word(at)));
        }
    }
    false
}

/// A name without the marks for one that would be a keyword otherwise.
pub fn bare(name: &str) -> &str {
    name.trim_start_matches("r#")
}

fn in_part(part: Part, at: usize) -> bool {
    (part.0..part.1).contains(&at)
}

#[derive(Clone, PartialEq, Debug)]
pub struct Line {
    pub line: u32,
    pub on: On,
    pub what: String,
    /// `month`, `self.sold`, `name.len()`. Nothing for an answer.
    pub value: String,
    /// Or why nobody can check it.
    pub pattern: Result<Pattern, Text>,
}

#[derive(Clone, Default, Debug)]
pub struct Input {
    /// Empty if it's no plain name.
    pub name: String,
    /// `&mut Self` for `&mut self`. Otherwise its type stands in `ty`.
    pub receiver: Option<String>,
    pub ty: Part,
    pub from: usize,
    /// The token of its name.
    at: usize,
    /// What stands in `#[cfg(..)]` in front of it.
    when: Vec<Part>,
    /// Some `#[cfg_attr(.., cfg(..))]`: only the compiler can tell whether it's there.
    is_odd: bool,
}

/// `impl<'a> Trait for Type`
#[derive(Clone, Copy, Debug)]
pub struct Impl {
    pub ty: Part,
    pub of: Option<Part>,
    /// Only lifetimes. If there's more, its functions are generic.
    pub lifetimes: Part,
    pub bounds: Part,
}

#[derive(Clone, Default, Debug)]
pub struct Function {
    /// `Shelf::later`
    pub name: String,
    /// The word behind `fn`, as it stands there.
    pub short: String,
    /// Linker symbol names from `#[export_name = ".."]` (including `unsafe(..)` and `cfg_attr(..)`).
    pub export_names: Vec<String>,
    pub first: u32,
    /// The line where its body begins.
    pub head: u32,
    pub last: u32,
    pub is_generic: bool,
    pub is_const: bool,
    pub is_async: bool,
    pub is_unsafe: bool,
    pub in_trait: bool,
    pub has_body: bool,
    /// It stands in the body of another one.
    pub is_nested: bool,
    /// A macro or an attribute gets this text, and may write something else.
    pub is_input: bool,
    /// It has `#[deprecated]` already.
    pub is_marked: When,
    pub gives: bool,
    pub answer: Part,
    pub inputs: Vec<Input>,
    pub lifetimes: Part,
    pub bounds: Part,
    pub own: Option<Impl>,
    /// The line of the first attribute in front of it, or of its first word, which can be `pub`.
    pub top: u32,
    /// The lines of `make! {` and `#[make]` around it. For the compiler, it begins in one of these if that macro writes its `fn` anew.
    pub macros_at: Vec<u32>,
    /// Bytes: where that stands, and the end of it all, or of the `impl` around it.
    pub begin: usize,
    pub behind: usize,
    pub uses: Option<(u32, Needs)>,
    pub lines: Vec<Line>,
    /// Tokens: `fn`, `(`, behind `)`, `{`, and behind `}`.
    from: usize,
    open: usize,
    closed: usize,
    body: usize,
    end: usize,
}

impl Function {
    /// The token of its `fn`.
    pub fn at(&self) -> usize {
        self.from
    }
}

/// `type Month = u8; // holds: 1..=12`
#[derive(Clone, Debug)]
pub struct Alias {
    pub name: String,
    pub begin: usize,
    pub is_marked: When,
    pub ty: Part,
    pub pattern: Option<(u32, Pattern)>,
    has_params: bool,
}

/// A constant or a macro.
#[derive(Clone, Debug)]
pub struct Item {
    pub name: String,
    pub first: u32,
    pub last: u32,
    /// Everything of it.
    pub part: Part,
    /// Of a constant: its type, and what it begins with.
    pub ty: Part,
    pub value: Part,
    /// It may be another one for each type, and this is why.
    pub open: Option<&'static str>,
    /// A macro or an attribute gets this text, and may write something else.
    pub is_input: bool,
}

#[derive(Clone, Default)]
pub struct Read {
    pub file: Text,
    pub text: String,
    code: Vec<Token>,
    pub functions: Vec<Function>,
    pub aliases: Vec<Alias>,
    pub values: Vec<Item>,
    pub macros: Vec<Item>,
    imports: Vec<Part>,
    /// Every `mod`, `impl` and `trait` with a body, by its name.
    areas: Vec<(String, Part)>,
    /// The token of each `trait`, its name, and its body.
    traits: Vec<(usize, String, Part)>,
    /// `mod shelf;`, what stands in `#[path = ".."]` above it, and its token.
    pub modules: Vec<(String, Option<String>, usize)>,
    conditions: Vec<Condition>,
    /// Lines with `#[derive(..)]` and what it's about, and which traits of the library it writes.
    derives: Vec<(u32, u32, Vec<String>)>,
    /// The lines of attributes that may write something else than what they get.
    changed: Vec<u32>,
    /// Words such as `debug_assert`: something may be another one there in a debug build.
    debug: Vec<usize>,
    pub troubles: Vec<Trouble>,
    pub loose: Vec<Loose>,
}

/// Macros of the library that write no functions.
const OF_STD: [&str; 40] = [
    "assert", "assert_eq", "assert_ne", "cfg", "column", "compile_error", "concat", "dbg", "debug_assert", "debug_assert_eq", "debug_assert_ne", "env", "eprint", "eprintln", "file", "format",
    "format_args", "include_bytes", "include_str", "line", "matches", "module_path", "option_env", "panic", "print", "println", "stringify", "thread_local", "todo", "try", "unimplemented",
    "unreachable", "vec", "write", "writeln", "ready", "pin", "join", "addr_of", "addr_of_mut",
];

/// Does an attribute stand there? In `#[cfg_attr(unix, deprecated)]`, only if `unix` is so.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum When {
    #[default]
    Never,
    If(Part),
    Always,
}

/// Attributes that leave everything as it is.
const KEEPS: [&str; 25] = [
    "allow", "warn", "deny", "forbid", "expect", "doc", "cfg", "derive", "deprecated", "must_use", "inline", "cold", "track_caller", "repr", "non_exhaustive", "used", "no_mangle", "export_name",
    "link_section", "path", "macro_use", "macro_export", "rustfmt", "test", "feature",
];

/// Something that not every build has: what stands behind `#[cfg(..)]`, and tests.
#[derive(Clone)]
struct Condition {
    part: Part,
    /// What stands in the brackets of `cfg(..)`. Nothing for `#[test]`.
    said: Option<Part>,
    /// Behind an `else` in `cfg_if!`: it's there if that's not so.
    is_else: bool,
}

/// Is this set for `cfg(..)`? It gets `test`, `unix` or `feature="std"`.
pub type IsSet<'a> = &'a (dyn Fn(&str) -> bool + Sync);

/// Where somebody uses a macro. `names`: all that stand in there and around it. A function that the macro writes has some of them in its path.
#[derive(Debug)]
pub struct MacroUse<'a> {
    pub name: &'a str,
    pub line: u32,
    pub names: BTreeSet<&'a str>,
}

/// What an iterator does only when somebody asks for the next one, and what asks for that.
const LAZY: [&str; 20] = [
    "chain", "cloned", "copied", "enumerate", "filter", "filter_map", "flat_map", "flatten", "fuse", "inspect", "map", "map_while", "peekable", "rev", "scan", "skip", "skip_while", "step_by", "take",
    "take_while",
];
const EAGER: [&str; 24] = [
    "all", "any", "collect", "count", "find", "find_map", "fold", "for_each", "last", "max", "max_by", "max_by_key", "min", "min_by", "min_by_key", "partition", "position", "product", "reduce",
    "sum", "try_fold", "try_for_each", "unzip", "eq",
];

const NO_BODY: &str = "it stands at a function without a body, and nobody checks it there. Put it on those that have one";
pub const ONLY_TESTS: &str = "only tests have it";

#[derive(Clone, Default)]
struct Scope {
    /// `Shelf` in `impl Shelf`, or the function around it.
    name: Option<String>,
    own: Option<Impl>,
    /// Behind the `impl`, in bytes.
    behind: Option<usize>,
    is_generic: bool,
    /// What stands between the first angles: `T: Copy, U`.
    kinds: Part,
    in_trait: bool,
    is_nested: bool,
    /// The lines of the attributes of everything around it.
    marks: Vec<u32>,
    /// See `Item`.
    is_input: bool,
}

pub fn read(file: &str, text: &str) -> Read {
    let all = tokens(text);
    let code: Vec<Token> = all.iter().copied().filter(|one| one.is != Is::Comment).collect();
    let mut found = Read { file: file.into(), text: text.into(), ..Read::default() };
    found.items(Code { text, all: &code }, 0, code.len(), &Scope::default());
    let (tokens, mut around, mut next) = (Code { text, all: &code }, vec![], 0);
    for one in &mut found.functions {
        for at in next..one.from {
            around.extend(tokens.uses_macro(at).then(|| (at, tokens.next(at + 2, code.len()))));
        }
        next = next.max(one.from);
        around.retain(|part| part.1 > one.from);
        one.macros_at.extend(around.iter().map(|part| tokens.token(part.0).line));
    }
    let is_debug = |at: &usize| ["debug_assert", "debug_assert_eq", "debug_assert_ne", "debug_assertions"].contains(&&text[code[*at].from..code[*at].to]);
    found.debug = (0..code.len()).filter(is_debug).collect();
    found.code = code;
    if lines::may_be_in(text) {
        found.comments(&all);
    }
    // `mod a { fn f() {} } mod b { fn f() {} }` in one line: what's around them tells them apart
    let mut count: FxHashMap<(u32, &str), usize> = FxHashMap::default();
    found.functions.iter().for_each(|one| *count.entry((one.first, &one.name)).or_default() += 1);
    let twice: Vec<bool> = found.functions.iter().map(|one| count[&(one.first, &*one.name)] > 1).collect();
    for (one, _) in std::iter::zip(&mut found.functions, twice).filter(|one| one.1) {
        let around = found.areas.iter().filter(|area| in_part(area.1, one.from)).map(|area| &*area.0);
        one.name = around.chain([bare(&one.short)]).collect::<Vec<_>>().join("::");
    }
    // Nobody would ask about these: there's no code, and whoever gets called has a function of its own
    for one in found.functions.iter_mut().filter(|one| !one.has_body) {
        let uses = one.uses.take().map(|(line, needs)| (line, format!("uses {}", if needs == Needs::NOTHING { "nothing".into() } else { needs.words().collect::<Vec<_>>().join(", ") })));
        for (line, what) in one.lines.drain(..).map(|one| (one.line, one.what)).chain(uses) {
            found.loose.push(Loose { file: file.into(), line, name: Some(one.name.clone()), what, why: NO_BODY.into() });
        }
    }
    found
}

/// None of these stands in this text, apart from comments and strings.
pub fn has_no_word(text: &str, words: &[&str]) -> bool {
    tokens(text).iter().all(|one| one.is != Is::Word || !words.contains(&bare(&text[one.from..one.to])))
}

/// What the compiled program may have more than once: what macros get, or everything if an attribute writes something.
pub fn repeated(text: &str) -> Vec<Part> {
    let all = tokens(text).into_iter().filter(|one| one.is != Is::Comment).collect::<Vec<_>>();
    let code = Code { text, all: &all };
    let is_odd = |at: usize| {
        let name = at + 2 + (code.word(at + 1) == "!") as usize;
        code.word(at) == "#" && code.word(name - 1) == "[" && !KEEPS.contains(&code.word(if code.word(name) == "unsafe" { name + 2 } else { name }))
    };
    if (0..all.len()).any(is_odd) {
        return vec![(0, text.len())];
    }
    (0..all.len()).filter(|at| code.uses_macro(*at)).map(|at| (all[at].from, all[code.next(at + 2, all.len()) - 1].to)).collect()
}

/// All other names of these that some `use .. as ..;` has made.
pub fn other_names<'a>(reads: impl IntoIterator<Item = &'a Arc<Read>>, names: &FxHashSet<String>) -> FxHashMap<String, Vec<String>> {
    let all: Vec<(&str, &str)> = reads.into_iter().flat_map(|one| one.renames()).filter(|one| one.0 != one.1 && one.1 != "_").collect();
    let mut found: FxHashMap<String, Vec<String>> = FxHashMap::default();
    for name in names {
        let (mut seen, mut todo) = (FxHashSet::from_iter([&**name]), vec![&**name]);
        while let Some(old) = todo.pop() {
            todo.extend(all.iter().filter(|one| one.0 == old && seen.insert(one.1)).map(|one| one.1));
        }
        seen.into_iter().filter(|one| !names.contains(*one)).for_each(|one| found.entry(one.into()).or_default().push(name.clone()));
    }
    found.values_mut().for_each(|one| one.sort());
    found
}

impl Read {
    /// `days` and `other` for each `use shelf::days as other;`.
    fn renames(&self) -> impl Iterator<Item = (&str, &str)> {
        let code = self.code();
        self.imports.iter().flat_map(|one| one.0..one.1).filter(move |at| code.word(*at) == "as" && *at > 0).map(move |at| (bare(code.word(at - 1)), bare(code.word(at + 1))))
    }

    pub fn code(&self) -> Code<'_> {
        Code { text: &self.text, all: &self.code }
    }

    /// Why the build leaves out what stands here. Nothing if it's there.
    pub fn why_left_out(&self, at: usize, is_set: IsSet<'_>) -> Option<Text> {
        self.conditions.iter().filter(|one| in_part(one.part, at)).find_map(|one| self.fails(one, is_set))
    }

    /// Has `#[derive(..)]` made this one, on a type in this file, and the compiler itself has written it? `derive(serde::Serialize)` is somebody's own code.
    pub fn is_derived(&self, line: u32, shown: &str) -> bool {
        let of = shown.split(" as ").nth(1).and_then(|one| one.split(['<', '>']).next()?.rsplit("::").next()).unwrap_or("");
        self.derives.iter().any(|(from, to, names)| (*from..=*to).contains(&line) && names.iter().any(|one| one == of))
    }

    /// Is the only `static` in this line one that stays as it is? Not a `static mut`, nor one that some macro gets, because that can add the `mut`.
    pub fn is_fixed_static(&self, line: u32) -> bool {
        let code = self.code();
        let mut all = (0..self.code.len()).filter(|at| code.word(*at) == "static" && code.token(*at).line == line);
        let (Some(at), None) = (all.next(), all.next()) else { return false };
        !matches!(code.word(at + 1), "mut" | "ref") && self.values.iter().any(|one| one.part.0 == at && !one.is_input)
    }

    /// All parts that the build leaves out, from line to line, and why.
    pub fn left_out(&self, is_set: IsSet<'_>) -> Vec<(u32, u32, Text)> {
        let line = |at: usize| self.code().token(at).line;
        self.conditions.iter().filter_map(|one| Some((line(one.part.0), line(one.part.1.max(1) - 1), self.fails(one, is_set)?))).collect()
    }

    /// Every name in the parts that the build leaves out.
    pub fn names_left_out(&self, is_set: IsSet<'_>) -> Vec<&str> {
        self.conditions.iter().filter(|one| self.fails(one, is_set).is_some()).flat_map(|one| self.names_in(one.part)).collect()
    }

    pub fn names_in(&self, part: Part) -> impl Iterator<Item = &str> {
        (part.0..part.1.min(self.code.len())).filter(|at| self.code().is_name(*at)).map(|at| bare(self.code().word(at)))
    }

    /// Everything that can hand its kinds on to what it names, with its own names: generic functions, those of traits, and types.
    pub fn hands_on(&self) -> Vec<(Vec<&str>, Part)> {
        let code = self.code();
        let functions = self.functions.iter().filter(|one| one.is_generic || one.in_trait).map(|one| (one.name.split("::").map(bare).collect(), (one.from, one.end)));
        let types = (0..self.code.len()).filter(|at| matches!(code.word(*at), "struct" | "enum" | "union" | "type") && code.is_name(at + 1)).map(|at| {
            let mut end = at + 1;
            while end < self.code.len() && code.word(end) != ";" && code.word(end - 1) != "}" {
                end = code.next(end, self.code.len());
            }
            (vec![bare(code.word(at + 1))], (at + 1, end))
        });
        // `use shelf::sum as total;`, and what a macro writes
        let names = (0..self.code.len()).filter(|at| code.word(*at) == "as" && code.is_name(at + 1)).filter_map(|at| Some((vec![bare(code.word(at + 1))], *self.imports.iter().find(|one| in_part(**one, at))?)));
        let macros = self.macros.iter().map(|one| (vec![&*one.name], one.part));
        functions.chain(types).chain(names).chain(macros).collect()
    }

    /// Every name in the file.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.names_in((0, self.code.len()))
    }

    pub fn is_so(&self, when: When, is_set: IsSet<'_>) -> bool {
        match when {
            When::Never => false,
            When::If(said) => self.code().is_so(said, is_set) == Some(true),
            When::Always => true,
        }
    }

    fn fails(&self, one: &Condition, is_set: IsSet<'_>) -> Option<Text> {
        let Some(said) = one.said else { return (!is_set("test")).then(|| ONLY_TESTS.into()) };
        let is_so = self.code().is_so(said, is_set).map(|is_so| is_so != one.is_else);
        let text = self.code().plain(said);
        match is_so {
            Some(true) => None,
            _ if !one.is_else && (text == "test" || text.starts_with("all(test,")) => Some(ONLY_TESTS.into()),
            _ => Some(format!("`#[cfg({})]` {} it out", if one.is_else { format!("not({text})") } else { text }, if is_so.is_none() { "may leave" } else { "leaves" }).into()),
        }
    }

    /// Has the build this input? Nothing if only the compiler can tell.
    pub fn is_kept(&self, one: &Input, is_set: IsSet<'_>) -> Option<bool> {
        let all: Vec<_> = one.when.iter().map(|said| self.code().is_so(*said, is_set)).collect();
        if all.contains(&Some(false)) { Some(false) } else { (!one.is_odd && !all.contains(&None)).then_some(true) }
    }

    pub fn why_gone(&self, one: &Input) -> Text {
        format!("`#[cfg({})]` leaves it out", one.when.iter().map(|said| self.code().plain(*said)).collect::<Vec<_>>().join(", ")).into()
    }

    /// Does the compiler get the inputs of this function just as they stand here?
    pub fn has_all_inputs(&self, one: &Function) -> bool {
        !one.is_input && one.inputs.iter().all(|one| one.when.is_empty() && !one.is_odd)
    }

    pub fn line_of(&self, one: &Input) -> u32 {
        self.code().token(one.at).line
    }

    /// Does this line, or everything that the macros in it write, stand in this crate as it is? Otherwise, the compiler gives all of that the same line.
    pub fn is_plain_line(&self, one: &Function, line: u32, macros: &FxHashSet<&str>) -> bool {
        !one.macros_at.contains(&line) || !self.changed.contains(&line) && self.uses_of((0, self.code.len())).filter(|one| self.code().token(one.0).line == line).all(|one| macros.contains(one.1))
    }

    /// A debug build may do something else than a release.
    pub fn has_debug(&self, is_set: IsSet<'_>) -> bool {
        self.debug.iter().any(|at| self.why_left_out(*at, is_set).is_none())
    }

    fn items(&mut self, code: Code<'_>, mut at: usize, end: usize, scope: &Scope) {
        let (mut begin, mut top, mut is_marked, mut derives, mut path, mut exports, mut conditions, mut marks) = (at, None, When::Never, None::<(u32, Vec<String>)>, None, vec![], vec![], scope.marks.clone());
        // Behind the last use of a macro that writes something else from what it gets, and whether an attribute may do that
        let (mut in_macro, mut is_input) = (0, scope.is_input);
        while at < end {
            let (word, next) = (code.word(at), code.word(at + 1));
            let line = code.token(at).line;
            if word == "#" && (next == "[" || next == "!" && code.word(at + 2) == "[") {
                let is_inner = next == "!";
                let close = code.next(at + 1 + is_inner as usize, end);
                let said: String = (at + 2 + is_inner as usize..close - 1).map(|one| code.word(one)).collect();
                let is_test = ["test", "bench"].contains(&said.split('(').next().unwrap_or("").rsplit("::").next().unwrap_or(""));
                if is_test || said.starts_with("cfg(") {
                    let mut from = close;
                    while code.word(from) == "#" && !is_inner {
                        from = code.next(from + 1, end);
                    }
                    // `cfg_if! { if #[cfg(unix)] { .. } else { .. } }`
                    let is_if = at > 0 && code.word(at - 1) == "if";
                    let behind = if is_inner { end } else if is_if { code.next(from, end) } else { code.behind(from, end) };
                    let said = (!is_test).then_some((at + 4 + is_inner as usize, close - 2));
                    if is_if {
                        self.conditions.push(Condition { part: (behind, if code.word(behind) == "else" { code.behind(behind, end) } else { behind }), said, is_else: true });
                    } else {
                        conditions.push(self.conditions.len());
                    }
                    self.conditions.push(Condition { part: (close, behind), said, is_else: false });
                }
                if said.starts_with("deprecated") {
                    is_marked = When::Always;
                } else if said.starts_with("cfg_attr(") {
                    let comma = code.find(at + 4 + is_inner as usize, close, &[","]);
                    if (comma..close).any(|at| code.word(at) == "deprecated" && [",", "("].contains(&code.word(at - 1))) {
                        is_marked = When::If((at + 4 + is_inner as usize, comma));
                    }
                }
                path = path.or(said.strip_prefix("path=").map(|one| one.trim_matches('"').to_string()));
                exports.extend((at..close).filter(|at| code.word(*at) == "export_name" && code.word(at + 1) == "=").map(|at| code.texts((at + 2, close))));
                if said.starts_with("derive(") || said.starts_with("cfg_attr(") && said.contains("derive(") {
                    derives.get_or_insert((line, vec![])).1.extend(code.derived((at, close)));
                }
                top = top.or((!is_inner).then_some(line));
                marks.push(line);
                let is_odd = !KEEPS.contains(&said.trim_start_matches("unsafe(").split(|one: char| !one.is_alphanumeric() && one != '_').next().unwrap_or(""));
                is_input |= is_odd;
                self.changed.extend(is_odd.then_some(line));
                (at, begin) = (close, close);
                continue;
            }
            let is_named = code.is_name(at) && code.is_name(at + 1);
            if code.uses_macro(at) && !["thread_local", "cfg_if"].contains(&word) {
                in_macro = in_macro.max(code.next(at + 2, end));
            }
            let is_here = is_input || at < in_macro;
            let item = |behind: usize| Item { name: bare(next).into(), first: line, last: code.token(behind - 1).line, part: (at, behind), ty: (0, 0), value: (0, 0), open: None, is_input: is_here };
            let behind = match word {
                "pub" | "unsafe" | "async" | "extern" | "default" | "safe" => 0,
                "(" if at > 0 && code.word(at - 1) == "pub" => {
                    at = code.next(at, end);
                    continue;
                }
                _ if at > begin && code.token(at).is == Is::Value => 0, // extern "C"
                "use" => {
                    let behind = (code.find(at, end, &[";"]) + 1).min(end);
                    self.imports.push((at, behind));
                    behind
                }
                "macro_rules" if next == "!" => {
                    let behind = code.next(at + 3, end);
                    self.macros.push(Item { name: bare(code.word(at + 2)).into(), ..item(behind) });
                    for from in (at + 3..behind).filter(|at| code.word(*at) == "derive" && code.word(at + 1) == "(") {
                        let close = code.next(from + 1, behind);
                        self.derives.push((code.token(from).line, code.token(code.find(from, behind, &["struct", "enum", "union"])).line, code.derived((from, close))));
                    }
                    behind
                }
                "fn" if is_named => self.function(code, (begin, at, end), &Scope { marks: std::mem::take(&mut marks), is_input: is_here, ..scope.clone() }, top, is_marked, std::mem::take(&mut exports)),
                "mod" | "trait" | "impl" if is_named || word == "impl" => {
                    let open = code.find_in_type((at, end), &["{", ";"]);
                    let behind = code.next(open, end);
                    if word == "mod" && code.word(open) == ";" {
                        self.modules.push((bare(next).into(), path.take(), at));
                    }
                    if code.word(open) == "{" {
                        let name = if word == "impl" { code.last_name((at + 1, code.find_in_type((at, open), &["where"]))) } else { Some(bare(next).into()) };
                        self.areas.extend(name.map(|name| (name, (open, behind))));
                        self.traits.extend((word == "trait").then(|| (at, bare(next).into(), (open, behind))));
                        let inner = self.scope(code, (at, open), code.token(behind - 1).to, Scope { marks: std::mem::take(&mut marks), is_input: is_here, ..Scope::default() });
                        self.items(code, open + 1, behind - 1, &inner);
                    }
                    behind
                }
                "type" if is_named => {
                    let semi = code.find(at, end, &[";"]);
                    let equals = code.find_in_type((at, semi), &["="]);
                    if scope.own.is_none() && !scope.in_trait && equals < semi {
                        let has_params = code.word(at + 2) == "<";
                        self.aliases.push(Alias { name: bare(next).into(), begin: code.token(begin).from, is_marked, ty: (equals + 1, semi), pattern: None, has_params });
                    }
                    (semi + 1).min(end)
                }
                "struct" | "enum" | "union" if is_named && ["{", "(", "<", ";", "where"].contains(&code.word(at + 2)) => {
                    self.derives.extend(derives.take().map(|(from, names)| (from, line, names)));
                    code.next(code.find_in_type((at, end), &["{", ";"]), end)
                }
                "const" | "static" => {
                    // `static ref` is what `lazy_static!` calls it
                    let name = at + 1 + (is_named && matches!(next, "mut" | "ref")) as usize;
                    let semi = code.find(at, end, &[";"]);
                    let equals = code.find_in_type((at, semi), &["="]);
                    if code.word(name + 1) != ":" || equals >= semi {
                        at += 1; // `const fn`, `*const u8`, `const { .. }`, `static || ..`
                        continue;
                    }
                    let short = bare(code.word(name)).to_string();
                    // A macro could name `T` as well
                    let is_kind = |at: usize| code.uses_macro(at) || code.word(at) == "Self" || (scope.kinds.0..scope.kinds.1).any(|one| code.is_name(one) && bare(code.word(one)) == bare(code.word(at)));
                    let open = (name + 2..semi).any(is_kind).then_some(if scope.in_trait { OF_TRAIT } else { NO_KIND }).filter(|_| scope.in_trait || scope.is_generic);
                    self.values.push(Item { name: short.clone(), ty: (name + 2, equals), value: (equals + 1, semi), open, ..item(semi) });
                    self.items(code, equals + 1, semi, &Scope { name: Some(short), is_nested: true, is_input: is_here, ..Scope::default() });
                    semi + 1
                }
                _ => at + 1,
            };
            if behind == 0 {
                at += 1;
                continue;
            }
            at = behind.max(at + 1);
            for one in conditions.drain(..) {
                let end = &mut self.conditions[one].part.1; // that of an item is known now
                *end = at.max(*end);
            }
            exports.clear();
            marks.clone_from(&scope.marks);
            is_input = scope.is_input;
            (begin, top, is_marked, derives, path) = (at, None, When::Never, None, None);
        }
    }

    /// What it means to stand in this `mod`, `trait` or `impl`. `behind`: where that ends, in bytes.
    fn scope(&self, code: Code<'_>, (from, open): Part, behind: usize, mut scope: Scope) -> Scope {
        let what = code.word(from);
        if what == "mod" {
            return scope;
        }
        let angle = from + if what == "impl" { 1 } else { 2 };
        let head = if code.word(angle) == "<" { code.next_in_type(angle, open) } else { angle };
        scope.is_generic = (angle + 1..head).any(|at| code.is_name(at));
        scope.kinds = (angle + 1, head);
        if what == "trait" {
            return Scope { name: Some(bare(code.word(from + 1)).into()), in_trait: true, ..scope };
        }
        let end = code.find_in_type((head, open), &["where"]);
        let bounds = if end < open { (end + 1, open) } else { (0, 0) };
        let middle = code.find_in_type((head, end), &["for"]);
        let (ty, of) = if middle < end { ((middle + 1, end), Some((head, middle))) } else { ((head, end), None) };
        scope.name = code.last_name(ty);
        scope.own = Some(Impl { ty, of, lifetimes: if head > angle { (angle + 1, head - 1) } else { (0, 0) }, bounds });
        scope.behind = Some(behind);
        scope
    }

    /// Behind the function whose `fn` stands at `from`.
    fn function(&mut self, code: Code<'_>, (begin, from, end): (usize, usize, usize), scope: &Scope, top: Option<u32>, is_marked: When, export_names: Vec<String>) -> usize {
        let short = code.word(from + 1);
        let angle = from + 2;
        let open = if code.word(angle) == "<" { code.next_in_type(angle, end) } else { angle };
        let closed = code.next(open, end);
        let body = code.find_in_type((closed, end), &["{", ";"]);
        let has_body = code.word(body) == "{";
        let close = code.next(body, end);
        let mut inputs = vec![];
        let mut at = open + 1;
        while at + 1 < closed {
            let comma = code.find_in_type((at, closed - 1), &[","]);
            inputs.push(input(code, at, comma));
            at = comma + 1;
        }
        let has_kinds = (angle + 1..open).any(|at| code.is_name(at)) || (open..closed).any(|at| code.word(at) == "impl");
        let gives = code.word(closed) == "->";
        let name = scope.name.iter().map(String::as_str).chain([bare(short)]).collect::<Vec<_>>().join("::");
        let where_at = code.find_in_type((closed, body), &["where"]);
        self.functions.push(Function {
            name,
            short: short.into(),
            export_names,
            first: code.token(from).line,
            head: code.token(body).line,
            last: code.token(close.max(1) - 1).line,
            is_generic: scope.is_generic || has_kinds,
            is_const: (begin..from).any(|at| code.word(at) == "const"),
            is_async: (begin..from).any(|at| code.word(at) == "async"),
            is_unsafe: (begin..from).any(|at| code.word(at) == "unsafe"),
            in_trait: scope.in_trait,
            has_body,
            is_nested: scope.is_nested,
            is_input: scope.is_input,
            is_marked,
            gives,
            answer: if gives { (closed + 1, where_at) } else { (0, 0) },
            inputs,
            lifetimes: if open > angle { (angle + 1, open - 1) } else { (0, 0) },
            bounds: if where_at < body { (where_at + 1, body) } else { (0, 0) },
            own: scope.own,
            macros_at: scope.marks.clone(),
            top: top.unwrap_or(code.token(begin).line),
            begin: code.token(begin).from,
            behind: scope.behind.unwrap_or(code.token(close.max(1) - 1).to),
            from,
            open,
            closed,
            body,
            end: close,
            ..Function::default()
        });
        if has_body {
            // It can't use what the one around it is generic about
            self.items(code, body + 1, close - 1, &Scope { name: Some(bare(short).into()), is_nested: true, marks: scope.marks.clone(), is_input: scope.is_input, ..Scope::default() });
        }
        close
    }

    // --- comments

    fn comments(&mut self, all: &[Token]) {
        let (text, tokens) = (std::mem::take(&mut self.text), std::mem::take(&mut self.code));
        let code = Code { text: &text, all: &tokens };
        for (at, one) in all.iter().enumerate().filter(|one| one.1.is == Is::Comment) {
            for found in lines::in_comment(&text[one.from..one.to]) {
                let line = one.line + found.down as u32;
                let (what, is_note) = match self.line(code, &all[at..], line, found.said, found.is_hidden) {
                    Ok(true) => continue,
                    Ok(false) => (format!("nothing gets checked here, because this is only a comment for people: `{}`", found.said.lines().next().unwrap_or("")), true),
                    Err(why) => (format!("the line with `holds:` {why}"), false),
                };
                self.troubles.push(Trouble { file: self.file.clone(), line, what, is_note });
            }
        }
        (self.text, self.code) = (text, tokens);
    }

    /// Puts it where it belongs. `false`: it's none of our lines. `all`: the comment and what's behind it.
    fn line(&mut self, code: Code<'_>, all: &[Token], line: u32, said: &str, is_hidden: bool) -> Result<bool, String> {
        let here = all[0];
        let next = code.all.partition_point(|one| one.from < here.from);
        let stands_alone = code.text[..here.from].rsplit('\n').next().is_none_or(|one| one.trim().is_empty());
        let too_deep = "stands in a longer comment, and isn't read there. Give it a comment of its own";
        // `type Month = u8; // holds: ..`
        let is_beside = |one: &Alias| code.token(one.ty.1).line == here.line && [one.ty.1, one.ty.1 + 1].contains(&next);
        if let Some(at) = self.aliases.iter().position(is_beside) {
            if !lines::is_meant(said, None, true) {
                return Ok(false);
            }
            if is_hidden {
                return Err(too_deep.into());
            }
            if self.aliases[at].has_params {
                return Err("stands on a generic type alias, which isn't read here".into());
            }
            let pattern = lines::pattern(said)?;
            return match self.aliases[at].pattern.replace((line, pattern)) {
                None => Ok(true),
                Some(_) => Err("is the second line on the same type alias".into()),
            };
        }
        // In the head of a function, or above one
        let behind = self.functions.partition_point(|one| one.from < next);
        let inside = behind.checked_sub(1).filter(|one| next <= self.functions[*one].body);
        let below = Some(behind).filter(|one| self.functions.get(*one).is_some_and(|one| code.leads_to(next, one.from)));
        let owner = inside.or(below);
        let names: Vec<&str> = owner.iter().flat_map(|one| &self.functions[*one].inputs).map(|one| &*one.name).collect();
        if !lines::is_meant(said, owner.map(|_| &names[..]), inside.is_some()) {
            return Ok(false);
        }
        if is_hidden {
            return Err(too_deep.into());
        }
        let Some(owner) = owner else { return Err(format!("belongs to nothing: `{said}`")) };
        let one = &mut self.functions[owner];
        let (on, value, pattern) = if inside.is_some() {
            if one.gives && (one.closed..=one.closed + 1).contains(&next) {
                return Err("stands in front of the answer type. Put it behind the type".into());
            } else if next > one.closed {
                (On::Answer, String::new(), lines::pattern(said)?)
            } else if next == one.closed {
                return Err("stands behind all inputs. Put it behind the one that it's about".into());
            } else if matches!(code.word(next.max(1) - 1), "(" | ",") {
                return Err("stands in front of an input. Put it behind the input".into());
            } else if stands_alone && here.line > code.token(one.open).line {
                return Err("stands on a line of its own between the inputs. Put it behind the input".into());
            } else {
                let at = one.inputs.iter().rposition(|input| input.from < next).ok_or("stands in front of the inputs. Put it behind the input")?;
                (On::Input(at), one.inputs[at].name.clone(), lines::pattern(said)?)
            }
        } else {
            if !stands_alone {
                return Err("stands behind something else, so nobody can tell whether it's about the function below".into());
            }
            let until = code.token(one.from).from;
            if all.windows(2).take_while(|two| two[0].from < until).any(|two| code.text[two[0].to..two[1].from].matches('\n').count() > 1) {
                return Err("has an empty line below it, so nobody can tell whether it's about the function".into());
            }
            match lines::above(said)? {
                Said::Uses(_) if one.uses.is_some() => return Err("is the second one with `uses` here".into()),
                Said::Uses(needs) => {
                    one.uses = Some((line, needs));
                    return Ok(true);
                }
                Said::Gives(pattern) => (On::Answer, String::new(), pattern),
                Said::Is(value, pattern) => {
                    let name = value.trim_start_matches('*').split('.').next().unwrap_or("");
                    let at = one.inputs.iter().position(|one| one.name == name).ok_or(format!("is about `{name}`, and that's none of the inputs"))?;
                    (On::Input(at), value, pattern)
                }
                Said::OnlyWhen(what) => {
                    one.lines.push(Line { line, on: On::Input(usize::MAX), what: format!("only {what}"), value: String::new(), pattern: Err("`only when` isn't read here".into()) });
                    return Ok(true);
                }
            }
        };
        if on == On::Answer && !one.gives {
            return Err("says what the function gives, and it gives nothing".into());
        }
        let what = if on == On::Answer { format!("gives {pattern}") } else { format!("{value} is {pattern}") };
        one.lines.push(Line { line, on, what, value, pattern: Ok(pattern) });
        Ok(true)
    }

    // --- names

    /// The innermost function that this token stands in.
    pub fn around(&self, at: usize) -> Option<&Function> {
        self.functions[..self.functions.partition_point(|one| one.from <= at)].iter().rev().find(|one| at < one.end)
    }

    /// Where these names stand in the code, apart from imports, fields, modules, macros, and the places where they get their meaning.
    fn mentions<'a>(&'a self, part: Part, names: &'a FxHashSet<String>) -> impl Iterator<Item = (usize, &'a str)> {
        let code = self.code();
        (part.0..part.1).filter(move |&at| code.is_name(at)).map(move |at| (at, bare(code.word(at)))).filter(move |(at, word)| {
            let (before, next) = (if *at > 0 { code.word(at - 1) } else { "" }, code.word(at + 1));
            let is_field = before == "." && !["(", "::"].contains(&next);
            let is_module = next == "::" && code.word(at + 2) != "<";
            let is_macro = code.uses_macro(*at) || before == "!" && code.word(at.saturating_sub(2)) == "macro_rules";
            names.contains(*word) && !super::copy::WORDS.contains(&code.word(*at)) && !["fn", "$"].contains(&before) && !is_field && !is_module && !is_macro && !self.is_import(*at)
        })
    }

    /// Is one of these named in this part?
    pub fn has_one_of(&self, part: Part, names: &FxHashSet<String>) -> bool {
        !names.is_empty() && self.mentions(part, names).next().is_some()
    }

    /// Each place that names one of these, and its line.
    pub fn naming<'a>(&'a self, names: &'a FxHashSet<String>) -> impl Iterator<Item = (&'a str, u32)> {
        let code = self.code();
        (0..self.code.len()).filter(move |at| names.contains(bare(code.word(*at))) && !super::copy::WORDS.contains(&code.word(*at)) && (!self.is_import(*at) || code.word(at + 1) == "as")).map(move |at| (bare(code.word(at)), code.token(at).line))
    }

    /// Does this function name one of them?
    pub fn mentions_in(&self, one: &Function, names: &FxHashSet<String>) -> bool {
        self.has_one_of((one.body, one.end), names)
    }

    /// Every place where somebody uses one of these macros, or any other one outside of a function, but not in the text of another macro.
    pub fn uses_of_macros(&self, own: &FxHashSet<&str>, is_set: IsSet<'_>) -> Vec<MacroUse<'_>> {
        let code = self.code();
        let counts = |(at, name): &(usize, &str)| (own.contains(name) || self.around(*at).is_none()) && self.why_left_out(*at, is_set).is_none();
        let of = |(at, name): (usize, _)| {
            let inside = (at + 2..code.next(at + 2, self.code.len())).filter(|at| code.is_name(*at)).map(|at| bare(code.word(at)));
            let around = self.areas.iter().filter(|one| in_part(one.1, at)).map(|one| &*one.0).chain(self.around(at).map(|one| bare(&one.short)));
            let folders = self.file.strip_suffix(".rs").unwrap_or(&self.file).split('/');
            MacroUse { name, line: code.token(at).line, names: inside.chain(around).chain(folders).collect() }
        };
        self.uses_of((0, self.code.len())).filter(counts).map(of).collect()
    }

    /// Whether each `impl` of this trait for this type is a generic one, as far as they stand here. `$name` can be both of them.
    pub fn impls_of(&self, of: &str, ty: &str) -> Vec<bool> {
        let (code, end) = (self.code(), self.code.len());
        let one = |at: usize| {
            let head = if code.word(at + 1) == "<" { code.next_in_type(at + 1, end) } else { at + 1 };
            let open = code.find_in_type((head, end), &["{", ";"]);
            let has = |name: &str| (head..open).any(|at| code.word(at) == "$" || bare(code.word(at)) == name);
            let is_generic = (at + 2..head).any(|at| code.is_name(at) || code.word(at) == "$");
            (has(of) && has(ty)).then_some(is_generic)
        };
        (0..end).filter(|at| code.word(*at) == "impl").filter_map(one).collect()
    }

    /// Can what this function of a trait does depend on the type that has it? Only if its text, or a macro in there, says something about that.
    pub fn depends_on_type(&self, one: &Function) -> bool {
        let code = self.code();
        let has_kinds = self.trait_of(one).is_none_or(|one| code.word(one.0 + 2) == "<");
        has_kinds
            || (one.from..one.end).any(|at| matches!(code.word(at), "Self" | "impl") || at >= one.body && code.word(at) == "self" || code.is_name(at) && self.is_kind(one, code.word(at)))
            || self.uses_of((one.from, one.end)).any(|one| !OF_STD.contains(&one.1))
    }

    fn trait_of(&self, one: &Function) -> Option<&(usize, String, Part)> {
        self.traits.iter().rev().find(|all| in_part(all.2, one.from))
    }

    /// Is this what the text of the function names in this line? If nothing there names it, a macro may have written it, and then it can be.
    pub fn may_name(&self, one: &Function, name: &str, line: u32) -> bool {
        let first = self.code.partition_point(|one| one.line < line);
        let mut all = (first..self.code.len()).take_while(|at| self.code[*at].line == line).filter(|at| bare(self.code().word(*at)) == name).peekable();
        all.peek().is_none() || all.any(|at| (one.from..one.end).contains(&at) && self.around(at).is_none_or(|other| other.from == one.from))
    }

    /// Can a type of somebody else's project have the trait of this function? Not if nobody can name it there, or one that it asks for. `reads`: all files.
    /// What a generic `impl` gives to other types makes no difference to having it.
    pub fn is_for_others(&self, one: &Function, reads: &[&Read]) -> bool {
        let Some(own) = self.trait_of(one) else { return true };
        let (code, is_generic) = (self.code(), |name: &str| reads.iter().any(|one| one.has_generic_impl(name)));
        if is_generic(&own.1) {
            return true;
        }
        let colon = code.find_in_type((own.0 + 2, own.2.0), &[":", "where"]);
        let mut from = colon + 1;
        let mut is_sealed = !self.is_public(own.0);
        while code.word(colon) == ":" && !is_sealed && from < own.2.0 {
            let plus = code.find_in_type((from, own.2.0), &["+", "where"]);
            let name = code.last_name((from, plus)).unwrap_or_default();
            let all: Vec<_> = reads.iter().flat_map(|read| read.traits.iter().filter(|one| one.1 == name).map(move |one| (read, one))).collect();
            let is_hidden = |(read, one): (&&Read, &(usize, String, Part))| !read.is_public(one.0) || read.private_area(one.0).is_some_and(|area| !reads.iter().any(|one| one.exports(&[&name, area])));
            is_sealed = matches!(all[..], [one] if is_hidden(one)) && !is_generic(&name);
            from = if code.word(plus) == "+" { plus + 1 } else { own.2.0 };
        }
        !is_sealed
    }

    /// Does `pub` stand in front of this `trait`? With `pub(crate)`, others can't name it.
    fn is_public(&self, at: usize) -> bool {
        let code = self.code();
        let mut before = at;
        while before > 0 && matches!(code.word(before - 1), "unsafe" | "auto") {
            before -= 1;
        }
        // Who knows what stands in front of `$vis trait`
        before > 0 && !matches!(code.word(before - 1), ")" | "}" | ";" | "{" | "]")
    }

    /// The innermost `mod` without a `pub` in this file that this token stands in.
    fn private_area(&self, at: usize) -> Option<&str> {
        let code = self.code();
        let is_private = |open: usize| open > 1 && code.word(open - 2) == "mod" && (open == 2 || code.word(open - 3) != "pub");
        self.areas.iter().rev().find(|one| in_part(one.1, at) && is_private(one.1.0)).map(|one| &*one.0)
    }

    /// Does some `pub use` in here have one of these, or everything?
    fn exports(&self, names: &[&str]) -> bool {
        let code = self.code();
        let has = |part: Part| (part.0..part.1).any(|at| code.word(at) == "*" || names.contains(&bare(code.word(at))));
        self.imports.iter().any(|one| one.0 > 0 && code.word(one.0 - 1) == "pub" && has(*one)) || self.macros.iter().any(|one| (one.part.0..one.part.1).any(|at| code.word(at) == "use") && has(one.part))
    }

    /// `impl<T> Shape for T`, or something like that in a macro.
    fn has_generic_impl(&self, of: &str) -> bool {
        let (code, end) = (self.code(), self.code.len());
        (0..end).filter(|at| code.word(*at) == "impl" && code.word(at + 1) == "<").any(|at| {
            let head = code.next_in_type(at + 1, end);
            let open = code.find_in_type((head, end), &["{", ";"]);
            (at + 2..head).any(|at| code.is_name(at) || code.word(at) == "$") && (head..code.find_in_type((head, open), &["for"])).any(|at| code.word(at) == "$" || bare(code.word(at)) == of)
        })
    }

    /// The macro that this token stands in the text of.
    pub fn macro_at(&self, at: usize) -> Option<&str> {
        self.macros.iter().find(|one| in_part(one.part, at)).map(|one| &*one.name)
    }

    /// From the name of a macro to its end, or from one of its patterns to the end of what that one writes.
    pub fn rest_of_macro(&self, at: usize) -> Part {
        let (code, end) = (self.code(), self.code.len());
        (at, if code.is_name(at) { code.next(at + 1, end) } else { code.find(at, end, &[";"]) })
    }

    /// The calls of these in the text of macros: the token, the name, and the macro.
    pub fn in_macros<'a>(&'a self, names: &'a FxHashSet<String>) -> impl Iterator<Item = (usize, &'a str, &'a str)> {
        self.mentions((0, self.code.len()), names).filter(|one| self.code().calls(one.0)).filter_map(move |(at, name)| Some((at, name, self.macro_at(at)?)))
    }

    /// Where somebody uses a macro, but not in the text of another one.
    pub fn uses_of(&self, (from, to): Part) -> impl Iterator<Item = (usize, &str)> {
        let code = self.code();
        (from..to).filter(move |at| code.uses_macro(*at) && self.macro_at(*at).is_none()).map(move |at| (at, code.word(at)))
    }

    /// Every macro that's used outside of functions: its name, the macro whose text that is, and the line.
    pub fn uses_outside(&self) -> impl Iterator<Item = (&str, Option<&str>, u32)> {
        let code = self.code();
        let all = (0..self.code.len()).filter(move |at| code.uses_macro(*at) && code.word(*at) != "macro_rules" && self.around(*at).is_none());
        all.map(move |at| (bare(code.word(at)), self.macro_at(at), code.token(at).line))
    }

    /// The names of all macros, and their first and last lines.
    pub fn lines_of_macros(&self) -> impl Iterator<Item = (&str, u32, u32)> {
        self.macros.iter().map(|one| (&*one.name, self.code().token(one.part.0).line, self.code().token(one.part.1 - 1).line))
    }

    /// What the text of a macro is generic about: `T` in `fn first<T: Copy>(..)`. If the name comes from whoever uses the macro, that's `$`.
    pub fn kinds_in_macros(&self) -> impl Iterator<Item = &str> {
        let code = self.code();
        let begins = move |at: usize| code.word(at) == "<" && (code.word(at.wrapping_sub(1)) == "impl" || (2..4).any(|back| matches!(code.word(at.wrapping_sub(back)), "fn" | "trait")));
        self.macros.iter().flat_map(|one| one.part.0..one.part.1).filter(move |at| begins(*at)).flat_map(move |from| {
            let end = code.next_in_type(from, self.code.len());
            let all = std::iter::successors(Some(from + 1), move |at| Some(code.next_in_type(*at, end))).take_while(move |at| *at < end);
            all.filter(move |at| ["<", ",", "const", ")"].contains(&code.word(at - 1)) && (code.is_name(*at) || code.word(*at) == "$")).map(move |at| code.word(at))
        })
    }

    /// The lines where this function uses this macro, or any at all if it's one inside of another one.
    pub fn uses_in(&self, one: &Function, name: Option<&str>) -> Vec<u32> {
        let lines = |name: Option<&str>| self.uses_of((one.from, one.end)).filter(|one| name.is_none_or(|name| name == one.1)).map(|one| self.code().token(one.0).line).collect::<Vec<_>>();
        Some(lines(name)).filter(|one| !one.is_empty()).unwrap_or_else(|| lines(None))
    }

    /// Lines of `include!(..)` inside `part` that may bring in `file`.
    pub fn includes(&self, part: Part, file: &str) -> Vec<u32> {
        let (code, base) = (self.code(), file.rsplit('/').next().unwrap_or(file));
        let (mut direct, mut dynamic) = (vec![], vec![]);
        for (at, _) in self.uses_of(part).filter(|one| one.1 == "include") {
            let (line, close) = (code.token(at).line, code.next(at + 2, self.code.len()));
            let inside = at + 3..close.saturating_sub(1);
            let mut texts = inside.clone().filter(|t| code.token(*t).is == Is::Value).map(|t| code.word(t).trim_start_matches('r').trim_matches('#').trim_matches('"'));
            if file.is_empty() || texts.any(|s| s == file || s == base || s.ends_with(&format!("/{base}"))) {
                direct.push(line);
            } else if inside.len() != 1 || code.token(inside.start).is != Is::Value {
                dynamic.push(line);
            }
        }
        if direct.is_empty() { dynamic } else { direct }
    }

    /// Where the function or constant at `line` includes `file`.
    pub fn include_in(&self, line: u32, file: &str) -> Option<u32> {
        let part = self.functions.iter().rev().find(|one| one.has_body && (one.first..=one.last).contains(&line)).map(|one| (one.body, one.end))
            .or_else(|| self.values.iter().rev().find(|one| (one.first..=one.last).contains(&line)).map(|one| one.value))?;
        self.includes(part, file).into_iter().next().or_else(|| {
            let all = self.includes(part, "");
            (all.len() == 1).then(|| all[0])
        })
    }

    /// All `include!(..)` lines inside functions or constants of this file that may bring in `file`.
    pub fn included_at(&self, file: &str) -> Vec<u32> {
        let parts = self.functions.iter().filter(|one| one.has_body).map(|one| (one.body, one.end)).chain(self.values.iter().map(|one| one.value));
        parts.flat_map(|part| self.includes(part, file)).collect()
    }

    /// Stands outside of any function, constant or macro of this file (such as a piece brought in with `include!`).
    pub fn is_fragment(&self, at: usize) -> bool {
        self.around(at).is_none() && self.macro_at(at).is_none() && !self.values.iter().any(|one| in_part(one.part, at))
    }

    /// Is it a `&mut`?
    pub fn is_mut(&self, one: &Input) -> bool {
        let word = |at: usize| self.code().word(one.ty.0 + at);
        one.receiver.as_ref().map_or_else(|| word(0) == "&" && (word(1) == "mut" || word(1).starts_with('\'') && word(2) == "mut"), |one| one.starts_with('&') && one.contains("mut "))
    }

    /// Is this what the function, or the `impl` around it, is generic about?
    pub fn is_kind(&self, one: &Function, word: &str) -> bool {
        let code = self.code();
        // in `<T, const MOST: usize, W: Way>`, these are `T`, `MOST` and `W`
        let is_new = |at: usize| ["<", ",", "const"].contains(&code.word(at.wrapping_sub(1))) || code.word(at + 1) == ":";
        [Some(one.lifetimes), one.own.map(|one| one.lifetimes)].into_iter().flatten().any(|part| (part.0..part.1).any(|at| code.word(at) == word && is_new(at)))
    }

    /// Where this word stands, but not where a type gets this name.
    pub fn places(&self, name: &str) -> impl Iterator<Item = usize> {
        let code = self.code();
        (0..self.code.len()).filter(move |&at| code.is_name(at) && bare(code.word(at)) == name && !(at > 0 && code.word(at - 1) == "type") && !self.is_import(at))
    }

    /// All places that need an answer: the name of a function, and the line. `said`: where the compiler has seen one of them. `is_asked`: it would have said
    /// so if this token meant one. Where it doesn't look, everything counts that may be meant.
    pub fn words(&self, names: &FxHashSet<String>, renamed: &FxHashMap<String, Vec<String>>, said: &[(String, u32)], is_asked: impl Fn(usize, &str) -> bool) -> Vec<(Text, u32)> {
        let code = self.code();
        // `let days = 3;` or `|days|` in the same function
        let is_variable = |at: usize, name: &str| {
            let is_new = |one: usize| code.word(one) == name && ["let", "mut", "ref", "for", "|"].contains(&code.word(one.wrapping_sub(1)));
            !code.calls(at) && self.around(at).is_some_and(|one| one.inputs.iter().any(|one| one.name == name) || (one.open..one.end).any(is_new))
        };
        let others = renamed.keys().cloned().collect();
        let of_others = self.mentions((0, self.code.len()), &others).flat_map(|(at, other)| renamed[other].iter().map(move |name| (at, other, &**name)));
        let of_text = self.mentions((0, self.code.len()), names).map(|(at, name)| (at, name, name)).chain(of_others).filter(|(at, here, name)| !is_asked(*at, name) && !is_variable(*at, here));
        let each = of_text.map(|(at, here, name)| (here, name, code.token(at).line)).chain(said.iter().map(|one| (&*one.0, &*one.0, one.1)));
        each.map(|(here, name, line)| (name.into(), self.handed_at(here, line).unwrap_or(line))).collect()
    }

    /// `.map(days)` calls nothing itself. If the rest of the chain is all of the library, `.sum()` at its end does. `at`: behind `.map(days)`
    fn chain_ends(&self, mut at: usize) -> Option<u32> {
        let code = self.code();
        loop {
            let name = at + 1;
            if code.word(at) != "." || self.functions.iter().any(|one| bare(&one.short) == code.word(name)) {
                return None;
            }
            at = if code.word(name + 1) == "::" { code.next_in_type(name + 2, self.code.len()) } else { name + 1 };
            if code.word(at) != "(" || !LAZY.contains(&code.word(name)) {
                return (code.word(at) == "(" && EAGER.contains(&code.word(name))).then(|| code.token(name).line);
            }
            at = code.next(at, self.code.len());
        }
    }

    /// `by(\n days,\n 3)` and `[\n days]` hand `days` over in a line of its own, but in the compiled program all of it happens where the call or the list begins.
    fn handed_at(&self, name: &str, line: u32) -> Option<u32> {
        let code = self.code();
        let first = self.code.partition_point(|one| one.line < line);
        let mut here = (first..self.code.len()).take_while(|at| code.token(*at).line == line).filter(|at| bare(code.word(*at)) == name);
        let (at, None) = (here.next()?, here.next()) else { return None };
        let begin = |mut at: usize| {
            while at > 1 && code.word(at - 1) == "::" && code.is_name(at - 2) {
                at -= 2;
            }
            at
        };
        // `by` in `by::<u8>(`
        let named = |at: usize| {
            let (mut depth, mut from) = (0, at);
            while code.word(at) == ">" && from > 1 {
                depth += (code.word(from) == ">") as i32 - (code.word(from) == "<") as i32;
                if depth == 0 {
                    return if code.word(from - 1) == "::" { from - 2 } else { at };
                }
                from -= 1;
            }
            at
        };
        let opens = |at: usize| matches!(code.word(at), "(" | "[" | "{");
        let mut before = begin(at).checked_sub(1)?;
        // `days as fn(u8) -> u8`
        let mut behind = at + 1;
        while code.word(at + 1) == "as" && behind < self.code.len() && !matches!(code.word(behind), ")" | "," | "]" | "}") {
            behind = code.next(behind, self.code.len());
        }
        let is_field = code.word(before) == ":";
        before = before.checked_sub(2 * is_field as usize)?;
        if !(opens(before) || code.word(before) == ",") || !matches!(code.word(behind), ")" | "," | "]" | "}") {
            return None;
        }
        let mut depth = 0;
        while depth > 0 || !opens(before) {
            depth += code.closes(before) as i32 - opens(before) as i32;
            before = before.checked_sub(1)?;
        }
        let who = named(before.checked_sub(1)?);
        if code.word(before) == "(" && LAZY.contains(&code.word(who)) && code.word(who.wrapping_sub(1)) == "." && let Some(line) = self.chain_ends(code.next(before, self.code.len())) {
            return Some(line);
        }
        let is_named = code.is_name(who) && !["break", "else", "if", "in", "match", "return", "while"].contains(&code.word(who));
        match code.word(before) {
            "[" if !is_named && !matches!(code.word(who), "!" | "#" | ")" | "]") => Some(code.token(before).line),
            "(" if is_named => Some(code.token(begin(who)).line),
            "{" if is_named && (is_field || code.word(who).starts_with(char::is_uppercase)) => Some(code.token(begin(who)).line),
            _ => None,
        }
    }

    /// The token that begins at this byte.
    pub fn at_byte(&self, byte: usize) -> usize {
        self.code.partition_point(|one| one.from < byte)
    }

    pub fn is_import(&self, at: usize) -> bool {
        self.imports.iter().any(|one| in_part(*one, at))
    }

    /// Why a line on a type doesn't count where the type stands. Nothing if it does, or if nobody would expect that.
    pub fn why_not_here(&self, at: usize) -> Option<&'static str> {
        match self.around(at) {
            Some(one) if at < one.body => (!one.has_body).then_some(NO_BODY),
            Some(_) => None,
            _ if self.is_import(at) || self.aliases.iter().any(|one| in_part(one.ty, at)) => None,
            _ => Some("a line on a type only counts for what a function takes or gives"),
        }
    }
}

impl Code<'_> {
    /// `Shelf` for `&mut store::Shelf<T>`
    pub fn last_name(self, part: Part) -> Option<String> {
        let last = self.find_in_type(part, &["<"]);
        let is_part = |at: &usize| self.is_name(*at) && !["dyn", "mut", "const"].contains(&self.word(*at));
        (part.0..last).rev().find(is_part).map(|at| bare(self.word(at)).into())
    }

    /// What it means for this type if something is said about the one that ends at `at` in it. Nothing if that would take more than a pattern.
    pub fn around(self, (mut from, end): Part, at: usize, pattern: Pattern) -> Option<Pattern> {
        while self.word(from) == "&" || self.word(from) == "mut" || self.word(from).starts_with('\'') {
            from += 1;
        }
        let named = |name: &str, inside| Pattern::Named(vec![name.into()], inside);
        let angle = self.find_in_type((from, end), &["<"]);
        if self.word(from) == "(" && self.next(from, end) == end {
            let (mut all, mut one, mut is_tuple) = (vec![], from + 1, false);
            while one < end - 1 {
                let comma = self.find_in_type((one, end - 1), &[","]);
                is_tuple |= comma < end - 1;
                all.push(if (one..comma).contains(&at) { self.around((one, comma), at, pattern.clone())? } else { Pattern::Any });
                one = comma + 1;
            }
            return if is_tuple { Some(Pattern::Tuple(all)) } else { all.pop() };
        }
        if (from..end).any(|one| !self.is_name(one) && self.word(one) != "::" && one < angle) {
            return None;
        }
        if angle == end {
            return (at + 1 == end).then_some(pattern);
        }
        let comma = self.find_in_type((angle + 1, end - 1), &[","]);
        let is_first = at < comma;
        let inside = self.around(if is_first { (angle + 1, comma) } else { (comma + 1, end - 1) }, at, pattern)?;
        match self.word(angle - 1) {
            "Option" if is_first => Some(Pattern::Or(vec![named("None", None), named("Some", Some(vec![inside]))])),
            "Result" if is_first => Some(Pattern::Or(vec![named("Ok", Some(vec![inside])), named("Err", Some(vec![Pattern::Any]))])),
            "Result" => Some(Pattern::Or(vec![named("Ok", Some(vec![Pattern::Any])), named("Err", Some(vec![inside]))])),
            _ => None,
        }
    }

    /// Is it so what stands in `cfg(..)`? Nothing if only the compiler can tell.
    fn is_so(self, (from, to): Part, is_set: IsSet<'_>) -> Option<bool> {
        if self.word(from + 1) != "(" {
            let one: String = (from..to).map(|at| self.word(at)).collect();
            return Some(one == "true" || one != "false" && is_set(&one));
        }
        let (mut all, mut at) = (vec![], from + 2);
        while at < to - 1 {
            let comma = self.find(at, to - 1, &[","]);
            all.push(self.is_so((at, comma), is_set));
            at = comma + 1;
        }
        let has = |what: bool| if all.contains(&Some(what)) { Some(what) } else if all.contains(&None) { None } else { Some(!what) };
        match self.word(from) {
            "not" => all.first()?.map(|one| !one),
            "all" => has(false),
            "any" => has(true),
            _ => None,
        }
    }

    /// `days(..)`, `days::<u8>(..)`
    fn calls(self, at: usize) -> bool {
        self.word(at + 1) == "(" || self.word(at + 1) == "::" && self.word(at + 2) == "<"
    }

    /// The traits in `derive(Clone, std::fmt::Debug, shelf::Sorted)` that the compiler knows itself.
    fn derived(self, (from, to): Part) -> Vec<String> {
        const ALL: [&str; 9] = ["Clone", "Copy", "Debug", "Default", "Eq", "Hash", "Ord", "PartialEq", "PartialOrd"];
        let is_own = |at: usize| self.word(at - 1) == "::" && {
            let mut first = at;
            while first > from + 2 && self.word(first - 1) == "::" {
                first -= 2;
            }
            !["std", "core"].contains(&self.word(first))
        };
        (from + 1..to).filter(|at| ALL.contains(&self.word(*at)) && !is_own(*at)).map(|at| self.word(at).into()).collect()
    }

    /// `"shelf"`, `r"shelf"`, and `concat!("sh", "elf")`
    fn texts(self, (from, to): Part) -> String {
        let end = if self.word(from + 1) == "!" { self.next(from + 2, to) } else { from + 1 };
        let one = |at: usize| self.word(at).trim_start_matches('r').trim_matches('#').strip_prefix('"')?.strip_suffix('"');
        (from..end).filter_map(one).collect()
    }

    fn uses_macro(self, at: usize) -> bool {
        self.is_name(at) && self.word(at + 1) == "!" && ["(", "[", "{"].contains(&self.word(at + 2))
    }

    /// Is there nothing but attributes and words such as `pub` from here to the function?
    fn leads_to(self, from: usize, to: usize) -> bool {
        let mut at = from;
        while at < to {
            at = match self.word(at) {
                "#" => self.next(at + 1, to),
                "(" => self.next(at, to),
                "pub" | "const" | "unsafe" | "async" | "extern" | "default" | "safe" => at + 1,
                text if text.starts_with('"') => at + 1,
                _ => return false,
            };
        }
        at == to
    }
}

fn input(code: Code<'_>, mut from: usize, end: usize) -> Input {
    let (mut when, mut is_odd) = (vec![], false);
    while code.word(from) == "#" {
        let close = code.next(from + 1, end);
        if code.word(from + 2) == "cfg" {
            when.push((from + 4, close - 2));
        } else {
            is_odd |= (from..close).any(|at| code.word(at) == "cfg");
        }
        from = close;
    }
    let colon = code.find_in_type((from, end), &[":"]);
    let words: Vec<usize> = (from..colon).filter(|at| !["mut", "ref"].contains(&code.word(*at))).collect();
    if colon == end {
        return Input { name: "self".into(), receiver: Some(code.plain((from, end)).replace("mut self", if code.word(from) == "&" { "mut Self" } else { "Self" }).replace("self", "Self")), ty: (0, 0), from, at: colon - 1, when, is_odd };
    }
    let name = if let [one] = words[..] && code.is_name(one) && code.word(one) != "_" { code.word(one).to_string() } else { String::new() };
    Input { name: bare(&name).into(), receiver: None, ty: (colon + 1, end), from, at: words.first().copied().unwrap_or(from), when, is_odd }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whatever the text looks like, nothing in it hides a function that stands behind it.
    #[test]
    fn every_function_gets_read() {
        let all = [
            ("struct A<F> where F: FnMut(u8) -> u8 { f: F }\nfn a() {}", "a"),
            ("struct A<F>(F) where F: FnMut(u8);\nfn a() {}\nenum B { C([u8; { fn b() {} 3 }]) }\nfn c() {}", "a c"),
            ("thread_local! { static A: Cell<u8> = const { Cell::new(0) } }\nfn a() {}\nfn b() { let c = 1; }", "a b"),
            ("lazy_static! { static ref A: u8 = { fn b() -> u8 { 1 } b() }; }\nfn a() {}", "A::b a"),
            ("static A: LazyLock<u8> = LazyLock::new(|| { fn b() -> u8 { 1 } b() });\nstatic mut B: u8 = 1;\nfn a() {}", "A::b a"),
            ("const A: *const u8 = 1 as *const u8;\nconst fn a() {}\nconst unsafe extern \"C\" fn b() {}\nunsafe extern \"C\" { safe fn no(); }\nfn c() { const { 1 }; let f = static || 1; fn d() {} }", "a b no c c::d"),
            ("impl Ring<{ MOST + 1 }> { fn a(self) -> Ring<{ MOST + 1 }> where [u8; { MOST }]: Sized { fn b() {} } }\nfn c() {}", "Ring::a a::b c"),
            ("type A = fn(u8) -> u8;\ntrait B { type C: Fn(u8); const D: u8; fn a(&self); fn b() { } }\nmod e { fn f() {} }\nfn g() {}", "B::a B::b f g"),
            ("macro_rules! a { () => { fn no() {} } }\nfn b() { a! { fn c() {} } }\nfn r#match<'a>(c: &'a str) -> char { if c < \">\" { '{' } else { '\\'' } }", "b b::c match"),
        ];
        for (text, names) in all {
            let read = read("lib.rs", text);
            assert_eq!(read.functions.iter().map(|one| &*one.name).collect::<Vec<_>>().join(" "), names, "{text}");
        }
    }
}
