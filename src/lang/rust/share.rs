//! The same file can belong to several crates: `#[path = "../src/shelf.rs"] mod shelf;` in a test, or `mod shelf;` in a library and in a program. There,
//! `crate::hook` is another one than here. Which files may a crate have, and does a file mean the same in each of them?

use super::build::{any_text, direct};
use super::read::{Is, Token, bare, tokens};
use rustc_hash::FxHashSet;
use std::path::{Path, PathBuf};

/// The text without its comments, by words. None if nobody can read it.
struct Words<'t>(&'t str, Vec<Token>, bool);

impl<'t> Words<'t> {
    fn new(text: &'t str) -> Self {
        let all = tokens(text);
        let is_read = all.is_ok();
        Words(text, all.into_iter().flatten().filter(|one| one.is != Is::Comment).collect(), is_read)
    }

    fn at(&self, at: usize) -> &'t str {
        self.1.get(at).map_or("", |one| &self.0[one.from..one.to])
    }

    fn are(&self, at: usize, words: &[&str]) -> bool {
        (at..).zip(words).all(|(at, word)| self.at(at) == *word)
    }

    /// Behind what this bracket closes.
    fn behind(&self, open: usize) -> usize {
        let mut depth = 0;
        for at in open..self.1.len() {
            depth += matches!(self.at(at), "(" | "[" | "{") as i32 - matches!(self.at(at), ")" | "]" | "}") as i32;
            if depth == 0 {
                return at + 1;
            }
        }
        self.1.len()
    }

    /// Does each bracket close, and each text? If not, nobody knows what stands in there.
    fn is_whole(&self) -> bool {
        let mut open = vec![];
        for at in 0..self.1.len() {
            match self.at(at) {
                "(" => open.push(")"),
                "[" => open.push("]"),
                "{" => open.push("}"),
                one @ (")" | "]" | "}") if open.pop() != Some(one) => return false,
                _ => {}
            }
        }
        let is_closed = |one: &str| !one.contains('"') || one.len() > 1 && one.trim_end_matches('#').ends_with('"');
        self.2 && open.is_empty() && self.1.last().is_none_or(|one| one.is != Is::Value || is_closed(&self.0[one.from..one.to]))
    }

    /// `#[cfg(test)] mod tests`: where the attribute in front of this `mod` begins.
    fn is_for_tests(&self, module: usize) -> bool {
        module >= 7 && self.are(module - 7, &["#", "[", "cfg", "(", "test", ")", "]"])
    }
}

/// `"..\x2fshelf.rs"` as the compiler reads it.
fn unescaped(text: &str) -> String {
    let (mut found, mut rest) = (String::new(), text);
    while let Some(at) = rest.find('\\') {
        found.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        let number = |from: usize, to: usize, behind: usize| {
            let one = rest.get(from..to).and_then(|one| u32::from_str_radix(&one.replace('_', ""), 16).ok()).and_then(char::from_u32);
            one.map(|one| (one, rest.get(behind..).unwrap_or("")))
        };
        let next = rest.chars().next();
        let long = if next == Some('x') { number(1, 3, 3) } else if rest.starts_with("u{") { rest.find('}').and_then(|end| number(2, end, end + 1)) } else { None };
        if let Some((one, behind)) = long {
            found.push(one);
            rest = behind;
            continue;
        }
        match next {
            Some('\n' | '\r') => rest = rest.trim_start(),
            Some(one) => {
                found.push(match one { 'n' => '\n', 't' => '\t', 'r' => '\r', '0' => '\0', other => other });
                rest = &rest[one.len_utf8()..];
            }
            None => {}
        }
    }
    found + rest
}

/// What such a value says: `"a"`, `r#"a"#`.
fn text_in(value: &str) -> Option<String> {
    let (front, rest) = value.split_once('"')?;
    let inner = rest.trim_end_matches('#').strip_suffix('"')?;
    Some(if front.contains('r') { inner.into() } else { unescaped(inner) })
}

/// The files that this one brings in, and the folders for them.
#[derive(Default)]
struct Brings {
    /// `mod shelf;`
    modules: FxHashSet<String>,
    /// Those that only tests have.
    for_tests: FxHashSet<String>,
    /// `mod outer {`
    areas: FxHashSet<String>,
    /// `#[path = ".."]`
    paths: FxHashSet<String>,
    /// `include!(..)`: that text stands right there, so all its names mean what they mean there.
    included: FxHashSet<String>,
}

