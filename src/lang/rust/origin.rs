//! Which use of a macro has written a function. The compiled program only says where the text of the macro stands, and that's the same for all of its uses.
//! But the compiler keeps where each piece of code comes from, and says so when it's asked for its trees. That takes another run, so nobody asks for it
//! unless the text leaves a choice. What this can't tell stays open: a wrong guess would say of one function what another one does.

use super::build::{How, MADE};
use super::units::DEBUG;
use super::watch::Watched;
use crate::core::saved::{keep_text, kept_text};
use crate::lang::walk;
use rustc_hash::FxHashMap;
use std::collections::BTreeMap;
use std::io::{BufRead, Read};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

/// The use that everything else comes from: its file as the compiler calls it, and its line.
pub type Origin = (String, u32);

/// By the path of a function or closure in its crate, such as `shelf::{impl#1}::get`.
#[derive(Default)]
pub struct Origins {
    /// The first digits of the number that the compiler gives to the crate.
    id: String,
    mark: u64,
    all: FxHashMap<String, Option<Origin>>,
}

impl Origins {
    /// Asks the compiler, if nobody has done that since the crate was compiled. Nothing: it doesn't say.
    pub fn new(how: &How<'_>) -> Option<Self> {
        // Each compilation empties this folder
        let text = kept_text(&how.pieces().join("origins")).or_else(|| ask(how, &AtomicBool::new(false)))?;
        let mut lines = text.lines();
        let mut found = Origins { id: lines.next()?.into(), mark: super::plan::hash(text.as_bytes()), all: FxHashMap::default() };
        for one in lines {
            let mut parts = one.split('\t');
            let (path, file) = (parts.next()?, parts.next()?);
            let origin = parts.next()?.parse().ok().map(|line| (file.to_string(), line));
            // If two have the same path, nobody can tell them apart
            found.all.entry(path.into()).and_modify(|old| *old = old.take().filter(|old| Some(old) == origin.as_ref())).or_insert(origin);
        }
        Some(found)
    }

    /// Where the macro is used that has written this one.
    pub fn of(&self, path: &Defined) -> Option<&Origin> {
        self.is_own(path).then(|| self.all.get(&path.path))?.and_then(Option::as_ref)
    }

    /// The same for a function with a name of C's, which has no path. Nothing: nobody is called so here, or several from different places.
    pub fn named(&self, name: &str) -> Option<&Origin> {
        let mut all = self.all.iter().filter(|one| one.0.rsplit("::").next() == Some(name)).map(|one| one.1);
        let first = all.next()?;
        all.all(|one| one == first).then(|| first.as_ref())?
    }

    /// Another number for other origins.
    pub fn mark(&self) -> u64 {
        self.mark
    }

    /// Does it belong to the crate that this is about? Others can have the same name.
    pub fn is_own(&self, path: &Defined) -> bool {
        format!("{:016x}", path.id).starts_with(&self.id)
    }
}

/// What to ask the compiler besides, while it builds this crate: its trees, if they were needed the last time. They take longer than all the rest. `is_over`: nobody needs them any more, because something in there doesn't compile.
pub fn ask_early(how: &How<'_>, is_over: &AtomicBool) {
    if asked_before(how).is_file() {
        ask(how, is_over);
    }
}

/// Then the next build doesn't ask early either.
pub fn not_needed(how: &How<'_>) {
    let _ = std::fs::remove_file(asked_before(how));
}

/// It's there if the trees of this build were needed.
fn asked_before(how: &How<'_>) -> PathBuf {
    how.pieces().with_extension("asks")
}

