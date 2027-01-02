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
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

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
    /// The words that the assembler gets to see.
    told: FxHashSet<Text>,
    /// `#define HOOKS "hooks.h"`. None: nobody can say what file that is.
    files: Vec<(Text, Option<String>)>,
    /// The names in `#if` and `#ifdef`.
    asked: FxHashSet<Text>,
    /// Nobody can say what it has in it.
    pub is_anything: bool,
    /// It isn't compiled here at all (`beyond.rs`), and only what it does to the library counts. That's what people call it.
    pub beyond: Option<Text>,
    /// `beyond.rs` again: nobody has broken this file, so a macro only counts where the code can get to it, and a word where it does something.
    is_whole: bool,
    macros: Vec<Macro>,
    /// `#define gone free` and `#define gone(p) free(p)`: whoever makes `gone` makes the other one.
    renamed: FxHashSet<(Text, Text)>,
    /// What the code says outside of all braces, and inside of them. With each: can something in brackets come behind it?
    outside: FxHashSet<(Text, bool)>,
    within: FxHashSet<(Text, bool)>,
    /// For a whole one: what may make a name outside of all braces. `pastes` has the others as well.
    joins: FxHashSet<Vec<Piece>>,
    /// What stands in `__attribute__((..))` and in `[[..]]`.
    attributes: FxHashSet<Text>,
    /// All words but those that only stand in `#ifdef atexit`, `#undef atexit` or `#define atexit my_atexit`.
    spoken: FxHashSet<Text>,
}

/// One `#define` of a whole file.
#[derive(Debug)]
struct Macro {
    name: Text,
    has_inputs: bool,
    /// What its body does, as if it stood somewhere by itself.
    body: Unread,
}

/// Where the headers of a project lie, by their names.
#[derive(Default)]
pub struct Headers(FxHashMap<OsString, Vec<PathBuf>>);

impl Headers {
    pub fn add(&mut self, file: PathBuf) {
        if let Some(name) = file.file_name() {
            self.0.entry(name.into()).or_default().push(file);
        }
    }

    /// All that `#include "a/b.h"` may mean, if nobody knows which folders count. `true`: the system has one with this name as well, and that's most likely the one.
    fn all(&self, name: &str) -> impl Iterator<Item = (PathBuf, bool)> {
        // `../a/b.h` is some `a/b.h`
        let name: PathBuf = clean(Path::new(name)).components().filter(|one| matches!(one, Component::Normal(_))).collect();
        let is_theirs = ["/usr/include", "/usr/include/x86_64-linux-gnu"].iter().any(|one| Path::new(one).join(&name).is_file());
        self.0.get(name.file_name().unwrap_or_default()).into_iter().flatten().filter(move |one| one.ends_with(&name)).map(move |one| (one.clone(), is_theirs))
    }
}

/// What stands beside a `##`.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum Piece {
    Word(Text),
    /// Whatever the macro gets.
    Input,
}

/// What this macro puts together.
fn pastes_of(inputs: &[&Token], body: &[&Token]) -> FxHashSet<Vec<Piece>> {
    let mut found = FxHashSet::default();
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
            found.insert(some.iter().flatten().cloned().collect());
        }
    }
    found
}

/// `__attribute__((format(printf, 1, 2)));` behind a head: then there's no body, and nothing else gives it one.
fn is_only_said(behind: &[&Token]) -> bool {
    const HARMLESS: [&str; 24] = [
        "alloc_align", "alloc_size", "cold", "const", "deprecated", "format", "format_arg", "gnu_printf", "hot", "leaf", "malloc", "noinline", "nonnull", "noreturn", "nothrow", "null", "printf", "pure", "returns_nonnull", "scanf", "sentinel", "strftime", "unused",
        "warn_unused_result",
    ];
    let mut deep = 0;
    for one in behind {
        match one.text {
            "(" => deep += 1,
            ")" => deep -= 1,
            ";" if deep == 0 => return true,
            "__attribute__" | "__attribute" if deep == 0 => {}
            name if deep == 0 || one.is == Is::Word && !HARMLESS.contains(&name.trim_matches('_')) => return false,
            _ => {}
        }
    }
    false
}