impl Brings {
    /// `is_broken`: nobody can read this file properly. So this takes everything that may be a name in there.
    fn new(text: &str, is_broken: bool) -> Self {
        let words = Words::new(text);
        let mut all = Brings::default();
        let has_macros = (0..words.1.len()).any(|at| words.at(at) == "macro_rules");
        if is_broken || !words.is_whole() {
            let names: Vec<&str> = text.split(|one: char| !one.is_alphanumeric() && one != '_').filter(|one| !one.is_empty() && *one != "r").collect();
            all.modules = names.windows(2).filter(|one| one[0] == "mod").map(|one| one[1].to_string()).collect();
            all.areas = all.modules.clone();
            // Between any two quotes may be a text
            let quotes: Vec<usize> = text.match_indices('"').map(|one| one.0).collect();
            let between = quotes.windows(2).map(|two| &text[two[0] + 1..two[1]]).filter(|one| one.len() < 4096).flat_map(|one| [one.to_string(), unescaped(one)]);
            let closed = words.1.iter().filter(|one| one.is == Is::Value).filter_map(|one| text_in(&text[one.from..one.to]));
            all.included = between.chain(closed).collect();
        }
        for at in 0..words.1.len() {
            if words.at(at) == "mod" {
                let name = bare(words.at(at + 1)).to_string();
                match words.at(at + 2) {
                    ";" if words.is_for_tests(at) => drop(all.for_tests.insert(name)),
                    ";" => drop(all.modules.insert(name)),
                    "{" => drop(all.areas.insert(name)),
                    _ => {}
                }
            } else if words.at(at) == "path" && words.at(at + 1) == "=" {
                all.paths.extend(text_in(words.at(at + 2)));
            } else if words.are(at, &["include", "!"]) {
                all.included.extend((at + 2..words.behind(at + 2)).filter_map(|at| text_in(words.at(at))));
            }
        }
        // `m!("../src/shelf.rs")` with `#[path = $file] mod shelf;` in the macro
        if has_macros {
            all.included.extend(words.1.iter().filter(|one| one.is == Is::Value).filter_map(|one| text_in(&text[one.from..one.to])));
        }
        all.included.retain(|one| !one.is_empty() && !one.contains('\0'));
        all.paths.retain(|one| !one.is_empty() && !one.contains('\0'));
        all
    }

    /// Where the files lie that this one names. `mod outer { mod inner { mod shelf; } }`, or with `#[path = "folder"]` in front of `outer`.
    fn folders(&self, file: &Path) -> Vec<PathBuf> {
        let (mut todo, mut seen, mut found) = (vec![file.with_file_name(""), file.with_extension("")], FxHashSet::default(), vec![]);
        while let Some(one) = todo.pop() {
            if let Ok(real) = std::fs::canonicalize(&one) && real.is_dir() && seen.insert(real) {
                todo.extend(self.areas.iter().map(|name| one.join(name)));
                todo.extend(self.paths.iter().chain(&self.included).filter(|one| !one.starts_with('/')).flat_map(|name| there(&one, name)).filter(|one| one.is_dir()));
                found.push(one);
            }
        }
        found
    }

    /// The files, and whether their text gets put in right there.
    fn files(&self, file: &Path, package: &Path, with_tests: bool) -> Vec<(PathBuf, bool)> {
        let folders = self.folders(file);
        let modules = || self.modules.iter().chain(self.for_tests.iter().filter(|_| with_tests));
        let mut found = vec![];
        for folder in &folders {
            found.extend(modules().flat_map(|one| [folder.join(format!("{one}.rs")), folder.join(one).join("mod.rs")]).map(|one| (one, false)));
            found.extend(self.paths.iter().flat_map(|one| there(folder, one)).map(|one| (one, false)));
            found.extend(self.included.iter().flat_map(|one| there(folder, one)).map(|one| (one, true)));
        }
        // `concat!(env!("CARGO_MANIFEST_DIR"), "/src/shelf.rs")`
        found.extend(self.included.iter().map(|one| (direct(&package.join(one.trim_start_matches('/'))), true)));
        found.retain(|one| one.0.is_file());
        found
    }
}

/// `outer/../shelf.rs` is fine for the compiler even if there's no folder `outer`. So each `..` in front may only lead out of one like that.
fn there(folder: &Path, name: &str) -> Vec<PathBuf> {
    let mut found = vec![direct(&folder.join(name))];
    let mut rest = name;
    while let Some(one) = rest.strip_prefix("../") {
        rest = one.trim_start_matches('/');
        found.push(direct(&folder.join(rest)));
    }
    found
}

