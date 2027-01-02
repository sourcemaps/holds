//! What only the compiler can say gets asked in a copy of the project: links to all of its files, and real files where something is put in. Everything goes
//! into the line where it belongs, so no line moves.
//! - A pattern such as `Some(1..=MOST)` becomes a function that says yes or no.
//! - `#[deprecated]` makes the compiler name everybody who uses a function or a type, through all imports, macros and new names.
//! - What a constant is set to becomes a function, because the compiler would only leave its result.

use super::build::{Copy, text_of};
use super::plan::hash;
use super::read::{Code, Function, IsSet, Item, Line, Part, Read, bare};
use super::super::On;
use crate::core::lines::{Bound, Pattern};
use crate::lang::walk;
use rustc_hash::{FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum What {
    /// The line at this place in the list that it came from.
    Line(usize),
    /// The constant at this place in the file.
    Value(usize),
    /// In front of what stands at this byte of the file.
    Mark(usize),
}

/// Something that was put into a file.
#[derive(PartialEq, Debug)]
struct Spot {
    file: usize,
    what: What,
    /// Where, in bytes of the file, and from where to where it goes in the copy.
    at: usize,
    from: usize,
    to: usize,
}

#[derive(PartialEq, Default)]
pub struct Texts {
    spots: Vec<Spot>,
    /// The files that are another one in the copy.
    all: FxHashMap<PathBuf, String>,
}

/// The names of what we put in. Nobody in this crate may have one that begins like this.
pub fn first_letters(reads: &[&Read]) -> String {
    let mut name = "__holds_".to_string();
    while reads.iter().any(|one| one.text.contains(&name)) {
        name.push('_');
    }
    name
}

/// Puts everything in. `more`: the file, the byte where it goes, what it is, and its text.
pub fn texts(files: &[PathBuf], reads: &[Arc<Read>], mut more: Vec<(usize, usize, What, String)>) -> Texts {
    more.sort_by_key(|one| (one.0, one.1));
    let mut made = Texts::default();
    let mut rest = &more[..];
    while let Some(file) = rest.first().map(|one| one.0) {
        let (here, others) = rest.split_at(rest.partition_point(|one| one.0 == file));
        let (old, mut new, mut done) = (&reads[file].text, String::new(), 0);
        for (_, at, what, text) in here {
            new += &old[done..*at];
            let from = new.len();
            new += text;
            made.spots.push(Spot { file, what: what.clone(), at: *at, from, to: new.len() });
            done = *at;
        }
        made.all.insert(files[file].clone(), new + &old[done..]);
        rest = others;
    }
    made
}

impl Texts {
    /// Has this file something of ours in it?
    pub fn has(&self, file: &Path) -> bool {
        self.all.contains_key(file)
    }

    pub fn text(&self, file: &Path) -> Option<&String> {
        self.all.get(file)
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    /// What stands at this byte of the copy: something of ours, or the byte in the real file.
    pub fn at(&self, file: usize, byte: usize) -> Result<usize, &What> {
        let before = self.spots.iter().filter(|one| one.file == file && one.from <= byte);
        let mut back = byte;
        for one in before {
            if byte < one.to {
                return Err(&one.what);
            }
            back = one.at + byte - one.to;
        }
        Ok(back)
    }

    /// The constant that has this byte of the real file in its value, if that stands in a function of ours, too.
    pub fn value_around(&self, file: usize, byte: usize) -> Option<&What> {
        let is_value = |one: &&Spot| one.file == file && matches!(one.what, What::Value(_));
        let begin = self.spots.iter().filter(is_value).rfind(|one| one.at <= byte)?;
        self.spots.iter().filter(is_value).any(|one| one.what == begin.what && one.at > byte).then_some(&begin.what)
    }

    /// Brings the copy in `folder` up to date. It's one of the folder that all of these files lie in, and the one where the compiler runs.
    /// Every folder with code in it is a real one there, because `../more.rs` leads out of the copy behind a link. What isn't UTF-8 stays as it is, or nobody
    /// would hear that it doesn't compile.
    pub fn write(&self, folder: &Path, runs_in: &Path, files: &[PathBuf]) -> std::io::Result<Copy> {
        let of = runs_in.ancestors().find(|one| self.all.keys().all(|file| file.starts_with(one))).unwrap_or(Path::new("/"));
        let mut real: FxHashSet<&Path> = FxHashSet::default();
        real.extend(self.all.keys().chain(files).flat_map(|one| one.ancestors().skip(1).take_while(|one| one.starts_with(of))));
        self.fill(of, folder, &real)?;
        let mut all: Vec<_> = self.all.iter().collect();
        all.sort();
        Ok(Copy { folder: folder.into(), of: of.into(), mark: hash(format!("{all:?}").as_bytes()) })
    }

    fn fill(&self, from: &Path, to: &Path, real: &FxHashSet<&Path>) -> std::io::Result<()> {
        let remove = |path: &Path| match path.symlink_metadata() {
            Ok(one) if one.is_dir() => std::fs::remove_dir_all(path),
            Ok(_) => std::fs::remove_file(path),
            Err(_) => Ok(()),
        };
        if !to.symlink_metadata().is_ok_and(|one| one.is_dir()) {
            remove(to)?;
            std::fs::create_dir_all(to)?;
        }
        let mut names = FxHashSet::default();
        for one in std::fs::read_dir(from)?.flatten().filter(|one| one.file_name() != "target" && one.file_name() != ".git") {
            let (path, copy) = (one.path(), to.join(one.file_name()));
            if to.starts_with(&path) {
                continue; // that's where the copies are
            }
            names.insert(one.file_name());
            if real.contains(&*path) {
                self.fill(&path, &copy, real)?;
            } else if let Some(text) = self.all.get(&path).filter(|one| !one.contains(char::REPLACEMENT_CHARACTER) || text_of(&path).is_some()) {
                if !copy.symlink_metadata().is_ok_and(|one| one.is_file()) || walk::read(&copy).ok().as_deref() != Some(text.as_bytes()) {
                    remove(&copy)?;
                    std::fs::write(&copy, text)?;
                }
            } else if std::fs::read_link(&copy).ok().as_ref() != Some(&path) {
                remove(&copy)?;
                std::os::unix::fs::symlink(&path, &copy)?;
            }
        }
        for one in std::fs::read_dir(to)?.flatten().filter(|one| !names.contains(&one.file_name())) {
            remove(&one.path())?;
        }
        Ok(())
    }
}

/// `{note}` comes back in what the compiler says.
pub fn mark(note: &str) -> String {
    format!("#[deprecated(note = {note:?})] ")
}

/// The type with the name of what the `impl` is about for `Self`.
fn plain_type(code: Code<'_>, part: Part, one: &Function) -> String {
    let text = code.plain(part);
    let Some(own) = &one.own else { return text };
    let own = code.plain(own.ty);
    let is_name = |sign: Option<char>| sign.is_some_and(|sign| sign.is_alphanumeric() || sign == '_');
    let (mut out, mut done) = (String::new(), 0);
    for (at, _) in text.match_indices("Self").filter(|(at, _)| !is_name(text[..*at].chars().next_back()) && !is_name(text[at + 4..].chars().next())) {
        let is_path = text[at + 4..].trim_start().starts_with("::");
        let of = one.own.and_then(|one| one.of).filter(|_| is_path).map_or(String::new(), |of| format!(" as {}", code.plain(of)));
        out += &text[done..at];
        out += &if is_path { format!("<{own}{of}>") } else { format!("({own})") };
        done = at + 4;
    }
    out + &text[done..]
}

/// A function that says whether the line fits, as another one beside it. `name`: what it's called.
pub fn check(read: &Read, one: &Function, is_set: IsSet<'_>, line: &Line, pattern: &Pattern, name: &str) -> String {
    let code = read.code();
    let short = &one.short;
    let own_name = |(at, input): (usize, &super::read::Input)| match &*input.name {
        "" => format!("{name}_{at}"),
        own if own == "self" || own == bare(short) => format!("{name}_{own}"),
        own => raw(own),
    };
    let names: Vec<String> = one.inputs.iter().enumerate().map(own_name).collect();
    let ty = |input: &super::read::Input| input.receiver.as_ref().map_or_else(|| plain_type(code, input.ty, one), |receiver| {
        receiver.replace("Self", &format!("({})", one.own.map_or(String::new(), |own| code.plain(own.ty))))
    });
    let is_kept: Vec<bool> = one.inputs.iter().map(|one| read.is_kept(one, is_set) != Some(false)).collect();
    let inputs: Vec<String> = std::iter::zip(&names, &one.inputs).enumerate().filter(|one| is_kept[one.0]).map(|(_, (name, input))| format!("{name}: {}", ty(input))).collect();
    let all = names.iter().enumerate().filter(|one| is_kept[one.0]).map(|one| one.1.as_str()).collect::<Vec<_>>().join(", ");
    let lifetimes: Vec<String> = [one.own.map_or((0, 0), |one| one.lifetimes), one.lifetimes].into_iter().filter(|one| one.0 < one.1).map(|one| code.plain(one).trim().trim_end_matches(',').to_string()).filter(|one| !one.is_empty()).collect();
    let bounds: Vec<String> = [one.own.map_or((0, 0), |one| one.bounds), one.bounds].into_iter().filter(|one| one.0 < one.1).map(|part| plain_type(code, part, one).trim().trim_end_matches(',').to_string()).filter(|one| !one.is_empty()).collect();
    let where_clause = if bounds.is_empty() { String::new() } else { format!(" where {}", bounds.join(", ")) };
    let (value, end) = match line.on {
        On::Answer => {
            let callee = match &one.own {
                Some(own) => format!("<{}{}>::{short}", code.plain(own.ty), own.of.map_or(String::new(), |of| format!(" as {}", code.plain(of)))),
                None if one.is_nested => short.clone(),
                None => format!("self::{short}"),
            };
            let call = format!("{callee}({all})");
            let call = if one.is_unsafe { format!("unsafe {{ {call} }}") } else { call };
            (if one.is_async { awaited(&call, name) } else { call }, format!("{name}_core::mem::forget({name}_value);"))
        }
        On::Input(at) => {
            let own = &names[at];
            let rest = line.value.trim_start_matches('*');
            let stars = &line.value[..line.value.len() - rest.len()];
            let fields = rest.split_once('.').map_or(String::new(), |one| format!(".{}", one.1));
            (format!("&({stars}{own}{fields})"), format!("{name}_core::mem::forget(({all},));"))
        }
    };
    let own = one.own.map(|own| code.plain(own.ty));
    let pattern = rendered(pattern, own.as_deref(), one.is_nested);
    let is_so = format!("match {}{name}_value {{ {pattern} => true, _ => false }}", if line.on == On::Answer { "&" } else { "" });
    // `::core` means something else in the edition of 2015
    format!(
        " #[allow(warnings)] #[inline(never)] fn {name}<{}>({}) -> bool{where_clause} {{ extern crate core as {name}_core; let {name}_value = {value}; let {name}_so = {is_so}; {end} {name}_so }}",
        lifetimes.join(", "), inputs.join(", ")
    )
}

/// What it gives in the end, however often it has to be asked.
fn awaited(call: &str, name: &str) -> String {
    let next = format!("{name}_core::future::Future::poll({name}_task.as_mut(), &mut {name}_core::task::Context::from_waker({name}_core::task::Waker::noop()))");
    format!("{{ let mut {name}_task = {name}_core::pin::pin!({call}); loop {{ if let {name}_core::task::Poll::Ready({name}_value) = {next} {{ break {name}_value }} }} }}")
}

/// These can only be the name of something with `r#` in front.
pub const WORDS: [&str; 35] = [
    "as", "async", "await", "break", "const", "continue", "dyn", "else", "enum", "extern", "fn", "for", "gen", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "static", "struct", "trait", "try", "type", "unsafe", "use", "where", "while", "yield",
];

fn raw(name: &str) -> String {
    if WORDS.contains(&name) { format!("r#{name}") } else { name.into() }
}

/// `own`: what `Self` is. A name that stands alone would be a new variable if nothing is called like that, and everything would fit. With `self::` in front
/// of it, the compiler says that there's no such thing. In the body of a function, that way doesn't lead to it.
fn rendered(pattern: &Pattern, own: Option<&str>, is_nested: bool) -> String {
    let path = |all: &[String], is_alone: bool| match all {
        [one] if is_alone && !is_nested && !["None", "Some", "Ok", "Err"].contains(&&**one) => format!("self::{one}"),
        [first, rest @ ..] if first == "Self" && own.is_some() => format!("<{}>::{}", own.unwrap_or(""), rest.join("::")),
        all => all.join("::"),
    };
    let bound = |one: &Bound| if let Bound::Name(name) = one { path(name, true) } else { one.to_string() };
    let end = |one: &Option<Bound>| one.as_ref().map_or(String::new(), bound);
    let all = |all: &[Pattern], between: &str| all.iter().map(|one| rendered(one, own, is_nested)).collect::<Vec<_>>().join(between);
    match pattern {
        Pattern::Any => "_".into(),
        Pattern::One(one) => bound(one),
        Pattern::Range(low, high, whole) => format!("{}{}{}", end(low), if *whole { "..=" } else { ".." }, end(high)),
        Pattern::Named(name, None) => path(name, true),
        Pattern::Named(name, Some(inside)) => format!("{}({})", path(name, false), all(inside, ", ")),
        Pattern::Tuple(inside) => format!("({},)", all(inside, ", ")),
        Pattern::Or(inside) => all(inside, " | "),
    }
}

/// Whether the pattern has a name in it that could be a new variable, although it stands in the body of a function.
pub fn has_lone_name(pattern: &Pattern) -> bool {
    match pattern {
        Pattern::One(Bound::Name(name)) | Pattern::Named(name, None) => name.len() == 1 && name[0] != "None",
        Pattern::Named(_, Some(all)) | Pattern::Tuple(all) | Pattern::Or(all) => all.iter().any(has_lone_name),
        _ => false,
    }
}

/// What goes in front of and behind the value of a constant. What stood there is now in a function of its own, and the constant gets the same text again.
/// Somebody unknown gets the value there: if it was just gone, its closures would be fine, because nobody could ever call them.
pub fn function_of(read: &Read, one: &Item, name: &str) -> [(usize, String); 2] {
    let code = read.code();
    let ty = code.plain(one.ty);
    let (from, to) = (code.token(one.value.0).from, code.token(one.value.1).from);
    [(from, format!("{{ #[allow(warnings)] fn {name}(keep: fn(&{ty})) {{ let one: {ty} = ")), (to, format!("; keep(&one) }} {} }}", code.plain(one.value)))]
}
