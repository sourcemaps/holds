//! What stands where in a file of Rust: functions and their inputs, constants, macros, and the lines with `holds:`. What a name means, which type
//! something has and what's really there come from the compiler (`copy.rs`). Only where it leaves something out, the text has to do.

use super::super::{Loose, On, Trouble};
use crate::core::form::Text;
use crate::core::lines::{self, Pattern, Said};
use crate::core::words::Needs;
use std::collections::BTreeSet;
use rustc_hash::{FxHashMap, FxHashSet};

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
    let (mut found, mut at, mut line) = (vec![], 0, 1);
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
    fn find(self, mut at: usize, end: usize, what: &[&str]) -> usize {
        while at < end && !what.contains(&self.word(at)) && !self.closes(at) {
            at = self.next(at, end);
        }
        at.min(end)
    }

    pub fn find_in_type(self, (mut at, end): Part, what: &[&str]) -> usize {
        while at < end && !what.contains(&self.word(at)) && !self.closes(at) {
            at = self.next_in_type(at, end);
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

/// A name without the marks for one that would be a keyword otherwise.
pub fn bare(name: &str) -> &str {
    name.trim_start_matches("r#")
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
}

/// `impl<'a> Trait for Type`
#[derive(Clone, Copy, Debug)]
pub struct Impl {
    pub ty: Part,
    pub of: Option<Part>,
    /// Only lifetimes. If there's more, its functions are generic.
    pub lifetimes: Part,
}

#[derive(Clone, Default, Debug)]
pub struct Function {
    /// `Shelf::later`
    pub name: String,
    /// The word behind `fn`, as it stands there.
    pub short: String,
    pub first: u32,
    /// The line where its body begins.
    pub head: u32,
    pub last: u32,
    pub is_generic: bool,
    pub is_async: bool,
    pub is_unsafe: bool,
    pub in_trait: bool,
    pub has_body: bool,
    /// It stands in the body of another one.
    pub is_nested: bool,
    /// It has `#[deprecated]` already.
    pub is_marked: bool,
    pub gives: bool,
    pub answer: Part,
    pub inputs: Vec<Input>,
    pub lifetimes: Part,
    pub own: Option<Impl>,
    /// The line of the first attribute in front of it, or of its first word, which can be `pub`.
    pub top: u32,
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
    pub is_marked: bool,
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
    /// `mod shelf;`, what stands in `#[path = ".."]` above it, and its token.
    pub modules: Vec<(String, Option<String>, usize)>,
    conditions: Vec<Condition>,
    /// Lines with `#[derive(..)]` and what it's about.
    pub derives: Vec<(u32, u32)>,
    /// Words such as `debug_assert`: something may be another one there in a debug build.
    debug: Vec<usize>,
    pub troubles: Vec<Trouble>,
    pub loose: Vec<Loose>,
}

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
    in_trait: bool,
    is_nested: bool,
}

pub fn read(file: &str, text: &str) -> Read {
    let all = tokens(text);
    let code: Vec<Token> = all.iter().copied().filter(|one| one.is != Is::Comment).collect();
    let mut found = Read { file: file.into(), text: text.into(), ..Read::default() };
    found.items(Code { text, all: &code }, 0, code.len(), &Scope::default());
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
        let around = found.areas.iter().filter(|area| (area.1.0..area.1.1).contains(&one.from)).map(|area| &*area.0);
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

impl Read {
    pub fn code(&self) -> Code<'_> {
        Code { text: &self.text, all: &self.code }
    }

    /// Why the build leaves out what stands here. Nothing if it's there.
    pub fn why_left_out(&self, at: usize, is_set: IsSet<'_>) -> Option<Text> {
        self.conditions.iter().filter(|one| (one.part.0..one.part.1).contains(&at)).find_map(|one| self.fails(one, is_set))
    }

    /// All parts that the build leaves out, from line to line, and why.
    pub fn left_out(&self, is_set: IsSet<'_>) -> Vec<(u32, u32, Text)> {
        let line = |at: usize| self.code().token(at).line;
        self.conditions.iter().filter_map(|one| Some((line(one.part.0), line(one.part.1.max(1) - 1), self.fails(one, is_set)?))).collect()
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

    /// A debug build may do something else than a release.
    pub fn has_debug(&self, is_set: IsSet<'_>) -> bool {
        self.debug.iter().any(|at| self.why_left_out(*at, is_set).is_none())
    }

    fn items(&mut self, code: Code<'_>, mut at: usize, end: usize, scope: &Scope) {
        let (mut begin, mut top, mut is_marked, mut derives, mut path, mut conditions) = (at, None, false, None, None, vec![]);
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
                is_marked |= said.starts_with("deprecated");
                path = path.or(said.strip_prefix("path=").map(|one| one.trim_matches('"').to_string()));
                derives = derives.or(said.starts_with("derive(").then_some(line));
                top = top.or((!is_inner).then_some(line));
                (at, begin) = (close, close);
                continue;
            }
            let item = |behind: usize| Item { name: bare(next).into(), first: line, last: code.token(behind - 1).line, part: (at, behind), ty: (0, 0), value: (0, 0) };
            let is_named = code.is_name(at) && code.is_name(at + 1);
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
                        self.derives.push((code.token(from).line, code.token(code.find(from, behind, &["struct", "enum", "union"])).line));
                    }
                    behind
                }
                "fn" if is_named => self.function(code, (begin, at, end), scope, top, is_marked),
                "mod" | "trait" | "impl" if is_named || word == "impl" => {
                    let open = code.find_in_type((at, end), &["{", ";"]);
                    let behind = code.next(open, end);
                    if word == "mod" && code.word(open) == ";" {
                        self.modules.push((bare(next).into(), path.take(), at));
                    }
                    if code.word(open) == "{" {
                        let name = if word == "impl" { code.last_name((at + 1, code.find_in_type((at, open), &["where"]))) } else { Some(bare(next).into()) };
                        self.areas.extend(name.map(|name| (name, (open, behind))));
                        let inner = self.scope(code, (at, open), code.token(behind - 1).to, Scope::default());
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
                    self.derives.extend(derives.map(|from| (from, line)));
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
                    self.values.push(Item { name: short.clone(), ty: (name + 2, equals), value: (equals + 1, semi), ..item(semi) });
                    self.items(code, equals + 1, semi, &Scope { name: Some(short), is_nested: true, ..Scope::default() });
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
            (begin, top, is_marked, derives, path) = (at, None, false, None, None);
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
        if what == "trait" {
            return Scope { name: Some(bare(code.word(from + 1)).into()), in_trait: true, ..scope };
        }
        let end = code.find_in_type((head, open), &["where"]);
        let middle = code.find_in_type((head, end), &["for"]);
        let (ty, of) = if middle < end { ((middle + 1, end), Some((head, middle))) } else { ((head, end), None) };
        scope.name = code.last_name(ty);
        scope.own = Some(Impl { ty, of, lifetimes: if head > angle { (angle + 1, head - 1) } else { (0, 0) } });
        scope.behind = Some(behind);
        scope
    }

    /// Behind the function whose `fn` stands at `from`.
    fn function(&mut self, code: Code<'_>, (begin, from, end): (usize, usize, usize), scope: &Scope, top: Option<u32>, is_marked: bool) -> usize {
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
        self.functions.push(Function {
            name,
            short: short.into(),
            first: code.token(from).line,
            head: code.token(body).line,
            last: code.token(close.max(1) - 1).line,
            is_generic: scope.is_generic || has_kinds,
            is_async: (begin..from).any(|at| code.word(at) == "async"),
            is_unsafe: (begin..from).any(|at| code.word(at) == "unsafe"),
            in_trait: scope.in_trait,
            has_body,
            is_nested: scope.is_nested,
            is_marked,
            gives,
            answer: if gives { (closed + 1, code.find_in_type((closed + 1, body), &["where"])) } else { (0, 0) },
            inputs,
            lifetimes: if open > angle { (angle + 1, open - 1) } else { (0, 0) },
            own: scope.own,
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
            self.items(code, body + 1, close - 1, &Scope { name: Some(bare(short).into()), is_nested: true, ..Scope::default() });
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
            let is_import = || self.imports.iter().any(|one| (one.0..one.1).contains(at));
            let is_field = before == "." && !["(", "::"].contains(&next);
            let is_module = next == "::" && code.word(at + 2) != "<";
            let is_macro = code.uses_macro(*at) || before == "!" && code.word(at.saturating_sub(2)) == "macro_rules";
            names.contains(*word) && !["fn", "$"].contains(&before) && !is_field && !is_module && !is_macro && !(is_import() && next != "as")
        })
    }

    /// Is one of these named in this part?
    pub fn has_one_of(&self, part: Part, names: &FxHashSet<String>) -> bool {
        !names.is_empty() && self.mentions(part, names).next().is_some()
    }

    /// Does this function name one of them?
    pub fn mentions_in(&self, one: &Function, names: &FxHashSet<String>) -> bool {
        self.has_one_of((one.body, one.end), names)
    }

    /// Every place where somebody uses one of these macros, or any other one outside of a function, but not in the text of another macro.
    pub fn uses_of_macros(&self, own: &FxHashSet<&str>, is_set: IsSet<'_>) -> Vec<MacroUse<'_>> {
        let code = self.code();
        let has = |part: &Part, at: usize| (part.0..part.1).contains(&at);
        let counts = |(at, name): &(usize, &str)| (own.contains(name) || self.around(*at).is_none()) && self.why_left_out(*at, is_set).is_none();
        let of = |(at, name): (usize, _)| {
            let inside = (at + 2..code.next(at + 2, self.code.len())).filter(|at| code.is_name(*at)).map(|at| bare(code.word(at)));
            let around = self.areas.iter().filter(|one| has(&one.1, at)).map(|one| &*one.0).chain(self.around(at).map(|one| bare(&one.short)));
            let folders = self.file.strip_suffix(".rs").unwrap_or(&self.file).split('/');
            MacroUse { name, line: code.token(at).line, names: inside.chain(around).chain(folders).collect() }
        };
        self.uses_of((0, self.code.len())).filter(counts).map(of).collect()
    }

    /// The macro that this token stands in the text of.
    pub fn macro_at(&self, at: usize) -> Option<&str> {
        self.macros.iter().find(|one| (one.part.0..one.part.1).contains(&at)).map(|one| &*one.name)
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

    /// The lines where this function uses this macro, or any at all if it's one inside of another one.
    pub fn uses_in(&self, one: &Function, name: Option<&str>) -> Vec<u32> {
        let lines = |name: Option<&str>| self.uses_of((one.from, one.end)).filter(|one| name.is_none_or(|name| name == one.1)).map(|one| self.code().token(one.0).line).collect::<Vec<_>>();
        Some(lines(name)).filter(|one| !one.is_empty()).unwrap_or_else(|| lines(None))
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
    pub fn words(&self, names: &FxHashSet<String>, said: &[(String, u32)], is_asked: impl Fn(usize, &str) -> bool) -> Vec<(Text, u32)> {
        let code = self.code();
        // `let days = 3;` or `|days|` in the same function
        let is_variable = |at: usize, name: &str| {
            let is_new = |one: usize| code.word(one) == name && ["let", "mut", "ref", "for", "|"].contains(&code.word(one.wrapping_sub(1)));
            !code.calls(at) && self.around(at).is_some_and(|one| one.inputs.iter().any(|one| one.name == name) || (one.open..one.end).any(is_new))
        };
        let of_text = self.mentions((0, self.code.len()), names).filter(|(at, name)| !is_asked(*at, name) && !is_variable(*at, name));
        of_text.map(|(at, name)| (name.into(), code.token(at).line)).chain(said.iter().map(|one| (one.0.as_str().into(), one.1))).collect()
    }

    /// The token that begins at this byte.
    pub fn at_byte(&self, byte: usize) -> usize {
        self.code.partition_point(|one| one.from < byte)
    }

    pub fn is_import(&self, at: usize) -> bool {
        self.imports.iter().any(|one| (one.0..one.1).contains(&at))
    }

    /// Why a line on a type doesn't count where the type stands. Nothing if it does, or if nobody would expect that.
    pub fn why_not_here(&self, at: usize) -> Option<&'static str> {
        let has = |part: Part| (part.0..part.1).contains(&at);
        match self.around(at) {
            Some(one) if at < one.body => (!one.has_body).then_some(NO_BODY),
            Some(_) => None,
            _ if self.is_import(at) || self.aliases.iter().any(|one| has(one.ty)) => None,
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
    while code.word(from) == "#" {
        from = code.next(from + 1, end);
    }
    let colon = code.find_in_type((from, end), &[":"]);
    let words: Vec<usize> = (from..colon).filter(|at| !["mut", "ref"].contains(&code.word(*at))).collect();
    if colon == end {
        return Input { name: "self".into(), receiver: Some(code.plain((from, end)).replace("mut self", if code.word(from) == "&" { "mut Self" } else { "Self" }).replace("self", "Self")), ty: (0, 0), from };
    }
    let name = if let [one] = words[..] && code.is_name(one) && code.word(one) != "_" { code.word(one).to_string() } else { String::new() };
    Input { name: bare(&name).into(), receiver: None, ty: (colon + 1, end), from }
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
