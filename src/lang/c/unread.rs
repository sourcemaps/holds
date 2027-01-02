//! A file that the compiler can't read still belongs to the program, or will as soon as somebody has repaired it. Others may already count on it: it can call
//! `atexit`, or have a `malloc` of its own. So whatever its text and that of its headers mention may be used there, and may be made there as well, unless
//! everybody can see that it's only called. Where a text can't be read for certain, everything counts as mentioned: that's one answer less, and no wrong one.
//! What a file tells the assembler is read in the same way, also if the file compiles.

use super::build::{Order, clean};
use super::options::Options;
use super::source::{self, Is, Token, tokens};
use crate::core::form::Text;
use crate::lang::walk;
use rustc_hash::{FxHashMap, FxHashSet};
use std::borrow::Cow;
use std::path::{Path, PathBuf};

#[derive(Default, Debug)]
pub struct Unread {
    /// All names in there, apart from comments and texts.
    pub words: FxHashSet<Text>,
    /// The functions that it seems to have itself.
    pub makes: FxHashSet<Text>,
    /// Those of them whose body stands there for everybody to see, and that others may get, and where that is.
    bodies: FxHashMap<Text, Vec<(PathBuf, u32)>>,
    /// The same for variables: `int mode = 1;`, and not `extern int mode;`.
    variables: FxHashMap<Text, Vec<(PathBuf, u32)>>,
    /// What's being read.
    path: PathBuf,
    /// These would be some as well, but they stand inside of braces, and there C has no functions.
    inside: FxHashSet<Text>,
    /// `int f(int a) {`, but some bracket in front of it is still open, so it's no function yet. It will be one as soon as somebody closes that.
    hidden: FxHashSet<Text>,
    /// Something gets put in there, or somebody takes its address: `stdout = mine`, `&stdout`.
    sets: FxHashSet<Text>,
    /// The braces don't add up, or a macro hides some of them.
    has_odd_braces: bool,
    /// What a macro puts together with `##`, one list for each such place.
    pastes: FxHashSet<Vec<Piece>>,
    numbers: FxHashSet<Text>,
    /// The words in all texts between quotes. They count if something in there can hand any of them to the assembler.
    texts: FxHashSet<Text>,
    any_text: bool,
    /// `#define HOOKS "hooks.h"`. None: nobody can say what file that is.
    files: Vec<(Text, Option<String>)>,
    /// The names in `#if` and `#ifdef`.
    asked: FxHashSet<Text>,
    /// Nobody can say what it has in it.
    pub is_anything: bool,
}

/// What stands beside a `##`.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum Piece {
    Word(Text),
    /// Whatever the macro gets.
    Input,
}

/// What a text includes.
enum Include {
    File(String),
    /// `#include HOOKS`
    Named(Text),
}

/// Reads the file of this order, and all headers outside of the system that it includes, also those behind an `#if`.
pub fn read(order: &Order) -> Unread {
    let all: Vec<&Options> = [&order.options].into_iter().chain(&order.sometimes).collect();
    let folders: Vec<PathBuf> = all.iter().flat_map(|one| one.folders()).collect();
    let mut found = Unread { is_anything: all.iter().any(|one| !one.left().is_empty()), ..Unread::default() };
    // `??=` is a `#` then
    let has_signs = all.iter().any(|one| one.has("-trigraphs") || one.has("-ansi") || one.behind("-std=").any(|one| !one.starts_with("gnu")));
    // `-DHOOK=atexit`, `-D'DEF(name)=void *name(size_t n)'`: whoever uses that may do anything with it
    for one in all.iter().flat_map(|one| one.behind("-D")) {
        found.add(&format!("#define {}\n", one.replacen('=', " ", 1)), has_signs);
        found.makes.extend(one.split_once('=').into_iter().flat_map(|one| words(one.1)));
    }
    let (mut seen, mut todo): (FxHashSet<PathBuf>, Vec<PathBuf>) = (FxHashSet::default(), vec![order.file.clone()]);
    let find = |name: &str, beside: Option<&Path>| beside.into_iter().chain(folders.iter().map(|one| &**one)).map(|one| clean(&one.join(name))).find(|one| one.is_file());
    todo.extend(all.iter().flat_map(|one| one.behind("-include").chain(one.behind("-imacros"))).filter_map(|one| find(one, Some(Path::new("/")))));
    let mut named: Vec<(Text, PathBuf)> = vec![];
    loop {
        while let Some(path) = todo.pop() {
            if super::is_system(&path) || !seen.insert(path.clone()) {
                continue;
            }
            let Ok(bytes) = walk::read(&path) else {
                // A pipe, or one that's too big. Of one that isn't there at all, nothing counts yet
                found.is_anything |= path.exists();
                continue;
            };
            found.path.clone_from(&path);
            for one in found.add(&String::from_utf8_lossy(&bytes), has_signs) {
                match one {
                    Include::File(name) => todo.extend(find(&name, path.parent())),
                    Include::Named(name) => named.push((name, path.clone())),
                }
            }
        }
        // Where such a name comes from may only turn out later. All that it can be get read
        for (name, path) in &named {
            let mut all = found.files.iter().filter(|one| one.0 == *name).map(|one| &one.1).peekable();
            // `#ifdef HOOKS`, and nobody has defined it: then it isn't there
            found.is_anything |= all.peek().is_none() && !found.asked.contains(name);
            for one in all {
                match one {
                    Some(file) => todo.extend(find(file, path.parent()).filter(|one| !seen.contains(one))),
                    None => found.is_anything = true,
                }
            }
        }
        if todo.is_empty() {
            break;
        }
    }
    // From the headers of the system
    if found.words.contains("__CONCAT") {
        found.pastes.insert(vec![Piece::Input, Piece::Input]);
    }
    found
}