fn ask(how: &How<'_>, is_over: &AtomicBool) -> Option<String> {
    let folder = how.pieces();
    let ask = |what: &str, name: &str| {
        let (out, mut command) = (folder.join(name), how.again()?);
        command.args([&format!("-Zunpretty={what}"), "-Zverbose-internals", "-o"]).arg(&out);
        let done = Watched::writing(&[&out], &|| how.size_of_sources()).until(is_over).output(&mut command);
        // It still can be read. Nobody finds it any more, whatever happens next
        let file = walk::open(&out).ok().filter(|_| done.is_ok_and(|one| one.status.success()));
        let _ = std::fs::remove_file(&out);
        file
    };
    let mut marks = vec![];
    ask("expanded,hygiene", "marks")?.take(MADE).read_to_end(&mut marks).ok()?;
    let marks = String::from_utf8_lossy(&marks);
    // That's the whole crate after all macros, with each place where one of them was used. So where it's the same, the trees say the same about the functions: after a change somewhere else, and in a debug build, where nearly always
    // only a `true` stands for a `false` in each `debug_assert!`
    let (number, shared) = (format!("{:016x}", super::plan::hash(without_answers(&marks).as_bytes())), how.kept.join("ir").join(format!("{}.origins", how.call.stem)));
    let known = kept_text(&shared).and_then(|one| Some(one.strip_prefix(&number)?.strip_prefix('\n')?.to_string()));
    let text = known.or_else(|| {
        let _ = std::fs::write(asked_before(how), "");
        // The tree has a hundred times as much text as the source, so it isn't read as a whole
        let text = digest(&marks, ask("hir-tree", "tree")?).ok()?;
        // The debug build comes later, and looks for the other one's
        let _ = if how.is_debug { Ok(()) } else { keep_text(how.kept, &shared, &format!("{number}\n{text}")) };
        Some(text)
    })?;
    let _ = keep_text(how.kept, &folder.join("origins"), &text);
    Some(text)
}

/// The same for each `true` and `false`.
fn without_answers(text: &str) -> String {
    let is_part = |one: u8| one.is_ascii_alphanumeric() || one == b'_';
    let (mut out, mut from) = (String::with_capacity(text.len()), 0);
    for (at, word) in text.match_indices("true").chain(text.match_indices("false")).collect::<BTreeMap<_, _>>() {
        let (before, behind) = (at.checked_sub(1).map(|one| text.as_bytes()[one]), text.as_bytes().get(at + word.len()).copied());
        if !before.is_some_and(is_part) && !behind.is_some_and(is_part) {
            out += &text[from..at];
            out += "either";
            from = at + word.len();
        }
    }
    out + &text[from..]
}

/// A line for each function that a macro has written: its path, the file and the line. `marks`: what the compiler says about macros. `tree`: all that there is.
fn digest(marks: &str, mut tree: impl BufRead) -> std::io::Result<String> {
    // `call_site` of each use of a macro, and for each mark on the code the use that has made it
    let marks = marks.rfind("\nHygieneData {").map_or("", |at| &marks[at..]);
    let (mut uses, mut outer): (Vec<Option<(Origin, usize)>>, Vec<Option<usize>>) = (vec![], vec![]);
    let mut part = "";
    for line in marks.lines() {
        if line.starts_with("    ") && !line.starts_with("     ") {
            part = line.trim_start().split(':').next().unwrap_or("");
        } else if part == "local_expn_data" && (line == "        Some(" || line == "        None,") {
            uses.push(None);
        } else if part == "local_expn_data" && let Some(at) = line.strip_prefix("                call_site: ") {
            uses.last_mut().into_iter().for_each(|one| *one = place(at));
        } else if part == "syntax_context_data" && line == "        SyntaxContextData {" {
            outer.push(None);
        } else if part == "syntax_context_data" && let Some(at) = line.strip_prefix("            outer_expn: crate0::{{expn") {
            outer.last_mut().into_iter().for_each(|one| *one = at.split('}').next().and_then(|one| one.parse().ok()));
        }
    }
    let origin = |mut mark: usize| {
        for _ in 0..1000 {
            let ((file, line), next) = uses.get((*outer.get(mark)?)?)?.as_ref()?;
            if *next == 0 {
                return Some(format!("{file}\t{line}"));
            }
            mark = *next;
        }
        None
    };
    // The place of an item stands as deep as its name, and that comes before it. The same goes for a closure
    let (mut id, mut out) = (String::new(), String::new());
    let mut open: Vec<(usize, &str, String)> = vec![];
    let (mut wants_name, mut bytes) = (false, vec![]);
    while tree.read_until(b'\n', &mut bytes)? > 0 {
        let line = String::from_utf8_lossy(bytes.trim_ascii_end());
        let text = line.trim_start();
        let depth = line.len() - text.len();
        let name = || text.split_once(": DefId(0:").and_then(|one| one.1.split_once(" ~ ")?.1.split_once(']')).map(|(id, path)| (id, path.trim_end_matches([',', ')']).trim_start_matches("::")));
        if text.starts_with("node: ") && text.ends_with('(') {
            wants_name = !text.starts_with("node: Crate(");
        } else if wants_name && text.starts_with("owner_id: ") {
            wants_name = false;
            if let Some((own, path)) = name() {
                own.split_once('[').into_iter().for_each(|one| id = one.1.into());
                open.push((depth, "span: ", path.into()));
            }
        } else if text.starts_with("def_id: ") && text.contains("::{closure#") {
            open.extend(name().filter(|one| one.1.ends_with('}')).map(|one| (depth, "fn_decl_span: ", one.1.into())));
        } else if text.contains("span: ") && let Some(at) = open.iter().rposition(|one| one.0 == depth && text.starts_with(one.1)) {
            let (_, what, path) = open.swap_remove(at);
            let mark = place(&text[what.len()..]).map_or(0, |one| one.1);
            if mark > 0 {
                out += &format!("{path}\t{}\n", origin(mark).unwrap_or("\t".into()));
            }
        }
        bytes.clear();
    }
    Ok(format!("{id}\n{out}"))
}