/// What a text includes.
enum Include {
    File(String),
    /// `#include HOOKS`
    Named(Text),
}

/// Reads the file of this order, and all headers outside of the system that it includes, also those behind an `#if`.
pub fn read(order: &Order) -> Unread {
    read_as(Unread::default(), order, &Headers::default(), &mut vec![])
}

/// The same for a file that only nobody compiles here. Nothing else of it counts than what it does to the library. `name`: what people call it. `headers`: where else one may lie.
/// `asked`: gets every file that counts, also those that would if they were there.
pub fn read_beyond(order: &Order, name: Text, headers: &Headers, asked: &mut Vec<PathBuf>) -> Unread {
    let mut found = read_as(Unread { is_whole: true, ..Unread::default() }, order, headers, asked);
    found.makes.retain(|one| is_library(one));
    found.beyond = Some(name);
    found
}

fn read_as(mut found: Unread, order: &Order, headers: &Headers, asked: &mut Vec<PathBuf>) -> Unread {
    let all: Vec<&Options> = [&order.options].into_iter().chain(&order.sometimes).collect();
    let folders: Vec<PathBuf> = all.iter().flat_map(|one| one.folders()).collect();
    found.is_anything = all.iter().any(|one| !one.left().is_empty());
    // `??=` is a `#` then
    let has_signs = all.iter().any(|one| one.has("-trigraphs") || one.has("-ansi") || one.behind("-std=").any(|one| !one.starts_with("gnu")));
    // `-DHOOK=atexit`, `-D'DEF(name)=void *name(size_t n)'`: whoever uses that may do anything with it
    for one in all.iter().flat_map(|one| one.behind("-D")) {
        found.add(&format!("#define {}\n", one.replacen('=', " ", 1)), has_signs);
        found.makes.extend(one.split_once('=').into_iter().flat_map(|one| words(one.1)));
    }
    let (mut seen, mut todo): (FxHashSet<(PathBuf, bool)>, Vec<(PathBuf, bool)>) = (FxHashSet::default(), vec![(order.file.clone(), false)]);
    asked.push(order.file.clone());
    let mut find = |name: &str, beside: Option<&Path>| -> Vec<(PathBuf, bool)> {
        for one in beside.into_iter().chain(folders.iter().map(|one| &**one)).map(|one| clean(&one.join(name))) {
            asked.push(one.clone());
            if one.is_file() {
                return vec![(one, false)];
            }
        }
        let all: Vec<(PathBuf, bool)> = headers.all(name).collect();
        asked.extend(all.iter().map(|one| one.0.clone()));
        all
    };
    todo.extend(all.iter().flat_map(|one| one.behind("-include").chain(one.behind("-imacros"))).flat_map(|one| find(one, Some(Path::new("/")))));
    let mut named: Vec<(Text, PathBuf)> = vec![];
    loop {
        while let Some((path, is_theirs)) = todo.pop() {
            if super::is_system(&path) || !seen.insert((path.clone(), is_theirs)) {
                continue;
            }
            let was_anything = found.is_anything;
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
            // `os400/include/sys/socket.h` has an `#include A B` in it. Whoever includes `<sys/socket.h>` means another one
            found.is_anything &= was_anything || !is_theirs;
        }
        // Where such a name comes from may only turn out later. All that it can be get read
        for (name, path) in &named {
            let mut all = found.files.iter().filter(|one| one.0 == *name).map(|one| &one.1).peekable();
            // `#ifdef HOOKS`, and nobody has defined it: then it isn't there
            found.is_anything |= all.peek().is_none() && !found.asked.contains(name);
            for one in all {
                match one {
                    Some(file) => todo.extend(find(file, path.parent()).into_iter().filter(|one| !seen.contains(one))),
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
        found.add("#define __CONCAT(a, b) a ## b\n", false);
    }
    found.settle();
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

/// What a compiler itself puts into nearly each function, for a loop or for `a = b`. A file that nobody compiles here makes nobody open by one of these: often that's a small libc for another machine,
/// and its own `memset` does what the library's does.
const PUT_IN: [&str; 6] = ["memset", "memcpy", "memmove", "memcmp", "bcmp", "strlen"];

/// Does the library have one with this name, a function or a variable?
fn is_library(name: &str) -> bool {
    super::declared::letters(name).is_some() || super::system::is_variable(name)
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
    pub fn anything(beyond: Option<Text>) -> Unread {
        Unread { is_anything: true, beyond, ..Unread::default() }
    }

    /// `__attribute__((constructor))`, `__section__(".init_array")`: the name of the section is a text, and those aren't among the words.
    pub fn runs_around_main(&self) -> bool {
        let is_one = |one: &Text| one.contains("constructor") || one.contains("destructor") || matches!(&**one, "section" | "__section__" | "init_array" | "preinit_array" | "fini_array" | "ctors" | "dtors");
        // Many have a variable that's called `init`, or an input `destructor`
        let is_said = if self.is_whole { self.attributes.iter().chain(&self.told).any(is_one) } else { self.words.iter().any(|one| is_one(one) || matches!(&**one, "init" | "fini")) };
        self.is_anything || is_said || ["constructor", "destructor", "section"].iter().any(|one| self.is_pasted(one, &self.pastes))
    }

    pub fn may_use(&self, name: &str) -> bool {
        self.is_anything || if self.is_whole { &self.spoken } else { &self.words }.contains(name) || self.any_text && self.texts.contains(name) || self.is_pasted(name, &self.pastes)
    }

    /// May it put something else into this variable?
    pub fn may_set(&self, name: &str) -> bool {
        self.is_anything || self.sets.contains(name) || self.any_text && self.texts.contains(name) || self.is_pasted(name, &self.pastes)
    }

    pub fn may_make(&self, name: &str) -> bool {
        let pastes = if self.is_whole { &self.joins } else { &self.pastes };
        self.counts(name) && (self.is_anything || self.makes.contains(name) || self.has_odd_braces && self.inside.contains(name) || self.any_text && self.texts.contains(name) || self.is_pasted(name, pastes))
    }

    fn counts(&self, name: &str) -> bool {
        self.beyond.is_none() || is_library(name) && !PUT_IN.contains(&name)
    }

    /// The project has a function with this name here, or a variable. Does this one surely have another one? Then they're for different programs.
    pub fn has_another(&self, name: &str, is_code: bool, (file, line): (&str, u32)) -> bool {
        let all = if is_code { &self.bodies } else { &self.variables }.get(name);
        self.counts(name) && (self.is_anything || all.is_some_and(|all| all.iter().any(|one| one.1 != line || !one.0.ends_with(file))) || is_code && all.is_none() && self.hidden.contains(name))
    }

    /// Does one of its macros put it together?
    fn is_pasted(&self, name: &str, pastes: &FxHashSet<Vec<Piece>>) -> bool {
        !pastes.is_empty() && self.makes_of_pieces(name, pastes, &mut FxHashMap::default())
    }

    fn makes_of_pieces<'a>(&self, name: &'a str, pastes: &FxHashSet<Vec<Piece>>, seen: &mut FxHashMap<&'a str, bool>) -> bool {
        if let Some(known) = seen.get(name) {
            return *known;
        }
        seen.insert(name, false);
        let found = pastes.iter().any(|one| self.fits(one, name, pastes, seen));
        seen.insert(name, found);
        found
    }

    /// Can these pieces give this name? It goes from piece to piece and keeps all places where the next one can begin. Each way for itself would be endless.
    fn fits<'a>(&self, pieces: &[Piece], name: &'a str, pastes: &FxHashSet<Vec<Piece>>, seen: &mut FxHashMap<&'a str, bool>) -> bool {
        let mut begins = vec![0];
        for piece in pieces {
            let mut next = vec![];
            for begin in begins {
                match piece {
                    Piece::Word(word) => next.extend(name[begin..].starts_with(&**word).then(|| begin + word.len())),
                    // It gets a word or a number from somewhere, nothing at all, or what another macro has put together
                    Piece::Input => for end in (begin..=name.len()).filter(|end| name.is_char_boundary(*end) && end - begin < name.len()) {
                        let part = &name[begin..end];
                        if !next.contains(&end) && (part.is_empty() || self.words.contains(part) || self.numbers.contains(part) || self.makes_of_pieces(part, pastes, seen)) {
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
        self.says(&code);
        self.hides(&code);
        self.shares(&code);
        includes
    }

    /// Which macros can this code get to, if they are some?
    fn says(&mut self, code: &[(&Token, bool)]) {
        if !self.is_whole {
            return;
        }
        for (at, one) in code.iter().enumerate().filter(|one| one.1.0.is == Is::Word) {
            // `gone` in `DEF(gone)` and at the end of a macro may get its brackets from somewhere else. In `struct stat *`, it never does
            let is_called = code.get(at + 1).is_none_or(|one| matches!(one.0.text, "(" | ")" | "," | "#"));
            self.spoken.insert(one.0.text.into());
            if one.1 { &mut self.within } else { &mut self.outside }.insert((one.0.text.into(), is_called));
        }
    }

    /// When everything has been read: what the macros add to it.
    fn settle(&mut self) {
        if self.is_whole {
            let everywhere: FxHashSet<(Text, bool)> = self.outside.union(&self.within).cloned().collect();
            let all = self.reached(&everywhere);
            self.has_odd_braces |= all.iter().any(|at| self.macros[*at].body.has_odd_braces);
            let first = self.reached(if self.has_odd_braces { &everywhere } else { &self.outside });
            let macros = std::mem::take(&mut self.macros);
            for one in all.into_iter().map(|at| &macros[at].body) {
                self.spoken.extend(one.spoken.iter().cloned());
                self.sets.extend(one.sets.iter().cloned());
                // `#define INIT constructor`
                self.attributes.extend(one.words.iter().cloned());
                self.told.extend(one.told.iter().cloned());
                self.pastes.extend(one.pastes.iter().cloned());
                self.any_text |= one.any_text;
            }
            for one in first.into_iter().map(|at| &macros[at].body) {
                self.makes.extend(one.makes.iter().cloned());
                self.joins.extend(one.pastes.iter().cloned());
            }
            self.macros = macros;
            self.makes.extend(self.told.iter().cloned());
            self.spoken.extend(self.told.iter().cloned());
        }
        let mut others: FxHashMap<&Text, Vec<&Text>> = FxHashMap::default();
        self.renamed.iter().for_each(|one| others.entry(&one.0).or_default().push(&one.1));
        let has = |one: &Text| self.makes.contains(one) || self.hidden.contains(one) || self.has_odd_braces && self.inside.contains(one);
        let (mut new, mut todo): (FxHashSet<Text>, Vec<&Text>) = (FxHashSet::default(), others.keys().copied().filter(|one| has(one)).collect());
        while let Some(one) = todo.pop() {
            todo.extend(others.get(one).into_iter().flatten().copied().filter(|one| new.insert((*one).clone())));
        }
        self.makes.extend(new);
    }

    /// All macros that count for code with these words, by their number.
    fn reached(&self, from: &FxHashSet<(Text, bool)>) -> Vec<usize> {
        let mut by_name: FxHashMap<&str, Vec<usize>> = FxHashMap::default();
        self.macros.iter().enumerate().for_each(|one| by_name.entry(&one.1.name).or_default().push(one.0));
        let (mut found, mut is_in, mut pastes) = (vec![], vec![false; self.macros.len()], FxHashSet::default());
        let mut todo: Vec<(&str, bool)> = from.iter().map(|one| (&*one.0, one.1)).collect();
        loop {
            while let Some((name, is_called)) = todo.pop() {
                for at in by_name.get(name).into_iter().flatten().filter(|at| is_called || !self.macros[**at].has_inputs) {
                    if !std::mem::replace(&mut is_in[*at], true) {
                        found.push(*at);
                        todo.extend(self.macros[*at].body.outside.iter().map(|one| (&*one.0, one.1)));
                        pastes.extend(self.macros[*at].body.pastes.iter().cloned());
                    }
                }
            }
            // `a ## b` may be the name of another one
            todo.extend(by_name.iter().filter(|one| one.1.iter().any(|at| !is_in[*at]) && self.is_pasted(one.0, &pastes)).map(|one| (*one.0, true)));
            if todo.is_empty() {
                return found;
            }
        }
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
            _ => _ = self.names(&rest.iter().map(|one| (*one, false)).collect::<Vec<_>>()),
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
        let is_odd = is_seen && many("{") != many("}");
        let code: Vec<(&Token, bool)> = body.iter().map(|one| (*one, false)).collect();
        let is_name = !has_inputs && body.len() == 1;
        // `#define gone free`, `#define gone(p) free(p)` and `#define HEAD void free(void *p)`: what comes behind it decides
        if is_name {
            self.renamed.insert((name.text.into(), body[0].text.into()));
        }
        if !self.is_whole {
            self.has_odd_braces |= is_odd;
            let last = self.names(&code);
            self.renamed.extend(last.into_iter().map(|one| (name.text.into(), one)));
            self.pastes.extend(pastes_of(inputs, body));
            return;
        }
        let mut own = Unread { is_whole: true, has_odd_braces: is_odd, pastes: pastes_of(inputs, body), ..Unread::default() };
        let last = own.names(&code);
        self.renamed.extend(last.into_iter().map(|one| (name.text.into(), one)));
        own.says(&code);
        if is_name {
            own.makes.clear();
        }
        self.texts.extend(own.texts.iter().cloned());
        self.is_anything |= own.is_anything;
        self.macros.push(Macro { name: name.text.into(), has_inputs, body: own });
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
    /// Gives those whose head goes up to the very end, as in `#define gone(p) free(p)`: what comes behind it decides.
    fn names(&mut self, code: &[(&Token, bool)]) -> Vec<Text> {
        /// Nobody writes so many brackets behind a name. Behind more of them, it counts as made.
        const MOST_BEHIND: usize = 50;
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
        let (mut used_up_to, mut said_up_to, mut attributes_up_to) = (0, 0, 0);
        // The first bracket that's open here
        let (mut deep, mut head) = (0, None);
        let mut last = vec![];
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
                "__attribute__" | "__attribute" | "typeof" | "__typeof__" | "__typeof" | "sizeof" if text(at + 1) == "(" => {
                    let end = end_of(at + 1);
                    used_up_to = used_up_to.max(end.unwrap_or(0));
                    attributes_up_to = attributes_up_to.max(end.unwrap_or(all.len()));
                }
                // `[[gnu::constructor]]`
                "[" if text(at + 1) == "[" && at >= attributes_up_to => attributes_up_to = (at..all.len()).find(|one| text(*one) == "]").unwrap_or(all.len()),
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
                            self.told.extend(words(one.text));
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
            if at < attributes_up_to {
                self.attributes.insert(one.text.into());
            }
            // `(stdout) = mine`
            let behind = (at + 1..).find(|one| text(*one) != ")").unwrap_or(at);
            let is_set = text(behind) == "=" && text(behind + 1) != "=" || before(1) == "&" && before(2) != "&" || before(1) == "(" && before(2) == "&";
            if is_set {
                self.sets.insert(one.text.into());
            }
            // `struct stat` and the function `stat` have nothing to do with each other
            if at < used_up_to || matches!(before(1), "." | "->" | "goto" | "struct" | "union" | "enum") {
                continue;
            }
            // `(malloc)(size_t n)`
            let next = at + 1 + (text(at + 1) == ")") as usize;
            // `DEF(malloc)`, `extern typeof(mine) malloc __attribute__((alias("mine")))`: nobody can say what that is
            let mut is_made = true;
            if text(next) == "(" {
                // Behind a call comes a sign. Behind a head come the body, attributes or old inputs, and a broken one may have no end
                let mut end = end_of(next);
                // `int (*atoi(int a))(void) { .. }` gives a function, and `int (*atoi(int a))[3] { .. }` a table. Without such a list behind it, it's a call: `if (*atoi(a)) return`
                if (1..12).any(|back| before(back) == "*" && before(back + 1) == "(") {
                    let (mut behind, mut has_list) = (end, false);
                    for _ in 0..MOST_BEHIND {
                        let Some(at) = behind else { break };
                        has_list |= matches!(text(at + 1), "(" | "[");
                        behind = match text(at + 1) {
                            ")" => Some(at + 1),
                            "(" => end_of(at + 1),
                            "[" => (at + 2..all.len()).find(|at| text(*at) == "]"),
                            _ => break,
                        };
                    }
                    end = if has_list { behind } else { end };
                }
                is_made = end.is_none_or(|end| all.get(end + 1).is_some_and(|one| one.text == "{" || one.is == Is::Word) && !is_only_said(&all[end + 1..]));
                if end.is_none_or(|end| end + 1 == all.len()) {
                    last.push(one.text.into());
                }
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
        last
    }
}

#[test]
fn what_a_broken_file_may_have() {
    let read = |text: &str| { let mut all = Unread::default(); let includes = all.add(text, false); all.settle(); (all, includes) };
    let (all, includes) = read("#include <stdlib.h>\n# include \"mine.h\"\n#include HOOKS\n#define AT(f) atexit(f)\n// signal\nvoid *malloc(size_t n) { return \"popen\"; }\nint x = strlen(a) + 1; int broken( {");
    assert!(matches!(&includes[..], [Include::File(a), Include::File(b), Include::Named(c)] if a == "stdlib.h" && b == "mine.h" && **c == *"HOOKS"));
    assert!(["atexit", "malloc", "strlen"].iter().all(|one| all.words.contains(*one)) && !["signal", "popen"].iter().any(|one| all.words.contains(*one)));
    assert!(all.may_make("malloc") && all.may_make("broken") && !all.may_make("strlen") && !all.is_anything);
    assert!(!read("#define SAY(a) printf(a)\n").0.may_make("printf"));
    let has = |text: &str| read(text).0.may_make("free");
    for one in [
        "void (free)(void *p)\n{ }", "void free(void *) __attribute__((alias(\"x\")));", "void free(void *) __attribute__((unused)) __attribute__((alias(\"x\")));", "void free(void *) __attribute__((unused, SAME(x)));", "void free(void *) __attribute__((unused)) { }", "void free(p) void *p; { }", "DEF(free) { }", "DEF(int, free) { }", "int DEF(what, free) { }", "extern typeof(mine) free __attribute__((alias(\"mine\")));", "void mine(void *) __asm__(\"free\");",
        "int (*free(void *p))(void) { return 0; }", "#define BEGIN {\nint (*free(void *p))(void) BEGIN return 0; }", "int (*(*free(void *p))(void))[3] BEGIN", "int (*const (free)(void *p))[3] BEGIN", "#define HEAD int (*free(void *p))(void)\nHEAD { }",
        "#define gone free\n", "#define gone(p) free(p)\nvoid gone(void *p) { }", "#define HEAD void free(void *p)\nHEAD { }", "#define HEAD(p) void (free)(p)\nHEAD(void *p) { }", "#pragma weak free = mine\n", "_Pragma(\"weak free\") int x;", "#define NAME \"free\"\nvoid mine(void *) __asm__(NAME);", "extern \"C\" { void free(void *p) { } }", "void f(void) { if (x) { }\nvoid free(void *p) { }", "#define BEGIN {\nvoid f(void) BEGIN } void free(void *p) { }",
        "#if A\nint f(void) {\n#else\nint f(int a) {\n#endif\n }\nvoid free(void *p) { }", "#if A\nint f(void) {\n#endif\n }\nvoid free(void *p) { }", "#ifdef A\nint f(void) { {\n#else\nint f(int a) {\n#endif\n }\nvoid free(void *p) { }", "#define DEF(a, b) void a ## b(void *p)\nDEF(fr, ee) { }", "#define DEF(a) void f ## a ## ee(void *p)\nDEF(r) { }",
        "#define A(x) B(f ## x)\n#define B(x) void x ## e(void *p)\nA(re) { }", "#ifdef __cplusplus\nextern \"C\" {\n#endif\nvoid free(void *p) { }\n#ifdef __cplusplus\n}\n#endif", "}\nvoid f(void) { void free(void *p) { }", "static int x, free;", "static DEF(x) void free(void *p) { }", "extern void *free(void) { }", "static int x; void free(void *p) { }", "void f(void) <% %> int free;",
    ] {
        assert!(has(one), "{one}");
    }
    for one in [
        "free(p);", "void f(void) { if (a) free(p); else b(); }", "void f(void) { gone(&list, free); }", "void f(void) { int free; free = 1; }", "struct ops { void (*free)(void *); int free; };", "void f(void) { a->free = b.free; goto free; free: ; }", "void free(void *p);", "static inline struct a *free(void *p) { }", "static void free(void *p);", "extern void free(void *) ;", "void free(void *, ...) __attribute__((__format__(printf, 1, 2))) __attribute__((noreturn));",
        "struct ops mine = { .free = free };", "void (*gone)(void *) = free;", "#define free my_free\n", "#undef free\n", "#ifdef free\n#endif\n", "int f(char *free, int free) { }", "void say(const char *, ...) __attribute__((format(free, 1, 2)));", "#define SAY(how, ...) say(how, ## __VA_ARGS__)\nint fr, ee;",
        "int (*free(void *p))(void);", "int f(void *p) { return (*free(p))(3)[2]; }", "#define GO(p) do { if (*free(p)) return; } while (0)\n", "struct free { int a; };\nstruct free *f(struct free *a) { return a; }",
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

/// In a whole file that only nobody compiles here, a word counts where it does something, and a macro where the code gets to it.
#[test]
fn what_a_whole_file_does() {
    let read = |text: &str| {
        let mut all = Unread { is_whole: true, ..Unread::default() };
        all.add(text, false);
        all.settle();
        all
    };
    for one in [
        "void free(void *p) { }", "void free(p) void *p; { }", "#define BEGIN {\nint (*free(void *p))(void) BEGIN return 0; }", "#define HEAD int (*free(void *p))(void)\nHEAD { }", "#define gone free\nvoid gone(void *p) { }", "#define DEF(x) void x(void *p)\n#define gone free\nDEF(gone) { }", "#define a b\n#define b free\nvoid a(void *p) { }", "#define gone(p) free(p)\nvoid gone(void *p) { }",
        "#define HEAD void free(void *p)\nHEAD { }", "#define HEAD void *free\nHEAD(void *p) { }", "#define ALL void free(void *p) { }\nALL", "#define ALL DEF(free)\nALL { }", "#define A(x) x\n#define B() void free(void *p) { }\nA(B)()", "#pragma weak free = mine\n", "_Pragma(\"weak free\") int x;",
        "extern typeof(mine) free __attribute__((alias(\"mine\")));", "#define NAME \"free\"\nvoid mine(void *) __asm__(NAME);", "#define CAT(a) fr ## a\nvoid CAT(ee)(void *p) { }", "#define CAT(a, b) a ## b\n#define DEFINE void free(void *p) { }\nCAT(DEF, INE)", "#define IS __asm__(\".globl free\")\nvoid f(void) { IS; }",
        "#define BEGIN {\n#define ALL void free(void *p) { }\nvoid f(void) BEGIN } ALL", "#define BEGIN {\n#define END }\nvoid f(void) { END void free(void *p) { } void g(void) BEGIN }", "__CONCAT(fr, ee) { }\n#define __CONCAT(a, b) a ## b\n",
    ] {
        assert!(read(one).may_make("free"), "{one}");
    }
    for one in [
        "#define gone free\nvoid f(void *p) { gone(p); }", "#define gone free\nextern void gone(void *p);", "#define free my_free\nvoid free2(void *p) { free(p); }", "struct free *f(struct free *a) { return a; }", "#undef free\n", "#define ALL void free(void *p) { }\n", "#define ALL() void free(void *p) { }\nstruct ALL *a;",
        "#define DEF(a) fr ## a\nvoid f(void *p) { DEF(ee)(p); }", "#define free(p) BANNED(free)\nvoid f(void *p) { free(p); }", "#define BEGIN {\nvoid f(void) { void *free; free = 0; }",
    ] {
        assert!(!read(one).may_make("free"), "{one}");
    }
    for one in ["void f(void) { atexit(bye); }", "#define END atexit\nvoid f(void) { END(bye); }", "#define END(f) atexit(f)\n#define STOP END(bye)\nvoid f(void) { STOP; }", "int (*end)(void (*)(void)) = atexit;", "#define AT(x) at ## x\nvoid f(void) { AT(exit)(bye); }", "__asm__(\"call atexit\");", "#define CALL __asm__(\"call atexit\")\nvoid f(void) { CALL; }"] {
        assert!(read(one).may_use("atexit"), "{one}");
    }
    for one in ["#ifndef atexit\n#define atexit my_atexit\n#endif\n#undef atexit\nvoid f(void) { my_atexit(bye); }", "#define END(f) atexit(f)\nvoid f(void) { }", "#define AT(x) at ## x\nint exit;"] {
        assert!(!read(one).may_use("atexit"), "{one}");
    }
    for one in [
        "__attribute__((constructor)) void f(void) { }", "#define INIT constructor\n__attribute__((INIT)) void f(void) { }", "#define INIT __attribute__((__constructor__(101)))\nINIT void f(void) { }", "[[gnu::destructor]] void f(void) { }", "#define DE(x) __attribute__((x ## structor))\nDE(con) void f(void) { }",
        "__attribute__((section(\".init_array\"))) void (*a)(void) = f;", "#define IN(x) __attribute__((__section__(\".\" #x)))\nIN(ctors) void (*a)(void) = f;", "__asm__(\".section .init_array\\n.quad f\");", "void g(void) { __asm__(\".section .init\\ncall f\"); }",
    ] {
        assert!(read(one).runs_around_main(), "{one}");
    }
    for one in ["void f(void (*destructor)(void *), int init, int section) { int fini = init; }", "#ifdef constructor\n#endif\n", "#define INIT __attribute__((constructor))\nvoid f(void) { }"] {
        assert!(!read(one).runs_around_main(), "{one}");
    }
    assert!(read("#define TO(f) stdout = f\nvoid g(FILE *f) { TO(f); }").may_set("stdout") && !read("#define TO(f) stdout = f\nvoid g(FILE *f) { }").may_set("stdout"));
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