/// What the text of a file that compiles says to the assembler, and that only the assembler knows: `.set malloc, my_malloc`.
pub fn by_assembler(ir: &str) -> Unread {
    let mut found = Unread::default();
    for line in ir.lines().filter(|one| one.contains("asm ")) {
        let is_outside = line.starts_with("module asm \"");
        // `call void asm sideeffect "pause", "~{memory}"()`
        let Some((_, text)) = line.split_once("asm ").filter(|_| is_outside || line.starts_with(' ')) else { continue };
        let Some(text) = text.split('"').nth(1) else { continue };
        let text = text.replace("\\0A", "\n").replace("\\09", "\t").replace("\\22", "\"");
        found.words.extend(words(&text));
        found.is_anything |= text.contains(".include") || text.contains(".incbin");
        // Inside of a function, most of it is what the machine does: `div` isn't the library's
        let is_order = |one: &&str| is_outside || one.trim_start().starts_with('.') || one.contains(['=', ':']) || text.contains(".macro");
        found.makes.extend(text.split(['\n', ';']).filter(is_order).flat_map(words));
        let is_shared = |one: &&str| [".glob", ".weak", ".symver"].iter().any(|begin| one.trim_start().starts_with(begin));
        found.bodies.extend(text.split(['\n', ';']).filter(is_shared).flat_map(words).map(|one| (one, vec![Default::default()])));
        found.variables.clone_from(&found.bodies);
    }
    found
}

fn words(text: &str) -> impl Iterator<Item = Text> {
    text.split(|one: char| !one.is_alphanumeric() && one != '_').filter(|one| !one.is_empty()).map(Text::from)
}

/// In how many braces the text is, in all branches of its `#if`.
#[derive(Default)]
struct Braces {
    deep: i32,
    /// For each `#if` around here.
    branches: Vec<Branch>,
    is_odd: bool,
}

struct Branch {
    begin: i32,
    /// How deep the branches before this one have ended.
    end: Option<i32>,
    has_else: bool,
    /// `#ifdef __cplusplus`: C never sees this one.
    is_other: bool,
}

impl Braces {
    fn is_other(&self) -> bool {
        self.branches.iter().any(|one| one.is_other)
    }

    fn see(&mut self, sign: &str) {
        if !self.is_other() {
            self.deep += (sign == "{") as i32 - (sign == "}") as i32;
            self.is_odd |= self.deep < 0;
        }
    }

    /// `#if`, `#else` and so on. `words`: what stands behind it.
    fn turn(&mut self, word: &str, words: &[&str]) {
        match word {
            "if" | "ifdef" | "ifndef" => {
                let is_other = word == "ifdef" && words == ["__cplusplus"] || word == "if" && (words.starts_with(&["defined", "(", "__cplusplus", ")"]) || words.starts_with(&["defined", "__cplusplus"])) && !words.contains(&"|");
                self.branches.push(Branch { begin: self.deep, end: None, has_else: false, is_other });
            }
            "elif" | "elifdef" | "elifndef" | "else" | "endif" => {
                let Some(mut one) = self.branches.pop() else {
                    self.is_odd = true;
                    return;
                };
                if !one.is_other {
                    self.is_odd |= one.end.is_some_and(|end| end != self.deep);
                    one.end = Some(self.deep);
                }
                if word == "endif" {
                    // Without an `#else`, there may be nothing at all
                    self.is_odd |= !one.has_else && one.end.is_some_and(|end| end != one.begin);
                    self.deep = one.end.unwrap_or(one.begin);
                    return;
                }
                self.deep = one.begin;
                self.branches.push(Branch { has_else: word == "else", is_other: false, ..one });
            }
            _ => {}
        }
    }
}