/// `src/lib.rs:5:1: 10:2 (#0),`: the file, the line, and the mark.
fn place(text: &str) -> Option<(Origin, usize)> {
    let (place, mark) = text.trim_end_matches(',').strip_suffix(')')?.rsplit_once(" (#")?;
    let mut begin = place.rsplit_once(": ")?.0.rsplitn(3, ':');
    let line = begin.nth(1)?.parse().ok()?;
    Some(((begin.next()?.into(), line), mark.parse().ok()?))
}

/// Where a function stands for the compiler: its crate, the number of that, and the path in there. Nothing of what it's generic about is in it.
#[derive(Debug, PartialEq, Clone)]
pub struct Defined {
    pub name: String,
    pub id: u64,
    pub path: String,
}

impl Defined {
    /// From the name that it has in the compiled program: `_RNvMs_NtCs1234_5shelf3boxNtB4_4Book3get` is `box::{impl#1}::get` in `shelf`.
    pub fn new(symbol: &str) -> Option<Self> {
        let text = symbol.trim_start_matches(DEBUG).strip_prefix("_R")?;
        let mut names = Names { text: text.as_bytes(), at: 0, depth: 0 };
        names.path()
    }

    /// The function around a closure.
    pub fn around(&self) -> Option<Self> {
        let (path, last) = self.path.rsplit_once("::")?;
        last.starts_with("{closure").then(|| Defined { path: path.into(), ..self.clone() })
    }
}

/// Reads names of the version that `-Csymbol-mangling-version=v0` writes.
struct Names<'a> {
    text: &'a [u8],
    at: usize,
    depth: usize,
}

