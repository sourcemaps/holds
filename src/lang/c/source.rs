//! What stands in a C file: where its functions are, and the lines with `holds:`. Only the compiler knows what the text means. So this only says
//! where something stands and what it's called there, and `list.rs` compares that with what the compiler has made.

use super::build::hash_bytes;
use super::sequence::Tokens;
use crate::core::form::Text;
use crate::core::lines::{self, Bound, Pattern, Said};
use crate::core::words::Needs;
use crate::lang::{Fits, Source, Trouble};
use rustc_hash::{FxHashMap, FxHashSet};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Is {
    Word,
    /// A number, a text or a letter.
    Value,
    Sign,
    Comment,
    /// `#if ..` up to the end of the line, with the lines that it goes on in.
    Directive,
}

#[derive(Clone, Copy, Debug)]
pub struct Token<'a> {
    pub is: Is,
    pub text: &'a str,
    pub line: u32,
}

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum Kind {
    Body,
    /// `int days(int month);`
    #[default]
    Declared,
    /// `MAKE_FUNCTION(days)`, and the text doesn't say what that is.
    Macro,
}

/// Something outside of all functions that is a function, or that a macro may make one from.
#[derive(Clone, Default, Debug)]
pub struct Head {
    pub name: String,
    pub kind: Kind,
    pub first: u32,
    /// The compiler says that a function stands where its name is.
    pub name_line: u32,
    pub last: u32,
    /// The inputs that the text shows, and an empty text for one without a name.
    pub inputs: Vec<String>,
    /// `handler on_click;`: its inputs stand in a `typedef`, or it's no function at all.
    pub is_typed: bool,
    /// There's an `#if` between them, so the compiler may see fewer.
    pub has_branches: bool,
    pub gives_nothing: bool,
    /// Other files get to see it.
    pub is_public: bool,
    /// No other file ever does. What's only `inline` is neither.
    pub is_static: bool,
    pub is_weak: bool,
    /// Only one of them may count.
    pub uses: Vec<(u32, Needs)>,
    pub lines: Vec<Line>,
}

/// A line about values.
#[derive(Clone, Debug)]
pub struct Line {
    pub line: u32,
    pub about: About,
    pub what: String,
    pub fits: Fits,
}

#[derive(Clone, Debug)]
pub enum About {
    Answer,
    /// Its name, and its place if the text shows it.
    Input(String, Option<usize>),
}

/// A function that says whether something fits. It gets compiled right behind the one that it's about, where all names mean the same.
struct Helper {
    behind: usize,
    /// The line where the text goes on.
    line: u32,
    text: String,
}

pub struct Read {
    pub heads: Vec<Head>,
    pub source: std::sync::Arc<Source>,
    pub troubles: Vec<Trouble>,
    text: String,
    helpers: Vec<Helper>,
    /// The file switches something off that shows what's undefined, and `text` doesn't.
    pub is_louder: bool,
    /// Its macros, what stands behind them, and whether something in there leaves no value behind. See `sequence.rs`.
    pub macros: Vec<(String, String, bool)>,
    pub marks: Vec<Mark>,
    /// `#include "date.h"`
    pub included: Vec<String>,
}

/// A line with `holds:` that an `#if` may leave out. In the text for the compiler, `KEPT` stands there, and it warns about that if it gets to see it.
#[derive(Clone)]
pub struct Mark {
    pub line: u32,
    /// Where the comment begins. None if there's too little room for `KEPT`.
    pub at: Option<u32>,
    pub why: String,
}

const KEPT: &str = "_Pragma(\"h\")";

impl Read {
    /// Does the compiler have to see another text than the file's?
    pub fn is_changed(&self) -> bool {
        self.is_louder || !self.helpers.is_empty() || !self.marks.is_empty()
    }

    pub fn mentions(&self, word: &str) -> bool {
        self.text.contains(word)
    }

    /// Or is it outside of all of them?
    pub fn is_in_function(&self, line: u32) -> bool {
        self.heads.iter().any(|one| one.kind != Kind::Declared && (one.first..=one.last).contains(&line))
    }

    /// The text with its helpers. Each one is a line of a file that doesn't exist, so that the compiler can say which one is wrong.
    pub fn helped(&self, path: &str, refused: &[Text]) -> String {
        let (mut all, mut at) = (String::with_capacity(self.text.len() * 2), 0);
        for (number, one) in self.helpers.iter().enumerate().filter(|one| !refused.contains(&helper_name(&self.source.file, one.0))) {
            let (elsewhere, here) = (serde_json::json!(format!("{HELPERS}{}", self.source.file)), serde_json::json!(path));
            all += &format!("{}\n#line {number} {elsewhere}\n{}\n#line {} {here}\n", &self.text[at..one.behind], one.text, one.line);
            at = one.behind;
        }
        all + &self.text[at..]
    }

}

/// The compiler thinks that the helpers stand in a file with this in front of its name.
pub const HELPERS: &str = "<holds>";

pub fn helper_name(file: &str, number: usize) -> Text {
    format!("__holds_{:x}_{number}", hash_bytes(file.as_bytes())).into()
}