impl Unread {
    /// Nobody gets anything from it, whatever it says itself.
    pub fn makes_nothing(&self) -> bool {
        !self.is_anything && self.makes.is_empty() && self.inside.is_empty() && self.sets.is_empty() && self.texts.is_empty() && self.pastes.is_empty()
    }

    /// Something that nobody has looked into at all.
    pub fn anything() -> Unread {
        Unread { is_anything: true, ..Unread::default() }
    }

    /// `__attribute__((constructor))`, `__section__(".init_array")`: the name of the section is a text, and those aren't among the words.
    pub fn runs_around_main(&self) -> bool {
        let is_one = |one: &str| one.contains("constructor") || one.contains("destructor") || matches!(one, "section" | "__section__" | "init_array" | "preinit_array" | "fini_array" | "ctors" | "dtors" | "init" | "fini");
        self.is_anything || self.words.iter().any(|one| is_one(one)) || ["constructor", "destructor", "section"].iter().any(|one| self.is_pasted(one))
    }

    pub fn may_use(&self, name: &str) -> bool {
        self.is_anything || self.words.contains(name) || self.any_text && self.texts.contains(name) || self.is_pasted(name)
    }

    /// May it put something else into this variable?
    pub fn may_set(&self, name: &str) -> bool {
        self.is_anything || self.sets.contains(name) || self.any_text && self.texts.contains(name) || self.is_pasted(name)
    }

    pub fn may_make(&self, name: &str) -> bool {
        self.is_anything || self.makes.contains(name) || self.has_odd_braces && self.inside.contains(name) || self.any_text && self.texts.contains(name) || self.is_pasted(name)
    }

    /// The project has a function with this name here, or a variable. Does this one surely have another one? Then they're for different programs.
    pub fn has_another(&self, name: &str, is_code: bool, (file, line): (&str, u32)) -> bool {
        let all = if is_code { &self.bodies } else { &self.variables }.get(name);
        self.is_anything || all.is_some_and(|all| all.iter().any(|one| one.1 != line || !one.0.ends_with(file))) || is_code && all.is_none() && self.hidden.contains(name)
    }

    /// Does one of its macros put it together?
    fn is_pasted(&self, name: &str) -> bool {
        !self.pastes.is_empty() && self.makes_of_pieces(name, &mut FxHashMap::default())
    }