/// Every file that a crate with this one at the top may have. If it doesn't compile, nobody knows where a text or a block ends in there, so this takes
/// whatever has the right name.
pub fn may_have(source: &Path, package: &Path) -> FxHashSet<PathBuf> {
    let (mut found, mut todo): (FxHashSet<PathBuf>, _) = (FxHashSet::default(), vec![source.to_path_buf()]);
    while let Some(file) = todo.pop() {
        let Some(real) = std::fs::canonicalize(&file).ok().filter(|one| one.is_file()) else { continue };
        if found.contains(&real) {
            continue;
        }
        let text = any_text(&real);
        found.insert(real);
        if !text.contains('\0') {
            todo.extend(Brings::new(&text, true).files(&file, package, true).into_iter().map(|one| one.0));
        }
    }
    found
}

/// What this file, which isn't compiled here, brings into its own crate. Then: whether its text gets put in right there.
pub fn brings_in(file: &Path, package: &Path) -> Vec<(PathBuf, bool)> {
    let text = any_text(file);
    if text.contains('\0') { vec![] } else { Brings::new(&text, false).files(file, package, true) }
}

/// May this file give its crate macros, or other names for crates? Then what it brings in can mean something else.
pub fn gives_names(text: &str) -> bool {
    let words = Words::new(text);
    !words.2 || (0..words.1.len()).any(|at| words.at(at) == "macro_use" || words.are(at, &["macro_rules", "!", "$"]) || words.are(at, &["extern", "crate"]) && words.at(at + 3) == "as")
}

/// The names of all macros that this text has.
pub fn macros_in(text: &str) -> Vec<String> {
    let words = Words::new(text);
    (0..words.1.len()).filter(|at| words.are(*at, &["macro_rules", "!"])).map(|at| bare(words.at(at + 2)).to_string()).collect()
}

/// These mean the same in every crate, unless the project has one of its own with that name.
pub const MACROS: [&str; 34] = [
    "assert", "assert_eq", "assert_ne", "cfg", "column", "compile_error", "concat", "dbg", "debug_assert", "debug_assert_eq", "debug_assert_ne", "eprint", "eprintln", "format",
    "format_args", "include_bytes", "include_str", "is_x86_feature_detected", "line", "matches", "panic", "print", "println", "stringify", "thread_local", "todo", "try", "unimplemented",
    "unreachable", "vec", "write", "writeln", "macro_rules", "addr_of",
];
/// Whatever stands in a `cfg` and isn't one of these may be set in one crate and not in another one, as `test` is.
const SAME: [&str; 19] = [
    "not", "all", "any", "windows", "unix", "target_os", "target_arch", "target_family", "target_pointer_width", "target_endian", "target_feature", "target_env", "target_vendor",
    "target_has_atomic", "debug_assertions", "miri", "doc", "feature", "true",
];

/// A file and all that it brings in, as one of our crates has it.
pub struct Shared {
    pub files: Vec<PathBuf>,
    /// Something in there may mean something else in another crate.
    pub relies: bool,
}

/// `macros`: those that the project has anywhere, and in which file. `is_near`: the other crate belongs to the same package. If not, it may have other
/// features, another edition, and another package behind the same name. `is_linked`: it lies there under another name, so other files lie beside it.
pub fn shared(file: &Path, package: &Path, macros: &[(PathBuf, String)], is_near: bool, is_linked: bool) -> Shared {
    let (mut files, mut todo, mut relies) = (vec![], vec![(file.to_path_buf(), 0)], !is_near);
    let mut texts = vec![];
    while let Some((one, depth)) = todo.pop() {
        if files.contains(&one) {
            continue;
        }
        let text = any_text(&one);
        let brings = Brings::new(&text, false);
        // Included names are those of the file around it. And with `#[path]`, `mod inner;` in `shelf.rs` is `inner.rs` beside it, not `shelf/inner.rs`
        relies |= !brings.included.is_empty() || depth == 0 && !brings.modules.is_empty() && !one.ends_with("mod.rs");
        todo.extend(brings.files(&one, package, false).into_iter().map(|one| (one.0, depth + 1)));
        // What only tests have changes nothing for others, except with something that counts everywhere
        let mut tests = Brings { modules: brings.for_tests, areas: brings.areas, ..Brings::default() }.files(&one, package, false);
        let mut seen = FxHashSet::default();
        while let Some((test, _)) = tests.pop() {
            if !relies && seen.insert(test.clone()) {
                let text = any_text(&test);
                let words = Words::new(&text);
                relies |= !words.is_whole() || (0..words.1.len()).any(|at| COUNTS_EVERYWHERE.contains(&words.at(at)));
                tests.extend(Brings::new(&text, false).files(&test, package, true));
            }
        }
        files.push(one);
        texts.push((text, depth));
    }
    relies |= is_linked && (files.len() > 1 || texts.iter().any(|one| ["include_str", "include_bytes"].iter().any(|word| one.0.contains(word))));
    let own: FxHashSet<String> = texts.iter().flat_map(|one| macros_in(&one.0)).collect();
    let of_others: FxHashSet<&str> = macros.iter().filter(|one| !files.contains(&one.0)).map(|one| &*one.1).collect();
    relies |= texts.iter().any(|(text, depth)| relies_on_crate(text, *depth, &own, &of_others));
    Shared { files, relies }
}