pub fn read(file: &str, text: &str) -> Read {
    let all = tokens(text);
    let code: Vec<usize> = (0..all.len()).filter(|&at| !matches!(all[at].is, Is::Comment | Is::Directive)).collect();
    let mut reader = Reader { file, text, all, code, troubles: vec![], helpers: vec![], marks: vec![], typedefs: FxHashMap::default() };
    let mut spans = reader.spans();
    if lines::may_be_in(text) {
        reader.comments(&mut spans);
    }
    let names: Vec<usize> = spans.iter().filter(|one| one.head.kind != Kind::Macro).map(|one| one.name).collect();
    // `shelf.days` is no use of a function `days`
    let is_name = |at: &usize| reader.is(*at) == Is::Word && names.binary_search(at).is_err() && (*at == 0 || !matches!(reader.text(*at - 1), "." | "->"));
    let others = reader.others(&spans);
    let words = (0..reader.code.len()).filter(is_name).filter(|at| !others.contains(at)).map(|at| (reader.text(at).into(), reader.line(at))).collect();
    let source = Source { file: file.into(), words, left_out: reader.branches() };
    let heads = spans.into_iter().map(|one| one.head).filter(|one| one.kind != Kind::Declared || !one.uses.is_empty() || !one.lines.is_empty()).collect();
    let louder = louder(text, &reader.all);
    let is_louder = louder.is_some();
    let text = reader.marked(louder.unwrap_or_else(|| text.into()));
    let included = reader.all.iter().filter(|one| one.is == Is::Directive).filter_map(|one| one.text[1..].trim_start().strip_prefix("include")?.trim_start().strip_prefix('"')?.split('"').next()).map(String::from).collect();
    let macros = reader.all.iter().filter(|one| one.is == Is::Directive).filter_map(macro_in).collect();
    Read {
        included,
        macros,
        heads, source: source.into(), troubles: reader.troubles, is_louder, text, helpers: reader.helpers, marks: reader.marks }
}

/// A number such as `010` that's another one in C than for people. A condition is C anyway.
fn octal(said: &str) -> Option<&str> {
    let is_word = |one: char| one.is_alphanumeric() || one == '_';
    let numbers = said.split(['"', '\'']).step_by(2).flat_map(|one| one.split(|one: char| !is_word(one) && one != '.').flat_map(|one| one.split("..")));
    numbers.filter(|_| !said.trim_start().starts_with("only")).find(|one| one.starts_with('0') && one.trim_start_matches('0').len() > 1 && one.chars().all(|one| one.is_ascii_digit()))
}

/// `#define ADD(a, b) ((a) + (b))`: its name, what's behind it, and whether something in there leaves no value behind.
fn macro_in(one: &Token) -> Option<(String, String, bool)> {
    let rest = one.text[1..].trim_start().strip_prefix("define")?.trim_start();
    let end = rest.find(|one: char| !one.is_alphanumeric() && one != '_')?;
    let (name, body) = rest.split_at(end);
    let body = if body.starts_with('(') { body.split_once(')')?.1 } else { body };
    let tokens = Tokens::of(body);
    (tokens.len() > 1).then(|| (name.into(), body.into(), tokens.is_quiet(0..tokens.len())))
}

/// Some undefined things are only in the compiler's warnings, others only in what the sanitizers add, and a file can switch off both. In this text it
/// doesn't, and everything stands where it stood.
fn louder(text: &str, all: &[Token]) -> Option<String> {
    fn find<'a>(all: &[Token<'a>], found: &mut Vec<(&'a str, &'static str)>) {
        let all: Vec<&Token> = all.iter().filter(|one| one.is != Is::Comment).collect();
        for (at, one) in all.iter().enumerate() {
            let text = |at: Option<usize>| at.and_then(|at| all.get(at)).map_or("", |one| one.text);
            let (before, next) = (|many| text(at.checked_sub(many)), |many| text(Some(at + many)));
            let is_compiler = |word: &str| matches!(word, "GCC" | "clang");
            // `__attribute__((noinline, no_sanitize(KIND)))`, and no function that somebody has called like that
            let is_attribute = || next(1) == "(" && (next(2).starts_with('"') || matches!(before(1), "(" | "," | ":"));
            match (one.is, one.text) {
                (Is::Directive, _) => find(&one.parts(), found),
                // `_Pragma("GCC diagnostic ignored \"-Wformat\"")`
                (Is::Value, _) if one.text.ends_with('"') => find(&tokens(one.text.trim_start_matches('L').trim_matches('"')), found),
                // `DO_PRAGMA(ignored "-Wformat")`: macros can put it together
                (Is::Word, "ignored") if before(1) == "diagnostic" && is_compiler(before(2)) || next(1).starts_with("\"-W") => found.push((one.text, "warning")),
                (Is::Word, "system_header") if is_compiler(before(1)) => found.push((one.text, "system_headeX")),
                // The compiler doesn't know these, and leaves them out
                (Is::Word, "no_sanitize") if is_attribute() => found.push((one.text, "no_sanitizX")),
                (Is::Word, "__no_sanitize__") if is_attribute() => found.push((one.text, "__no_sanitizX__")),
                // `__has_feature(..)`: the program as it runs has none
                (Is::Word, "undefined_behavior_sanitizer") => found.push((one.text, "undefined_behavior_sanitizeX")),
                _ => {}
            }
        }
    }
    if !["diagnostic", "system_header", "no_sanitize", "undefined_behavior_sanitizer"].iter().any(|one| memchr::memmem::find(text.as_bytes(), one.as_bytes()).is_some()) {
        return None;
    }
    let mut found = vec![];
    find(all, &mut found);
    let mut new = text.to_string();
    for (old, word) in &found {
        let at = old.as_ptr() as usize - text.as_ptr() as usize;
        new.replace_range(at..at + old.len(), word);
    }
    (!found.is_empty()).then_some(new)
}