    fn makes_of_pieces<'a>(&self, name: &'a str, seen: &mut FxHashMap<&'a str, bool>) -> bool {
        if let Some(known) = seen.get(name) {
            return *known;
        }
        seen.insert(name, false);
        let found = self.pastes.iter().any(|one| self.fits(one, name, seen));
        seen.insert(name, found);
        found
    }

    /// Can these pieces give this name? It goes from piece to piece and keeps all places where the next one can begin. Each way for itself would be endless.
    fn fits<'a>(&self, pieces: &[Piece], name: &'a str, seen: &mut FxHashMap<&'a str, bool>) -> bool {
        let mut begins = vec![0];
        for piece in pieces {
            let mut next = vec![];
            for begin in begins {
                match piece {
                    Piece::Word(word) => next.extend(name[begin..].starts_with(&**word).then(|| begin + word.len())),
                    // It gets a word or a number from somewhere, nothing at all, or what another macro has put together
                    Piece::Input => for end in (begin..=name.len()).filter(|end| name.is_char_boundary(*end) && end - begin < name.len()) {
                        let part = &name[begin..end];
                        if !next.contains(&end) && (part.is_empty() || self.words.contains(part) || self.numbers.contains(part) || self.makes_of_pieces(part, seen)) {
                            next.push(end);
                        }
                    },
                }
            }
            if next.is_empty() {
                return false;
            }
            begins = next;
        }
        begins.contains(&name.len())
    }

    /// Gives the names of the files that this text includes. `has_signs`: in there, `??=` is a `#`.
    fn add(&mut self, text: &str, has_signs: bool) -> Vec<Include> {
        for one in source::read("", text).heads.iter().filter(|one| one.kind == source::Kind::Body && !one.is_static) {
            // `void (*signal(int of, void (*to)(int)))(int) { .. }`: that's one as well
            self.makes.insert(one.name.as_str().into());
            self.bodies.entry(one.name.as_str().into()).or_default().push((self.path.clone(), one.name_line));
        }
        // `at\` and `exit` in the next line are one word
        let text: Cow<str> = if text.contains("\\\n") || text.contains("\\\r\n") { text.replace("\\\r\n", "").replace("\\\n", "").into() } else { text.into() };
        self.is_anything |= has_signs && ["??=", "??/", "??<", "??>"].iter().any(|one| text.contains(one));
        let (mut includes, mut braces) = (vec![], Braces::default());
        let all = tokens(&text);
        let mut code: Vec<(&Token, bool)> = vec![];
        for one in all.iter().filter(|one| one.is != Is::Comment) {
            if one.is == Is::Directive {
                self.directive(one.text, &mut braces, &mut includes);
                continue;
            }
            braces.see(one.text);
            // `extern "C" {` where C sees it as well: in there, functions are possible
            braces.is_odd |= one.text == "{" && !braces.is_other() && code.last().is_some_and(|one| one.0.text == "\"C\"");
            code.push((one, braces.deep > 0));
        }
        self.has_odd_braces |= braces.is_odd || braces.deep != 0 || !braces.branches.is_empty();
        self.names(&code);
        self.hides(&code);
        self.shares(&code);
        includes
    }

    fn hides(&mut self, code: &[(&Token, bool)]) {
        const LONG: usize = 200;
        let text = |at: usize| code.get(at).map_or("", |one| one.0.text);
        // `if (a) {` has nothing in front of it that could be a type
        for at in (1..code.len()).filter(|at| code[*at].0.is == Is::Word && text(at + 1) == "(" && (code[at - 1].0.is == Is::Word || matches!(text(at - 1), "*" | ")"))) {
            let mut deep = 0;
            let close = (at + 1..code.len().min(at + LONG)).find(|at| {
                deep += match text(*at) { "(" => 1, ")" => -1, _ => 0 };
                deep == 0
            });
            let is_static = || code[..at].iter().rev().take(LONG).take_while(|one| !matches!(one.0.text, ";" | "}" | "{")).any(|one| one.0.text == "static");
            if close.is_some_and(|at| text(at + 1) == "{") && !matches!(text(at), "if" | "while" | "for" | "switch") && !self.bodies.contains_key(text(at)) && !is_static() {
                self.hidden.insert(text(at).into());
            }
        }
    }

    /// Which variables does it have for everybody? `int a, *b = 0, c[3] = {1}, (*d)(void);`, and not `extern int a;`, `static int a;` or `int f(void);`
    /// And `int f(void) __attribute__((alias("g")));`: a function without a body.
    fn shares(&mut self, code: &[(&Token, bool)]) {
        // Of what's in braces, only the last one is left
        let all: Vec<&Token> = code.iter().filter(|one| !one.1).map(|one| one.0).collect();
        for one in all.split(|one| one.text == ";") {
            // `int f(void) { .. } int a;`
            let begin = (0..one.len()).rev().find(|at| one[*at].text == "}" && (*at == 0 || one[at - 1].text == ")")).map_or(0, |at| at + 1);
            let text = |at: usize| one.get(at).map_or("", |one| one.text);
            let has = |word: &str| one[begin..].iter().any(|one| one.text == word);
            let is_alias = has("alias") || has("__alias__");
            let (mut deep, mut is_value, mut found) = (0, false, vec![]);
            for at in begin..one.len() {
                let (is_name, before, behind) = (one[at].is == Is::Word && at > begin, text(at.wrapping_sub(1)), text(at + 1));
                match text(at) {
                    "(" | "[" => deep += 1,
                    ")" | "]" => deep -= 1,
                    "=" if deep == 0 => is_value = true,
                    "," if deep == 0 => is_value = false,
                    name if !is_name || is_value => _ = name,
                    name if deep == 0 && matches!(behind, "" | "," | "=" | "[" | "__attribute__") && !matches!(before, "struct" | "union" | "enum" | ")" | "]" | "__attribute__") => found.push((name, one[at].line)),
                    name if deep == 0 && behind == "(" && is_alias && name != "__attribute__" && !has("static") => self.bodies.entry(name.into()).or_default().push((self.path.clone(), one[at].line)),
                    // `void (*hook)(void);`
                    name if deep == 1 && before == "*" && text(at - 2) == "(" && matches!(behind, ")" | "[") => found.push((name, one[at].line)),
                    _ => {}
                }
            }
            if !has("typedef") && !has("static") && !(has("extern") && !has("=") && !is_alias) {
                found.into_iter().for_each(|one| self.variables.entry(one.0.into()).or_default().push((self.path.clone(), one.1)));
            }
        }
    }

    fn directive(&mut self, text: &str, braces: &mut Braces, includes: &mut Vec<Include>) {
        let all = tokens(&text[1..]);
        let all: Vec<&Token> = all.iter().filter(|one| one.is != Is::Comment).collect();
        let Some((word, rest)) = all.split_first() else { return };
        let signs: Vec<&str> = rest.iter().map(|one| one.text).collect();
        self.see(rest);
        match word.text {
            "include" | "include_next" | "import" => {
                let (_, name) = text.split_once(word.text).unwrap_or_default();
                match name.trim_start() {
                    one if one.starts_with(['"', '<']) => includes.extend(one[1..].split(['"', '>']).next().map(|one| Include::File(one.into()))),
                    _ if rest.len() == 1 => includes.push(Include::Named(rest[0].text.into())),
                    _ => self.is_anything = true,
                }
            }
            "define" => self.macro_(text, rest, !braces.is_other()),
            "if" | "ifdef" | "ifndef" | "elif" | "elifdef" | "elifndef" | "else" | "endif" => {
                self.asked.extend(signs.iter().map(|one| Text::from(*one)));
                braces.turn(word.text, &signs);
            }
            "undef" | "error" | "warning" | "line" => {}
            // `#pragma weak free = mine`
            _ => self.names(&rest.iter().map(|one| (*one, false)).collect::<Vec<_>>()),
        }
    }

    /// `all`: what stands behind `define`. `is_seen`: not only for C++.
    fn macro_(&mut self, text: &str, all: &[&Token], is_seen: bool) {
        let Some((name, body)) = all.split_first() else { return };
        // `#define AT(what) ..`, but not `#define AT (what)`
        let end = name.text.as_ptr() as usize + name.text.len() - text.as_ptr() as usize;
        let has_inputs = text[end..].starts_with('(');
        let close = body.iter().position(|one| one.text == ")").filter(|_| has_inputs).map_or(0, |one| one + 1);
        let (inputs, body) = body.split_at(close);
        if !has_inputs {
            let file = match body {
                [one] if one.text.starts_with('"') => Some(one.text.trim_matches('"').into()),
                [first, .., last] if first.text == "<" && last.text == ">" => Some(body[1..body.len() - 1].iter().map(|one| one.text).collect()),
                _ => None,
            };
            self.files.push((name.text.into(), file));
        }
        let many = |sign: &str| body.iter().filter(|one| one.text == sign).count();
        self.has_odd_braces |= is_seen && many("{") != many("}");
        self.names(&body.iter().map(|one| (*one, false)).collect::<Vec<_>>());
        // `a ## b ## c`: each `##` comes as two signs
        let is_paste = |at: usize| body.get(at).is_some_and(|one| one.text == "#") && body.get(at + 1).is_some_and(|one| one.text == "#");
        let inputs: FxHashSet<&str> = inputs.iter().map(|one| one.text).collect();
        let piece = |one: &Token| match one.is {
            Is::Word if matches!(one.text, "__VA_ARGS__" | "__VA_OPT__") || inputs.contains(one.text) => Some(Piece::Input),
            Is::Word | Is::Value if !one.text.contains(['"', '\'']) => Some(Piece::Word(one.text.into())),
            // `__VA_OPT__(a) ## b`
            _ if one.text == ")" => Some(Piece::Input),
            // `, ## __VA_ARGS__`: that's no name
            _ => None,
        };
        let mut at = 0;
        while at < body.len() {
            let mut pieces = vec![piece(body[at])];
            while is_paste(at + 1) {
                at += 3;
                pieces.push(body.get(at).and_then(|one| piece(one)));
            }
            at += 1;
            for some in pieces.split(Option::is_none).filter(|one| one.len() > 1) {
                self.pastes.insert(some.iter().flatten().cloned().collect());
            }
        }
    }

    /// All words, numbers and texts.
    fn see(&mut self, all: &[&Token]) {
        for one in all {
            match one.is {
                Is::Word => _ = self.words.insert(one.text.into()),
                Is::Value if one.text.contains('"') => self.texts.extend(words(one.text)),
                Is::Value => _ = self.numbers.insert(one.text.into()),
                _ => {}
            }
        }
        // `%:` is another way to write `#`, and `<%` one for `{`
        let has = |first: &str, second: &str| all.windows(2).any(|one| one[0].text == first && one[1].text == second);
        self.is_anything |= has("%", ":");
        self.has_odd_braces |= has("<", "%") || has("%", ">");
    }

    /// Which functions does this code have? With each token: does it stand inside of braces?
    fn names(&mut self, code: &[(&Token, bool)]) {
        let all: Vec<&Token> = code.iter().map(|one| one.0).collect();
        self.see(&all);
        let text = |at: usize| all.get(at).map_or("", |one| one.text);
        // The place of the bracket that closes this one
        let (mut ends, mut open) = (FxHashMap::default(), vec![]);
        for (at, one) in all.iter().enumerate() {
            match one.text {
                "(" => open.push(at),
                ")" => ends.extend(open.pop().map(|open| (open, at))),
                _ => {}
            }
        }
        let end_of = |open: usize| ends.get(&open).copied();
        // Here names are only used: `__attribute__((format(printf, 1, 2)))`
        let (mut used_up_to, mut said_up_to) = (0, 0);
        // The first bracket that's open here
        let (mut deep, mut head) = (0, None);
        for (at, one) in all.iter().enumerate() {
            match one.text {
                "(" => {
                    head = if deep == 0 { Some(at) } else { head };
                    deep += 1;
                }
                ")" => deep -= 1,
                _ => {}
            }
            let before = |back: usize| at.checked_sub(back).map_or("", text);
            match one.text {
                "__attribute__" | "__attribute" | "typeof" | "__typeof__" | "__typeof" | "sizeof" if text(at + 1) == "(" => used_up_to = used_up_to.max(end_of(at + 1).unwrap_or(0)),
                // `int mine(int) __asm__("rand")`, `_Pragma("weak free")`
                "asm" | "__asm__" | "__asm" | "_Pragma" if at >= said_up_to => {
                    let open = (at + 1..all.len()).find(|one| !matches!(text(*one), "volatile" | "__volatile__" | "__volatile" | "goto" | "inline" | "__inline__"));
                    let Some(open) = open.filter(|one| text(*one) == "(") else {
                        self.any_text = true;
                        continue;
                    };
                    let end = end_of(open).unwrap_or(all.len());
                    said_up_to = (open + 1..end).find(|one| text(*one) == ":").unwrap_or(end);
                    for one in &all[open + 1..said_up_to] {
                        if one.text.contains('"') {
                            self.words.extend(words(one.text));
                            self.makes.extend(words(one.text));
                        } else {
                            // `__asm__(NAME)`
                            self.any_text = true;
                        }
                    }
                }
                _ => {}
            }
            if one.is != Is::Word {
                continue;
            }
            // `(stdout) = mine`
            let behind = (at + 1..).find(|one| text(*one) != ")").unwrap_or(at);
            let is_set = text(behind) == "=" && text(behind + 1) != "=" || before(1) == "&" && before(2) != "&" || before(1) == "(" && before(2) == "&";
            if is_set {
                self.sets.insert(one.text.into());
            }
            if at < used_up_to || matches!(before(1), "." | "->" | "goto") {
                continue;
            }
            // `(malloc)(size_t n)`
            let next = at + 1 + (text(at + 1) == ")") as usize;
            // `DEF(malloc)`, `extern typeof(mine) malloc __attribute__((alias("mine")))`: nobody can say what that is
            let mut is_made = true;
            if text(next) == "(" {
                // Behind a call comes a sign. Behind a head come the body, attributes or old inputs, and a broken one may have no end
                is_made = end_of(next).is_none_or(|end| all.get(end + 1).is_some_and(|one| one.text == "{" || one.is == Is::Word));
            }
            // `int find(const char *index, int time)`: with a type in front of the head and of the name, it's an input
            let is_type = |at: usize| text(at) == "*" || text(at).ends_with("_t") || matches!(text(at), "int" | "char" | "void" | "long" | "short" | "unsigned" | "signed" | "float" | "double" | "_Bool" | "bool") || at.checked_sub(1).is_some_and(|one| matches!(text(one), "struct" | "union" | "enum"));
            let is_input = || deep > 0 && head.is_some_and(|one| one > 1 && all[one - 1].is == Is::Word && is_type(one - 2)) && at > 0 && is_type(at - 1) && matches!(text(at + 1), "," | ")" | "[");
            // `void (*gone)(void *) = free;`
            let is_value = || before(1) == "=" && matches!(text(at + 1), ";" | ",");
            // `static inline pid_t fork(void) { .. }` is there for this file alone
            let is_private = || (1..=at).map(before).take_while(|one| *one == "*" || one.starts_with(|one: char| one.is_alphabetic() || one == '_')).any(|one| one == "static");
            if is_made && !is_input() && !is_value() && !(text(next) == "(" && is_private()) {
                if code[at].1 { &mut self.inside } else { &mut self.makes }.insert(one.text.into());
            }
        }
    }
}