impl Names<'_> {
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
        let mut all = 0u64;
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

    /// Which one it is of those with the same name.
    fn which(&mut self) -> Option<u64> {
        if self.eat(b's') { self.number()?.checked_add(1) } else { Some(0) }
    }

    fn word(&mut self) -> Option<String> {
        let is_coded = self.eat(b'u');
        let begin = self.at;
        while self.text.get(self.at).is_some_and(u8::is_ascii_digit) && !(self.at > begin && self.text[begin] == b'0') {
            self.at += 1;
        }
        let length: usize = std::str::from_utf8(&self.text[begin..self.at]).ok()?.parse().ok()?;
        self.eat(b'_');
        let text = std::str::from_utf8(self.text.get(self.at..self.at.checked_add(length)?)?).ok()?;
        self.at += length;
        if !is_coded {
            return Some(text.into());
        }
        // Letters that aren't in ASCII. Whoever can read whole names can read this one, too
        let shown = format!("{:#}", rustc_demangle::try_demangle(&format!("_RNvC1au{length}_{text}")).ok()?);
        shown.strip_prefix("a::").map(String::from)
    }

    /// Does the same at the place that this points to.
    fn back<T>(&mut self, read: impl Fn(&mut Self) -> Option<T>) -> Option<T> {
        let from = self.at - 1;
        let to = usize::try_from(self.number()?).ok().filter(|to| *to < from)?;
        let behind = std::mem::replace(&mut self.at, to);
        let found = self.deeper(read);
        self.at = behind;
        found
    }

    fn deeper<T>(&mut self, read: impl Fn(&mut Self) -> Option<T>) -> Option<T> {
        self.depth += 1;
        let found = if self.depth < 200 { read(self) } else { None };
        self.depth -= 1;
        found
    }

    fn path(&mut self) -> Option<Defined> {
        self.deeper(|all| match all.next()? {
            b'C' => {
                let id = all.which()?;
                Some(Defined { id, name: all.word()?, path: String::new() })
            }
            b'N' => {
                let kind = all.next()?;
                let around = all.path()?;
                let (which, name) = (all.which()?, all.word()?);
                let name = match kind {
                    b'C' => format!("{{closure#{which}}}"),
                    b'k' => format!("{{constant#{which}}}"),
                    _ if which > 0 => format!("{name}#{which}"),
                    _ => name,
                };
                Some(around.with(&name))
            }
            kind @ (b'M' | b'X') => {
                let which = all.which()?;
                let around = all.path()?;
                all.kind()?;
                if kind == b'X' {
                    all.path()?;
                }
                Some(around.with(&format!("{{impl#{which}}}")))
            }
            b'Y' => {
                all.kind()?;
                all.path()
            }
            b'I' => {
                let found = all.path()?;
                all.until_end(Self::given)?;
                Some(found)
            }
            b'B' => all.back(Self::path),
            _ => None,
        })
    }

    fn until_end(&mut self, read: impl Fn(&mut Self) -> Option<()>) -> Option<()> {
        while !self.eat(b'E') {
            read(self)?;
        }
        Some(())
    }

    /// What stands between angles.
    fn given(&mut self) -> Option<()> {
        if self.eat(b'L') { self.number().map(drop) } else if self.eat(b'K') { self.value() } else { self.kind() }
    }

    fn binder(&mut self) -> Option<()> {
        if self.eat(b'G') { self.number().map(drop) } else { Some(()) }
    }

    fn kind(&mut self) -> Option<()> {
        self.deeper(|all| match all.next()? {
            b'R' | b'Q' => {
                if all.eat(b'L') {
                    all.number()?;
                }
                all.kind()
            }
            b'P' | b'O' | b'S' => all.kind(),
            b'A' => all.kind().and_then(|_| all.value()),
            b'T' => all.until_end(Self::kind),
            b'F' => {
                all.binder()?;
                all.eat(b'U');
                if all.eat(b'K') && !all.eat(b'C') {
                    all.word()?;
                }
                all.until_end(Self::kind)?;
                all.kind()
            }
            b'D' => {
                all.binder()?;
                all.until_end(|all| {
                    all.path()?;
                    while all.eat(b'p') {
                        all.word()?;
                        all.kind()?;
                    }
                    Some(())
                })?;
                all.eat(b'L').then(|| all.number()).flatten().map(drop)
            }
            b'B' => all.back(Self::kind),
            one if one.is_ascii_lowercase() => Some(()),
            _ => {
                all.at -= 1;
                all.path().map(drop)
            }
        })
    }

    fn value(&mut self) -> Option<()> {
        self.deeper(|all| match all.next()? {
            b'p' => Some(()),
            b'B' => all.back(Self::value),
            b'R' | b'Q' => all.value(),
            b'A' | b'T' => all.until_end(Self::value),
            b'V' => {
                all.path()?;
                match all.next()? {
                    b'U' => Some(()),
                    b'T' => all.until_end(Self::value),
                    b'S' => all.until_end(|all| {
                        all.which()?;
                        all.word()?;
                        all.value()
                    }),
                    _ => None,
                }
            }
            one if one.is_ascii_lowercase() => {
                all.eat(b'n');
                while all.text.get(all.at).is_some_and(|one| one.is_ascii_hexdigit()) {
                    all.at += 1;
                }
                all.eat(b'_').then_some(())
            }
            _ => None,
        })
    }
}

impl Defined {
    fn with(self, name: &str) -> Self {
        let path = if self.path.is_empty() { name.into() } else { format!("{}::{name}", self.path) };
        Defined { path, ..self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_of_c_is_found_without_its_path() {
        let at = |line| Some(("a.rs".to_string(), line));
        let all = [("user::one", at(1)), ("user::two", at(2)), ("more::two", at(3)), ("user::three", at(4)), ("more::three", at(4)), ("four", None)];
        let origins = Origins { id: String::new(), mark: 0, all: all.map(|(path, origin)| (path.to_string(), origin)).into_iter().collect() };
        for (name, wanted) in [("one", Some(1)), ("two", None), ("three", Some(4)), ("four", None), ("ne", None), ("user", None)] {
            assert_eq!(origins.named(name).map(|one| one.1), wanted, "{name}");
        }
    }
}