pub fn tokens(text: &str) -> Vec<Token<'_>> {
    let bytes = text.as_bytes();
    let is_name = |one: &u8| one.is_ascii_alphanumeric() || matches!(one, b'_' | b'$') || *one >= 0x80;
    let (mut found, mut at, mut line, mut is_first) = (vec![], 0, 1u32, true);
    while let Some(&one) = bytes.get(at) {
        let (rest, next) = (&text[at..], bytes.get(at + 1));
        let (is, end) = match one {
            b'\n' => {
                (line, at, is_first) = (line + 1, at + 1, true);
                continue;
            }
            _ if one.is_ascii_whitespace() || matches!(one, b'\\' | 0) => {
                at += 1;
                continue;
            }
            b'/' if next == Some(&b'/') => (Is::Comment, at + line_end(rest)),
            b'/' if next == Some(&b'*') => (Is::Comment, at + rest[2..].find("*/").map_or(rest.len(), |one| one + 4)),
            b'#' if is_first => (Is::Directive, at + directive_end(rest)),
            b'"' | b'\'' => (Is::Value, quote_end(bytes, at)),
            _ if one.is_ascii_digit() || one == b'.' && next.is_some_and(u8::is_ascii_digit) => {
                // `1.5e-3f`, `1'000'000`
                let goes_on = |end: &usize| match bytes.get(*end) {
                    Some(b'+' | b'-') => matches!(bytes[end - 1], b'e' | b'E' | b'p' | b'P'),
                    Some(b'\'') => bytes.get(end + 1).is_some_and(is_name),
                    Some(one) => is_name(one) || *one == b'.',
                    None => false,
                };
                (Is::Value, (at + 1..).find(|end| !goes_on(end)).unwrap())
            }
            _ if is_name(&one) => {
                let end = at + bytes[at..].iter().take_while(|one| is_name(one)).count();
                let is_text = matches!(&text[at..end], "L" | "u" | "U" | "u8") && matches!(bytes.get(end), Some(b'"' | b'\''));
                if is_text { (Is::Value, quote_end(bytes, end)) } else { (Is::Word, end) }
            }
            _ if rest.starts_with("...") => (Is::Sign, at + 3),
            _ if rest.starts_with("->") => (Is::Sign, at + 2),
            _ => (Is::Sign, at + 1),
        };
        found.push(Token { is, text: &text[at..end], line });
        line += text[at..end].matches('\n').count() as u32;
        // Behind a comment, a `#` is still the first in its line
        is_first &= is == Is::Comment;
        at = end;
    }
    found
}

/// A `\` at the end of a line makes it go on.
fn line_end(text: &str) -> usize {
    let is_end = |at: &usize| !text[..*at].trim_end_matches('\r').ends_with('\\');
    text.match_indices('\n').map(|one| one.0).find(is_end).unwrap_or(text.len())
}

/// The comments in it belong to it, and a long one can have several lines.
fn directive_end(text: &str) -> usize {
    let (bytes, mut at) = (text.as_bytes(), 0);
    while let Some(&one) = bytes.get(at).filter(|one| **one != b'\n') {
        at = match (one, bytes.get(at + 1)) {
            (b'\\', Some(b'\r')) => at + 3,
            (b'\\', _) => at + 2,
            (b'"' | b'\'', _) => quote_end(bytes, at),
            (b'/', Some(b'/')) => return at + line_end(&text[at..]),
            (b'/', Some(b'*')) => at + 2 + text[at + 2..].find("*/").map_or(text.len(), |one| one + 2),
            _ => at + 1,
        };
    }
    at.min(bytes.len())
}

/// A text never goes on in the next line. So the apostrophe in `don't`, in a part that's left out, does no harm.
fn quote_end(bytes: &[u8], from: usize) -> usize {
    let mut at = from + 1;
    while let Some(&one) = bytes.get(at).filter(|one| **one != b'\n') {
        at += 1 + (one == b'\\') as usize;
        if one == bytes[from] {
            break;
        }
    }
    at.min(bytes.len())
}

impl<'a> Token<'a> {
    /// `if`, `defined`, `(`, `DEBUG`, `)` for `#if defined(DEBUG)`
    fn parts(&self) -> Vec<Token<'a>> {
        if self.is == Is::Directive { tokens(&self.text[1..]) } else { vec![] }
    }
}

/// The inputs of a function, and its name in front of them. All of these are places in `Reader::code`.
#[derive(Clone, Copy)]
struct List {
    name: usize,
    open: usize,
    closed: usize,
}

/// Where a head stands: from its first token to its body or its `;`, and what's behind it all.
struct Span {
    head: Head,
    from: usize,
    name: usize,
    /// None if a macro makes it.
    list: Option<List>,
    body: usize,
    end: usize,
}

struct Reader<'a> {
    file: &'a str,
    text: &'a str,
    all: Vec<Token<'a>>,
    /// The places of what's neither a comment nor a directive.
    code: Vec<usize>,
    troubles: Vec<Trouble>,
    helpers: Vec<Helper>,
    marks: Vec<Mark>,
    /// `typedef double real;`: where it begins and where its name stands, by its name.
    typedefs: FxHashMap<&'a str, (usize, usize)>,
}

/// These have brackets behind them and aren't functions.
const NO_NAMES: [&str; 14] = [
    "__attribute__", "__attribute", "__declspec", "__asm__", "__asm", "asm", "_Alignas", "alignas", "typeof", "__typeof__", "typeof_unqual", "_Atomic", "_BitInt", "_Static_assert",
];

const QUALIFIERS: [&str; 9] = ["const", "volatile", "restrict", "__restrict", "__restrict__", "__const", "register", "_Nonnull", "_Nullable"];
/// These can be the last word of a type that has several.
const TYPES: [&str; 10] = ["char", "short", "int", "long", "float", "double", "signed", "unsigned", "_Complex", "__int128"];

/// A name for an input that has none.
fn unnamed(at: usize) -> String {
    format!("__holds_in{at}")
}