#[test]
fn what_a_broken_file_may_have() {
    let read = |text: &str| { let mut all = Unread::default(); let includes = all.add(text, false); (all, includes) };
    let (all, includes) = read("#include <stdlib.h>\n# include \"mine.h\"\n#include HOOKS\n#define AT(f) atexit(f)\n// signal\nvoid *malloc(size_t n) { return \"popen\"; }\nint x = strlen(a) + 1; int broken( {");
    assert!(matches!(&includes[..], [Include::File(a), Include::File(b), Include::Named(c)] if a == "stdlib.h" && b == "mine.h" && **c == *"HOOKS"));
    assert!(["atexit", "malloc", "strlen"].iter().all(|one| all.words.contains(*one)) && !["signal", "popen"].iter().any(|one| all.words.contains(*one)));
    assert!(all.may_make("malloc") && all.may_make("broken") && !all.may_make("strlen") && !all.is_anything);
    assert!(!read("#define SAY(a) printf(a)\n").0.may_make("printf"));
    let has = |text: &str| read(text).0.may_make("free");
    for one in [
        "void (free)(void *p)\n{ }", "void free(void *) __attribute__((alias(\"x\")));", "void free(p) void *p; { }", "DEF(free) { }", "DEF(int, free) { }", "int DEF(what, free) { }", "extern typeof(mine) free __attribute__((alias(\"mine\")));", "void mine(void *) __asm__(\"free\");",
        "#define gone free\n", "#pragma weak free = mine\n", "_Pragma(\"weak free\") int x;", "#define NAME \"free\"\nvoid mine(void *) __asm__(NAME);", "extern \"C\" { void free(void *p) { } }", "void f(void) { if (x) { }\nvoid free(void *p) { }", "#define BEGIN {\nvoid f(void) BEGIN } void free(void *p) { }",
        "#if A\nint f(void) {\n#else\nint f(int a) {\n#endif\n }\nvoid free(void *p) { }", "#if A\nint f(void) {\n#endif\n }\nvoid free(void *p) { }", "#ifdef A\nint f(void) { {\n#else\nint f(int a) {\n#endif\n }\nvoid free(void *p) { }", "#define DEF(a, b) void a ## b(void *p)\nDEF(fr, ee) { }", "#define DEF(a) void f ## a ## ee(void *p)\nDEF(r) { }",
        "#define A(x) B(f ## x)\n#define B(x) void x ## e(void *p)\nA(re) { }", "#ifdef __cplusplus\nextern \"C\" {\n#endif\nvoid free(void *p) { }\n#ifdef __cplusplus\n}\n#endif", "}\nvoid f(void) { void free(void *p) { }", "static int x, free;", "static DEF(x) void free(void *p) { }", "extern void *free(void) { }", "static int x; void free(void *p) { }", "void f(void) <% %> int free;",
    ] {
        assert!(has(one), "{one}");
    }
    for one in [
        "free(p);", "void f(void) { if (a) free(p); else b(); }", "void f(void) { gone(&list, free); }", "void f(void) { int free; free = 1; }", "struct ops { void (*free)(void *); int free; };", "void f(void) { a->free = b.free; goto free; free: ; }", "void free(void *p);", "static inline struct a *free(void *p) { }", "static void free(void *p);", "extern void free(void *) ;",
        "struct ops mine = { .free = free };", "void (*gone)(void *) = free;", "#define free my_free\n", "#undef free\n", "#ifdef free\n#endif\n", "int f(char *free, int free) { }", "void say(const char *, ...) __attribute__((format(free, 1, 2)));", "#define SAY(how, ...) say(how, ## __VA_ARGS__)\nint fr, ee;",
        "#define DEF(a) void slab_ ## a(void *p)\nDEF(fr) { }\nint ee;", "#ifdef __cplusplus\nextern \"C\" {\n#endif\nvoid f(void) { x(free); }\n#ifdef __cplusplus\n}\n#endif", "#if A\nint f(void) {\n#else\nint f(int a) {\n#endif\n x(free); }", "void f(void) { __asm__ volatile(\"pause\" : : \"r\"(p)); say(\"free\"); }",
    ] {
        assert!(!has(one), "{one}");
    }
    assert!(read("%:define A atexit").0.is_anything && read("#include A B\n").0.is_anything && !read("int x = 5; char *s = \"??= %:\";").0.is_anything);
    let mut old = Unread::default();
    old.add("??=define A atexit", true);
    assert!(old.is_anything);
    let uses = |text: &str| read(text).0.may_use("atexit");
    assert!(uses("#define AT(what) at ## what\nAT(exit)(bye);") && uses("at\\\nexit(bye);") && !uses("int at, exit;") && !uses("#define AT(what) at ## what\nAT(last);") && !uses("#define AT(what) my_ ## what\nint at, exit;"));
    let sets = |text: &str| read(text).0.may_set("stdout");
    assert!(sets("void f(FILE *f) { stdout = f; }") && sets("FILE **all[] = {&stdout};") && sets("void f(FILE *f) { *(&(stdout)) = f; (stdout) = f; }") && sets("#define TO(f) stdout = f\n") && sets("#include A B\n"));
    assert!(!sets("void f(FILE *f) { fprintf(stdout, \"a\"); if (f == stdout || stdout == f && f != stdout) f = stdout; }"));
    let number = read("#define F(n) strto ## n\nF(32);").0;
    assert!(number.may_use("strto32") && !number.may_use("strto64"));
}