/// In a module that only tests have, these still do something for the whole crate, or for the whole program.
const COUNTS_EVERYWHERE: [&str; 7] = ["impl", "no_mangle", "export_name", "link_section", "global_asm", "macro_export", "macro_use"];

impl Words<'_> {
    fn is_imported(&self, name: &str) -> bool {
        let ends = |at: usize| (at..self.1.len()).find(|at| self.at(*at) == ";").unwrap_or(self.1.len());
        (0..self.1.len()).filter(|at| self.at(*at) == "use").any(|at| (at..ends(at)).any(|at| self.at(at) == name))
    }
}

/// Does it name something of the crate around it, or ask for something that isn't the same everywhere? `depth`: how many files are around this one that
/// belong to it, so that `super` stays in there. `own`: the macros of all of them, `of_others`: those of all others.
fn relies_on_crate(text: &str, depth: usize, own: &FxHashSet<String>, of_others: &FxHashSet<&str>) -> bool {
    let words = Words::new(text);
    let (mut open, mut skip): (Vec<bool>, usize) = (vec![], 0);
    if !words.is_whole() {
        return true;
    }
    for at in 0..words.1.len() {
        if at < skip {
            continue;
        }
        match words.at(at) {
            // `#[cfg(test)] mod tests { .. }` and `#[cfg(test)] mod tests;`
            "#" if words.at(at + 7) == "mod" && words.is_for_tests(at + 7) => {
                skip = if words.at(at + 9) == "{" { words.behind(at + 9) } else { at + 10 };
                if (at..skip).any(|at| COUNTS_EVERYWHERE.contains(&words.at(at))) {
                    return true;
                }
            }
            "{" => open.push(at >= 2 && words.at(at - 2) == "mod"),
            "}" => drop(open.pop()),
            "crate" if words.at(at + 1) != ")" => return true, // not `pub(crate)`
            "super" if words.at(at + 1) == "::" => {
                let many = (0..).take_while(|more| words.are(at + 2 * more, &["super", "::"])).count();
                if many > depth + open.iter().filter(|one| **one).count() {
                    return true;
                }
            }
            "cfg" | "cfg_attr" if matches!(words.at(at + 1), "(" | "!") => {
                let from = at + 1 + (words.at(at + 1) == "!") as usize;
                // `cfg_attr(all(unix, test), ..)`: the condition ends at the first comma that isn't inside of something in there
                let mut end = from + 1;
                while words.at(at) == "cfg_attr" && end < words.1.len() && words.at(end) != "," {
                    end = if matches!(words.at(end), "(" | "[" | "{") { words.behind(end) } else { end + 1 };
                }
                let end = if words.at(at) == "cfg" { words.behind(from) } else { end };
                let is_same = |at: usize| words.1[at].is != Is::Word || SAME.contains(&words.at(at));
                if !(from..end.min(words.1.len())).all(is_same) {
                    return true;
                }
            }
            name if words.at(at + 1) == "!" && words.1[at].is == Is::Word && matches!(words.at(at + 2), "(" | "[" | "{") || words.are(at, &["macro_rules", "!"]) => {
                let name = bare(name);
                // `log::info!(..)` and `use log::info;` say where it comes from. But one that stands in front of `mod shared;` goes before what's imported,
                // and before one of its own that begins further down
                let is_path = at > 0 && words.at(at - 1) == "::";
                let is_known = own.contains(name) || words.is_imported(name) || MACROS.contains(&name);
                if !is_path && (of_others.contains(name) || !is_known) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_files() {
        let of = |text: &str| Brings::new(text, false).paths.into_iter().next().unwrap_or_default();
        for text in ["#[path = \"../a.rs\"] mod a;", "#[path =\t\"../a.rs\"] mod a;", "#[path=\r\n\"../a.rs\"] mod a;", "#[path /* \"b.rs\" */ = /* c */ \"../a.rs\"] mod a;", "#[path = r#\"../a.rs\"#] mod a;", "#[path = \"..\\x2fa\\u{2e}rs\"] mod a;", "#[cfg_attr(unix, path = \"../a.rs\")] mod a;"] {
            assert_eq!(of(text), "../a.rs", "{text}");
        }
        let included = |text: &str| Brings::new(text, false).included;
        assert!(included("include!(\"a.inc\");").contains("a.inc") && included("include!(concat!(env!(\"X\"), \"/a.inc\"));").contains("/a.inc") && included("fn a() { b(\"a.rs\") }").is_empty());
        assert!(included("macro_rules! m { ($p:literal) => { #[path = $p] mod a; } } m!(\"a.rs\");").contains("a.rs") && included("fn a() { \"b.rs\" ").contains("b.rs"));
    }

    /// Each of them has another question about a text, and for one that nobody can read there has to be an answer that's never wrong.
    #[test]
    fn a_text_that_nobody_can_read_may_say_anything() {
        let deep = |many: usize| format!("fn a() {{ {}{} }}", "(".repeat(many), ")".repeat(many));
        for (many, is_read) in [(499, true), (500, false)] {
            let text = deep(many);
            let read = super::super::read::read("a.rs", &text);
            assert_eq!((read.unread.is_none(), read.functions.len(), read.text.is_empty()), (is_read, is_read as usize, !is_read));
            assert_eq!(super::super::read::has_no_word(&text, &["debug_assert"]), is_read);
            assert_eq!(super::super::read::repeated(&text), if is_read { vec![] } else { vec![(0, text.len())] });
            assert_eq!((Words::new(&text).is_whole(), gives_names(&text)), (is_read, !is_read));
            assert_eq!(relies_on_crate(&text, 0, &FxHashSet::default(), &FxHashSet::default()), !is_read);
        }
    }

    #[test]
    fn what_stands_alone() {
        let (none, nobody, others) = (FxHashSet::default(), FxHashSet::default(), FxHashSet::from_iter(["println", "info", "m"]));
        let relies = |text: &str| relies_on_crate(text, 0, &macros_in(text).into_iter().collect(), &nobody);
        for text in ["fn a() {} fn b() { a(); println!(\"{}\", vec![1].len()) }", "pub(crate) fn a() {} mod b { use super::a; fn c() { a() } }", "#[cfg(windows)] fn a() {} #[cfg(not(windows))] fn a() {}", "#[cfg(feature = \"b\")] fn a() {}",
            "#[cfg(test)] mod tests { use crate::hook; #[test] fn a() { hook() } }", "macro_rules! m { () => { 1 } } fn a() -> u8 { m!() }", "use log::info; fn a() { info!(\"\") }", "fn a() { log::info!(\"\") }"] {
            assert!(!relies(text), "{text}");
        }
        for text in ["fn a() { crate::b() }", "fn a() { super::b() }", "mod b { fn a() { super::super::b() } }", "#[cfg(test)] fn a() {} #[cfg(not(test))] fn a() {}", "fn a() { if cfg!(test) {} }", "#[cfg_attr(test, path = \"b.rs\")] mod a;", "#[cfg_attr(all(unix, test), path = \"b.rs\")] mod a;",
            "#[cfg(test)] mod tests { #[no_mangle] extern \"C\" fn a() {} }",
            "#[cfg(test)] mod tests { impl Drop for super::A { fn drop(&mut self) {} } }", "fn a() { hook!() }", "fn a() { env!(\"A\"); }", "fn a() { module_path!(); }", "#[cfg(loud)] fn a() {}", "fn a() {"] {
            assert!(relies(text), "{text}");
        }
        assert!(!relies("#[cfg_attr(all(unix, windows), path = \"b.rs\")] mod a;") && relies_on_crate("fn a() { println!() }", 0, &none, &others));
        for text in ["use log::info; fn a() { info!(\"\") }", "fn a() { m!() } macro_rules! m { () => { 1 } }"] {
            assert!(relies_on_crate(text, 0, &macros_in(text).into_iter().collect(), &others), "{text}");
        }
        assert!(!relies_on_crate("use super::a; fn b() { a() }", 1, &none, &nobody));
    }
}