impl<'a> Reader<'a> {
    fn token(&self, at: usize) -> Token<'a> {
        self.code.get(at).map_or(Token { is: Is::Sign, text: "", line: 0 }, |&one| self.all[one])
    }

    fn text(&self, at: usize) -> &'a str {
        self.token(at).text
    }

    fn is(&self, at: usize) -> Is {
        self.token(at).is
    }

    fn line(&self, at: usize) -> u32 {
        self.token(at).line
    }

    /// Words that can't stand for a function: variables of a function with that name, as in `int days = 5; return days;`, and what's in a `sizeof`,
    /// where nothing gets called.
    fn others(&self, spans: &[Span]) -> FxHashSet<usize> {
        let mut found = FxHashSet::default();
        let is_type = |at: usize| self.is(at) == Is::Word && !matches!(self.text(at), "return" | "goto" | "else" | "case" | "do" | "sizeof");
        for one in spans.iter().filter(|one| one.head.kind == Kind::Body) {
            let inside = one.from + 2..one.end.min(self.code.len()).saturating_sub(1);
            let is_declared = |at: &usize| {
                let before = || (one.from..*at).rev().find(|at| self.text(*at) != "*").unwrap_or(one.from);
                self.is(*at) == Is::Word && matches!(self.text(*at + 1), "=" | ";" | "," | ")" | "[") && is_type(before())
            };
            let names: FxHashSet<&str> = inside.clone().filter(is_declared).map(|at| self.text(at)).collect();
            found.extend(inside.filter(|at| names.contains(self.text(*at)) && self.text(*at + 1) != "("));
        }
        let mut at = 0;
        while at + 1 < self.code.len() {
            at += 1;
            if self.text(at - 1) == "sizeof" {
                let end = if self.text(at) == "(" { self.close(at) } else { at + 1 };
                found.extend(at..end);
                at = end;
            }
        }
        found
    }

    /// What's behind the bracket that closes this one. Each branch of an `#if` begins with as many open ones as the first. If that stands in front of
    /// this bracket, as in `#if A` `int f(int x) {` `#else` `int f(void) {` `#endif`, the other branch opens it once more.
    fn close(&self, from: usize) -> usize {
        let (open, shut) = match self.text(from) {
            "(" => ("(", ")"),
            "[" => ("[", "]"),
            _ => ("{", "}"),
        };
        let (mut depth, mut before, mut at) = (0, vec![], from);
        for one in &self.all[self.code[from]..] {
            match one.is {
                Is::Comment => continue,
                Is::Directive => {
                    match one.parts().first().map_or("", |one| one.text) {
                        "if" | "ifdef" | "ifndef" => before.push(depth),
                        "endif" => _ = before.pop(),
                        word if word.starts_with("el") => depth = before.last().copied().unwrap_or(0),
                        _ => {}
                    }
                    continue;
                }
                _ => {}
            }
            at += 1;
            depth += (one.text == open) as i32 - (one.text == shut) as i32;
            if depth <= 0 && one.text == shut {
                break;
            }
        }
        at
    }

    fn spans(&self) -> Vec<Span> {
        let (mut found, mut at) = (vec![], 0);
        while at < self.code.len() {
            if self.text(at) == "extern" && self.is(at + 1) == Is::Value && self.text(at + 2) == "{" {
                at += 3;
            } else if matches!(self.text(at), "}" | ";") {
                at += 1;
            } else {
                let (span, next) = self.declaration(at);
                found.extend(span);
                at = next;
            }
        }
        found
    }

    /// One declaration from here on, if it's about a function, and where the next one begins.
    fn declaration(&self, from: usize) -> (Option<Span>, usize) {
        let (mut lists, mut is_other, mut is_type, mut at) = (vec![], self.text(from) == "typedef", false, from);
        // `int f(a, b) int a; int b; {`: is this `;` in front of the body? All of them in there have the same answer
        let mut said = (0, false);
        let mut is_old_style = |lists: &[List], at: usize| {
            lists.last().is_some_and(|one| one.closed + 1 < at) && {
                if at >= said.0 {
                    said = self.said_until(at);
                }
                said.1
            }
        };
        while at < self.code.len() {
            match self.text(at) {
                ";" if !is_other && is_old_style(&lists, at) => (is_type, at) = (false, at + 1),
                ";" if !is_other && !is_type && lists.is_empty() => return (self.typed(from, at), at + 1),
                ";" => return (if is_other { None } else { self.span(from, &lists, at, at + 1, Kind::Declared) }, at + 1),
                "," if !is_other && !is_type && !lists.is_empty() && !is_old_style(&lists, at) => {
                    return (self.span(from, &lists, at, at + 1, Kind::Declared), at + 1);
                }
                "=" => (is_other, at) = (true, at + 1),
                "[" => at = self.close(at),
                "struct" | "union" | "enum" => (is_type, at) = (true, at + 1),
                "(" => {
                    // `struct __attribute__((packed)) point {`
                    is_type &= at > 0 && NO_NAMES.contains(&self.text(at - 1));
                    let end = self.close(at);
                    lists.extend(self.list(at, end));
                    // `MAKE_FUNCTION(days)` in a line of its own
                    if at == from + 1 && !lists.is_empty() && self.line(end) != self.line(end - 1) && self.text(end) != "{" {
                        return (self.span(from, &lists, end - 1, end, Kind::Macro), end);
                    }
                    at = end;
                }
                "{" => {
                    let end = self.close(at);
                    if !is_other && !is_type {
                        return (self.span(from, &lists, at, end, Kind::Body), end);
                    }
                    (is_type, at) = (false, end);
                }
                _ => at += 1,
            }
        }
        (None, at)
    }

    /// If the inputs of a function stand between these brackets.
    fn list(&self, open: usize, end: usize) -> Option<List> {
        let is_name = |at: usize| self.is(at) == Is::Word && !NO_NAMES.contains(&self.text(at));
        let inner = |name: usize, open: usize| List { name, open, closed: self.close(open) - 1 };
        if matches!(self.text(end), "(" | "[") && self.text(open + 1) == "*" {
            // `int (*pick(int kind))(int)` or `int (*row(int kind))[4]`
            return (open + 1..end - 1).find(|&one| is_name(one) && self.text(one + 1) == "(").map(|one| inner(one, one + 1));
        }
        if self.text(end) == "(" && end == open + 3 && is_name(open + 1) {
            // `int (days)(int month)`
            return Some(inner(open + 1, end));
        }
        (open > 0 && is_name(open - 1)).then(|| inner(open - 1, open))
    }

    /// How far does this go on like the inputs in `int f(a, b) int a; int b; {`, and does a body begin there?
    fn said_until(&self, at: usize) -> (usize, bool) {
        let is_part = |one: usize| self.is(one) == Is::Word || matches!(self.text(one), ";" | "*" | "," | "[" | "]");
        let end = (at..).find(|&one| !is_part(one)).unwrap_or(at);
        (end, end > at && self.text(end) == "{" && self.text(end - 1) == ";")
    }

    /// `extern handler on_click;`, where only a `typedef` elsewhere knows whether that's a function.
    fn typed(&self, from: usize, end: usize) -> Option<Span> {
        let name = (from..end).take_while(|one| !NO_NAMES.contains(&self.text(*one))).last()?;
        let is_word = |one: usize| self.is(one) == Is::Word && !TYPES.contains(&self.text(one));
        let is_public = !self.has(from, name, "static");
        (name > from && (from..=name).all(is_word) && !QUALIFIERS.contains(&self.text(name - 1))).then(|| Span {
            head: Head { name: self.text(name).into(), kind: Kind::Declared, first: self.line(from), name_line: self.line(name), last: self.line(end), is_typed: true, is_public, ..Head::default() },
            from,
            name,
            list: None,
            body: end,
            end: end + 1,
        })
    }

    fn span(&self, from: usize, lists: &[List], body: usize, end: usize, kind: Kind) -> Option<Span> {
        // `EXPORT(int) f(int x) NOT_NULL(1)`: inputs are nothing, `void`, or more than one word each
        let is_list = |one: &&List| one.closed == one.open + 1 || self.text(one.open + 1) == "void" || !matches!(self.text(one.open + 2), "," | ")");
        let list = *lists.iter().rev().find(is_list).or(lists.last())?;
        let is_macro = list.name == from && (from == 0 || self.text(from - 1) != ",");
        let head = Head {
            name: self.text(list.name).into(),
            kind: if is_macro && kind == Kind::Declared { Kind::Macro } else { kind },
            first: self.line(from),
            name_line: self.line(list.name),
            last: self.line(end - 1),
            inputs: self.inputs(list).into_iter().map(|one| self.name_of(one, self.has(list.closed, body, ";")).0.into()).collect(),
            is_typed: false,
            has_branches: self.has_branch(list.open, list.closed),
            gives_nothing: self.has(from, list.name, "void") && !self.has(from, list.name, "*"),
            is_public: !["static", "inline", "__inline", "__inline__"].iter().any(|one| self.has(from, list.name, one)),
            is_static: self.has(from, list.name, "static"),
            is_weak: self.has(from, body, "weak") || self.has(from, body, "__weak__"),
            uses: vec![],
            lines: vec![],
        };
        Some(Span { head, from, name: list.name, list: (!is_macro).then_some(list), body, end })
    }

    fn has(&self, from: usize, to: usize, word: &str) -> bool {
        (from..to).any(|one| self.text(one) == word)
    }

    /// Where each input begins and ends.
    fn inputs(&self, list: List) -> Vec<(usize, usize)> {
        let (mut found, mut from, mut at) = (vec![], list.open + 1, list.open + 1);
        while at < list.closed {
            match self.text(at) {
                "," => {
                    found.push((from, at));
                    (from, at) = (at + 1, at + 1);
                }
                "(" | "[" | "{" => at = self.close(at),
                _ => at += 1,
            }
        }
        if from < at && !(found.is_empty() && at == from + 1 && self.text(from) == "void") {
            found.push((from, at));
        }
        found
    }

    /// Is there an `#if` between these two?
    fn has_branch(&self, from: usize, to: usize) -> bool {
        let is_if = |one: &Token| one.is == Is::Directive && one.parts().iter().find(|one| one.is == Is::Word).is_some_and(|one| one.text.starts_with("if"));
        self.all[self.code[from]..self.code[to]].iter().any(is_if)
    }

    /// What each input is called, and where its name stands or could stand. In a declaration it can be missing: `int days(int, struct date *, int (*)(int));`
    fn names(&self, span: &Span) -> Vec<(&'a str, usize)> {
        let Some(list) = span.list else { return vec![] };
        self.inputs(list).into_iter().map(|one| self.name_of(one, self.is_old(span))).collect()
    }

    /// `int f(a) int a; {`
    fn is_old(&self, span: &Span) -> bool {
        span.list.is_some_and(|one| self.has(one.closed, span.body, ";"))
    }

    fn name_of(&self, (from, to): (usize, usize), is_alone: bool) -> (&'a str, usize) {
        // The last word counts, if there's a type in front of it. In `void (*const done)(int code)` it's the last one in the first brackets
        let (mut last, mut has_type, mut end, mut at) = (None, is_alone, to, from);
        while at < to {
            match self.text(at) {
                "(" if self.text(at + 1) == "*" => {
                    end = (at + 2..to).find(|&one| matches!(self.text(one), "(" | ")" | "[")).unwrap_or(to);
                    (last, has_type) = (Some(end - 1).filter(|one| self.is(*one) == Is::Word), true);
                    break;
                }
                "(" => at = self.close(at),
                "[" => (end, at) = (end.min(at), self.close(at)),
                "struct" | "union" | "enum" => (last, at) = (Some(at + 1), at + 2),
                text => {
                    if self.is(at) == Is::Word && !NO_NAMES.contains(&text) && !QUALIFIERS.contains(&text) {
                        has_type |= last.is_some();
                        last = Some(at);
                    }
                    at += 1;
                }
            }
        }
        let name = last.filter(|one| has_type && !QUALIFIERS.contains(&self.text(*one)) && !TYPES.contains(&self.text(*one)));
        name.map_or(("", end), |one| (self.text(one), one))
    }

    /// The parts of the text that may be missing in another build, inner ones first.
    fn branches(&self) -> Vec<(u32, u32, Text)> {
        // (where it begins, why it may be missing, and whether that would go unnoticed)
        let (mut found, mut open): (Vec<(u32, u32, Text)>, Vec<(u32, String, bool)>) = (vec![], vec![]);
        let words = |one: &Token<'a>| -> Vec<&str> { one.parts().iter().filter(|one| one.is != Is::Comment).map(|one| one.text).collect() };
        let all: Vec<(u32, Vec<&str>)> = self.all.iter().filter(|one| one.is == Is::Directive).map(|one| (one.line, words(one))).collect();
        for (at, (line, words)) in all.iter().enumerate() {
            let Some((&word, condition)) = words.split_first() else { continue };
            let is_guard = || word == "ifndef" && all.get(at + 1).is_some_and(|one| one.1.first() == Some(&"define") && one.1.get(1) == condition.first());
            // The builds with and without NDEBUG both count
            let asked: Vec<&str> = condition.iter().copied().filter(|one| !matches!(*one, "defined" | "(" | ")" | "!")).collect();
            let is_open = !matches!(asked[..], ["0" | "1" | "NDEBUG"]);
            let why = format!("`#{}` may leave it out", words.join(" "));
            match word {
                "if" | "ifdef" | "ifndef" => open.push((*line, why, is_open && !is_guard())),
                "endif" => found.extend(open.pop().filter(|one| one.2).map(|one| (one.0, *line, one.1.into()))),
                _ if word.starts_with("el") => {
                    let Some(branch) = open.last_mut() else { continue };
                    let new = (*line, why, branch.2 || word != "else" && is_open);
                    let old = std::mem::replace(branch, new);
                    found.extend(old.2.then(|| (old.0, line - 1, old.1.into())));
                }
                _ => {}
            }
        }
        found
    }

    // --- the lines with `holds:`

    /// Each comment with lines may be left out if it stands in an `#if`.
    fn mark(&mut self) {
        let words = |one: &Token<'a>| -> Vec<&'a str> { one.parts().iter().filter(|one| one.is != Is::Comment).map(|one| one.text).collect() };
        let mut open: Vec<Option<String>> = vec![];
        let mut asked: Option<&str> = None;
        for one in &self.all {
            if one.is == Is::Comment && let Some(why) = open.iter().rev().flatten().next() {
                let at = Some(one.line).filter(|_| one.text.lines().next().is_some_and(|one| one.len() >= KEPT.len()));
                self.marks.extend(lines::in_comment(one.text).iter().map(|found| Mark { line: one.line + found.down as u32, at, why: why.clone() }));
            }
            if one.is != Is::Directive {
                continue;
            }
            let words = words(one);
            let first = words.first().copied().unwrap_or("");
            // `#ifndef FILE_H` `#define FILE_H` only keeps the file from coming twice
            if let Some(name) = asked.take() && first == "define" && words.get(1) == Some(&name) && open.len() == 1 {
                open[0] = None;
            }
            match first {
                "if" | "ifdef" | "ifndef" => {
                    open.push(Some(words.join(" ")));
                    asked = words.get(1).copied().filter(|_| first == "ifndef");
                }
                "endif" => _ = open.pop(),
                _ if first.starts_with("el") => _ = open.pop().map(|_| open.push(Some(words.join(" ")))),
                _ => {}
            }
        }
    }

    /// The text with `KEPT` in place of comments. Everything else stays where it was.
    fn marked(&self, mut text: String) -> String {
        let marked: FxHashSet<u32> = self.marks.iter().filter_map(|one| one.at).collect();
        for one in self.all.iter().filter(|one| one.is == Is::Comment && marked.contains(&one.line)) {
            let first = one.text.lines().next().map_or(0, str::len);
            if first >= KEPT.len() && !lines::in_comment(one.text).is_empty() {
                let at = one.text.as_ptr() as usize - self.text.as_ptr() as usize;
                let blank = |one: u8| if one == b'\n' || one == b'\r' { one as char } else { ' ' };
                let new: String = KEPT.chars().chain(one.text.bytes().skip(KEPT.len()).map(blank)).collect();
                text.replace_range(at..at + one.text.len(), &new);
            }
        }
        text
    }

    fn say(&mut self, line: u32, what: String, is_note: bool) {
        self.troubles.push(Trouble { file: self.file.into(), line, what, is_note });
    }

    fn comments(&mut self, spans: &mut [Span]) {
        self.mark();
        let mut begin = None;
        for (at, one) in self.code.iter().map(|one| self.all[*one].text).enumerate() {
            match one {
                "typedef" => begin = Some(at),
                // Only what's at the end of it is its name
                ";" | "{" | "}" => if let Some(begin) = begin.take() && one == ";" {
                    self.typedefs.entry(self.text(at - 1)).or_insert((begin, at - 1));
                },
                _ => {}
            }
        }
        for at in 0..self.all.len() {
            let one = self.all[at];
            for inner in one.parts().iter().filter(|one| one.is == Is::Comment) {
                for found in lines::in_comment(inner.text) {
                    if lines::is_meant(found.said, None, false) {
                        let line = one.line + inner.line - 1 + found.down as u32;
                        self.say(line, "the line with `holds:` stands in a directive such as `#define`, and nobody can say what it belongs to".into(), false);
                    }
                }
            }
            if one.is == Is::Comment {
                lines::in_comment(one.text).into_iter().for_each(|found| self.comment(spans, at, one.line + found.down as u32, found));
            }
        }
    }

    fn comment(&mut self, spans: &mut [Span], at: usize, line: u32, found: lines::Found) {
        let said = found.said;
        let next = self.code.partition_point(|&one| one < at);
        // In `int a; // holds: ..` it says something about what's in front of it
        let is_above = next == 0 || self.line(next - 1) != self.all[at].line;
        let behind = spans.partition_point(|one| one.from < next);
        let is_inside = behind.checked_sub(1).is_some_and(|one| next <= spans[one].body);
        let owner = spans.get_mut(behind - is_inside as usize).filter(|one| is_inside || one.from == next && is_above);
        let names: Vec<&str> = owner.as_deref().map_or(vec![], |one| self.names(one)).iter().map(|one| one.0).collect();
        // In front of its name, as in `__BEGIN_DECLS` `// holds: ..` `int f(int x);`, it's as good as above it
        let is_behind = owner.as_deref().is_some_and(|one| one.name < next);
        if !lines::is_meant(said, owner.as_ref().map(|_| &names[..]), is_behind) {
            return self.say(line, format!("nothing gets checked here, because this is only a comment for people: `{}`", said.lines().next().unwrap_or("")), true);
        }
        let result = match owner {
            _ if found.is_hidden => Err("stands in a longer comment, and isn't read there. Give it a comment of its own".into()),
            None => Err(format!("belongs to nothing: `{said}`")),
            Some(_) if !is_behind && self.is_above_macro(at) => Err("stands above a `#define`, and only functions get checked".into()),
            Some(_) if octal(said).is_some() => {
                let number = octal(said).unwrap_or_default();
                let as_c = i128::from_str_radix(number, 8).map_or("no number".into(), |one| one.to_string());
                Err(format!("says `{number}`, which is {as_c} in C, and would count as {} here. Write it without the 0 in front", number.trim_start_matches('0')))
            }
            Some(one) if is_behind => self.behind(one, next, line, said),
            Some(one) => {
                one.head.first = self.line(next);
                self.above(one, line, said, &names)
            }
        };
        if let Err(why) = result {
            self.say(line, format!("the line with `holds:` {why}"), false);
        }
    }

    fn is_above_macro(&self, comment: usize) -> bool {
        let next = self.all[comment..].iter().find(|one| one.is != Is::Comment);
        next.is_some_and(|one| one.is == Is::Directive && one.parts().iter().any(|one| one.text == "define"))
    }

    /// A comment in front of the token `next`, inside of a head.
    fn behind(&mut self, span: &mut Span, next: usize, line: u32, said: &str) -> Result<(), String> {
        let odd = "stands where nobody can say which value it's about. Put it behind an input, or write a line above the function";
        let list = span.list.ok_or(odd)?;
        let inputs = self.inputs(list);
        if next > list.closed && self.is_old(span) {
            // `int f(a, b) int b /* here */; int a; {`, or right behind the `;`
            let from = (list.closed + 1..next.saturating_sub(1)).rev().find(|one| self.text(*one) == ";").unwrap_or(list.closed) + 1;
            let names = self.names(span);
            let is_new = self.text(next - 1) == ";" && self.line(next - 1) != line;
            let name = (from..next).rev().find(|one| self.is(*one) == Is::Word).map_or("", |one| self.text(one));
            let at = names.iter().position(|one| one.0 == name).filter(|_| !is_new && !self.has(from, next, "(")).ok_or(odd)?;
            return self.limit(span, line, About::Input(name.into(), Some(at)), name, lines::pattern(said)?);
        }
        if next > list.closed {
            // Not in `int f(a) int a; /* here */ {`, and not in `int (*f(int a))(int /* here */)`
            let is_open = (list.closed + 1..next).any(|one| self.text(one) == "(" && self.close(one) > next);
            return if is_open || self.has(list.closed, next, ";") { Err(odd.into()) } else { self.limit(span, line, About::Answer, "", lines::pattern(said)?) };
        }
        let at = inputs.iter().rposition(|one| one.0 < next).ok_or("stands in front of the inputs. Put it behind the input")?;
        // Not in `int f(int (*done)(int code /* here */))`
        if (inputs[at].0..next.min(inputs[at].1)).any(|one| self.text(one) == "(" && self.close(one) > next) {
            return Err(odd.into());
        }
        let name = self.names(span)[at].0;
        self.limit(span, line, About::Input(name.into(), Some(at)), name, lines::pattern(said)?)
    }

    fn above(&mut self, span: &mut Span, line: u32, said: &str, names: &[&str]) -> Result<(), String> {
        match lines::above(said)? {
            Said::Uses(needs) => span.head.uses.push((line, needs)),
            Said::Gives(pattern) => self.limit(span, line, About::Answer, "", pattern)?,
            Said::Is(value, pattern) => {
                let name = value.trim_start_matches('*').split('.').next().unwrap_or("");
                self.limit(span, line, About::Input(name.into(), names.iter().position(|one| *one == name)), &value, pattern)?;
            }
            Said::OnlyWhen(what) => {
                let condition = what.strip_prefix("when").unwrap_or(&what).trim();
                let rest = ["==", "<=", ">=", "!="].iter().fold(condition.to_string(), |all, one| all.replace(one, " "));
                if ["=", "++", "--", ";", "//"].iter().any(|one| rest.contains(one)) {
                    return Err(format!("may only ask something, and `{condition}` does more"));
                }
                let about = match names.first() {
                    None if !span.head.is_typed => About::Answer,
                    // Whoever calls it has to get to know that, too
                    one => About::Input(one.map_or(String::new(), |one| one.to_string()), Some(0)),
                };
                let fits = if names.is_empty() && !span.head.is_typed { Fits::Unknown("there are no inputs that it could ask about".into()) } else { self.helper(span, &format!("return ({condition}) ? 1 : 0;")) };
                span.head.lines.push(Line { line, about, what: format!("only {what}"), fits });
            }
        }
        Ok(())
    }

    /// value: `month`, or a part of an input such as `date.month`.
    fn limit(&mut self, span: &mut Span, line: u32, about: About, value: &str, pattern: Pattern) -> Result<(), String> {
        let is_answer = matches!(about, About::Answer);
        if is_answer && span.head.gives_nothing {
            return Err("says what the function gives, and it gives nothing".into());
        }
        let (from, to) = match (&about, span.list) {
            (About::Input(_, Some(at)), Some(list)) => self.inputs(list)[*at],
            _ => (span.from, span.name),
        };
        let is_decimal = self.is_decimal(from, to, 4);
        let is_whole = is_answer || value.bytes().all(|one| one.is_ascii_alphanumeric() || one == b'_');
        let (target, what) = match &about {
            About::Answer => ("__holds_it".into(), format!("gives {pattern}")),
            About::Input(_, Some(at)) if value.is_empty() => (unnamed(*at), format!("input {} is {pattern}", at + 1)),
            _ => (value.into(), format!("{value} is {pattern}")),
        };
        let pattern = as_numbers(&pattern);
        let mut compared = vec![];
        let fits = match (lines::ranges(&pattern).filter(|_| is_whole && !is_decimal), condition(&target, &pattern, &mut compared)) {
            (Some(ranges), _) => Fits::Ranges(ranges),
            (_, None) => Fits::Unknown("this pattern isn't checked in C".into()),
            (_, Some(yes)) => {
                let names: Vec<String> = self.names(span).iter().enumerate().map(|(at, one)| if one.0.is_empty() { unnamed(at) } else { one.0.into() }).collect();
                let call = format!("({})({})", span.head.name, names.join(", "));
                let begin = if is_answer { format!("__typeof__({call}) {target} = {call}; ") } else { String::new() };
                self.helper(span, &format!("{begin}{}return {yes};", compared.concat()))
            }
        };
        span.head.lines.push(Line { line, about, what, fits });
        Ok(())
    }

    /// `double x`, or `real x` behind `typedef double real;`
    fn is_decimal(&self, from: usize, to: usize, deep: usize) -> bool {
        (from..to).filter(|at| self.is(*at) == Is::Word).any(|at| {
            let name = self.text(at);
            let is_known = || self.typedefs.get(name).is_some_and(|(begin, end)| self.is_decimal(begin + 1, *end, deep - 1));
            matches!(name, "double" | "float" | "double_t" | "float_t") || deep > 0 && !TYPES.contains(&name) && is_known()
        })
    }

    /// Lets the compiler say whether something fits.
    fn helper(&mut self, span: &Span, body: &str) -> Fits {
        let Some(list) = span.list else {
            let who = if span.head.is_typed { "a `typedef` says what this function gets" } else { "a macro makes this function" };
            return Fits::Unknown(format!("{who}, and nobody can write down its inputs").into());
        };
        // With the types of `int f(a) int a; {`
        let end = if self.is_old(span) { span.body } else { list.closed + 1 };
        if self.has(list.open, end, "...") {
            return Fits::Unknown("it takes as many inputs as somebody likes".into());
        }
        if self.has_branch(list.open, end - 1) {
            return Fits::Unknown("there's an `#if` between the inputs".into());
        }
        let names = self.names(span);
        let missing = |at: usize| names.iter().position(|one| one.0.is_empty() && one.1 == at).map(|one| unnamed(one) + " ").unwrap_or_default();
        let inputs: String = (list.open..end).map(|at| missing(at) + self.text(at) + " ").collect();
        let name = helper_name(self.file, self.helpers.len());
        let last = self.token(span.end - 1);
        let behind = last.text.as_ptr() as usize - self.text.as_ptr() as usize + last.text.len();
        self.helpers.push(Helper { behind, line: last.line, text: format!("static _Bool {name}{inputs}{{ {body} }}") });
        Fits::Asks(name)
    }
}