#[test]
fn what_it_surely_has() {
    let has = |text: &str, name: &str, is_code: bool| {
        let mut all = Unread::default();
        all.add(text, false);
        all.has_another(name, is_code, ("b.c", 1))
    };
    let all = "int a, *b = 0, c[3] = {1}, (*d)(void) = f;\nstruct s { int i; } e;\nint f(int i) { int j; return j = i; }\nconst char g[] = \"x\", *const h __attribute__((unused)) = 0;\nextern int k = 3, n __attribute__((alias(\"a\")));\nint (*l[3])(void);\n#if A\nint m;\n#endif\nint o(void) __attribute__((weak, alias(\"f\")));\nint broken( {";
    let missing: Vec<&str> = ["a", "b", "c", "d", "e", "g", "h", "k", "l", "m", "n"].into_iter().filter(|one| !has(all, one, false)).chain(["f", "o"].into_iter().filter(|one| !has(all, one, true))).collect();
    assert!(missing.is_empty(), "{missing:?}");
    let none = "typedef struct { int i; } a;\nextern int b, c[3];\nstatic int d = b;\nstruct e;\nint f(int i, int j);\nstatic int g(void) { return b; }\nstatic inline int h(void) { return 1; }\nvoid l(void) { extern int k; k = c[1]; g(); }\nenum m { n = 4 };\nint broken( {";
    for one in ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "m", "n"] {
        assert!(!has(none, one, false) && !has(none, one, true), "{one}");
    }
    // It's the same one, from a header
    let mut all = Unread { path: "/home/me/p/src/h.h".into(), ..Unread::default() };
    all.add("// h\ninline int f(void) { return 1; }\nint a;\nint broken( {", false);
    let other = |name: &str, file: &str, line: u32| all.has_another(name, name == "f", (file, line));
    assert!(!other("f", "src/h.h", 2) && other("f", "src/h.h", 3) && other("f", "src/i.h", 2) && !other("a", "src/h.h", 3) && other("a", "src/a.c", 3));
}

#[test]
fn what_the_assembler_gets() {
    let all = by_assembler("module asm \".globl\\09malloc\"\n  call void asm sideeffect \"div $0\\0A\\09.set free, mine\", \"~{memory}\"(i32 %0)\n");
    assert!(all.may_make("malloc") && all.may_make("free") && !all.may_make("div") && all.may_use("div") && !all.is_anything && !all.runs_around_main());
    assert!(by_assembler("module asm \".section .init_array,\\22aw\\22\"\n").runs_around_main());
}