/// The question whether the target fits, in C. `compared` gets a line for each number that it's compared with: see `build::COMPARES`.
fn condition(target: &str, pattern: &Pattern, compared: &mut Vec<String>) -> Option<String> {
    let mut bound = |one: &Bound| {
        let text = match one {
            Bound::Float(text, kind) if kind.is_empty() => text.clone(),
            Bound::Name(path) if path.len() == 1 => format!("({})", path[0]),
            Bound::Whole(true, much, kind) if *much == 1 << 63 && kind.is_empty() => "(-9223372036854775807LL - 1)".into(),
            Bound::Whole(true, much, kind) if *much < 1 << 63 && kind.is_empty() => format!("(-{much}LL)"),
            Bound::Whole(false, much, kind) if *much <= u64::MAX as u128 && kind.is_empty() => format!("({much}{})", if *much <= i64::MAX as u128 { "LL" } else { "ULL" }),
            _ => return None,
        };
        compared.push(format!("__HOLDS_SAME({target}, {text}); "));
        Some(text)
    };
    Some(match pattern {
        Pattern::Any => "1".into(),
        Pattern::One(one) => {
            let one = bound(one)?;
            format!("(__HOLDS_LE({one}, {target}) && __HOLDS_LE({target}, {one}))")
        }
        Pattern::Named(path, None) => return condition(target, &Pattern::One(Bound::Name(path.clone())), compared),
        Pattern::Range(low, high, is_whole) => {
            let low = if let Some(low) = low { format!("__HOLDS_LE({}, {target})", bound(low)?) } else { "1".into() };
            let high = match high {
                Some(high) if *is_whole => format!("__HOLDS_LE({target}, {})", bound(high)?),
                Some(high) => format!("__HOLDS_LT({target}, {})", bound(high)?),
                None => "1".into(),
            };
            format!("({low} && {high})")
        }
        Pattern::Or(all) => format!("({})", all.iter().map(|one| condition(target, one, compared)).collect::<Option<Vec<_>>>()?.join(" || ")),
        _ => return None,
    })
}

/// In C, letters and `true` are numbers too.
fn as_numbers(pattern: &Pattern) -> Pattern {
    let bound = |one: &Bound| match one {
        Bound::Letter(one) if one.is_ascii() => Bound::Whole(false, *one as u128, String::new()),
        Bound::Byte(one) => Bound::Whole(false, *one as u128, String::new()),
        Bound::Bool(one) => Bound::Whole(false, *one as u128, String::new()),
        one => one.clone(),
    };
    match pattern {
        Pattern::One(one) => Pattern::One(bound(one)),
        Pattern::Range(low, high, is_whole) => Pattern::Range(low.as_ref().map(bound), high.as_ref().map(bound), *is_whole),
        Pattern::Or(all) => Pattern::Or(all.iter().map(as_numbers).collect()),
        other => other.clone(),
    }
}
