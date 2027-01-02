//! The language part for C: `clang` compiles each file to LLVM IR, `crate::llvm` reads that, and the text says where the lines with `holds:` stand.

mod another;
mod beyond;
mod build;
mod calls;
mod clang;
mod declared;
mod exact;
mod far;
mod flat;
mod kinds;
mod later;
mod leads;
mod list;
mod listed;
mod lives;
mod make;
mod names;
mod options;
mod order;
mod sequence;
mod source;
mod streams;
pub(super) mod system;
#[cfg(test)]
mod tests;
mod types;
mod unread;
mod unused;
mod unwritten;
mod wording;

#[cfg(test)]
pub use later::set_off_all;
pub use later::{ABORT_HANDLED, UNNAMED, settle_elsewhere, unnamed};

use super::walk::Walk;
use super::*;
use crate::core::check::in_parallel;
use crate::core::form::{Kind, Step, Unit, What};
use crate::llvm::by_itself;
use build::{Order, hash_bytes, relative};
use list::Compiled;
use order::nobody_knows;
use rustc_hash::{FxHashMap, FxHashSet};
use sequence::Tokens;
use source::Read;
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;
use types::Files;

const UNCOMPILED: &str = "nothing here gets checked, because this project doesn't compile it";
type Stamp = (u64, Option<SystemTime>, i64, i64);

pub struct C;

impl Language for C {
    fn has(&self, file: &Path) -> bool {
        file.extension().is_some_and(|one| one == "c" || one == "h")
    }

    fn is_in(&self, folder: &Path) -> bool {
        build::commands(folder).is_some() || build::has_sources(folder) || make::has_one(folder) && !build::beside(folder).is_empty() || flat::is_one(folder)
    }

    fn project_of(&self, file: &Path) -> Option<PathBuf> {
        let file = build::clean(file);
        let has_commands = |one: &&Path| build::commands(one).is_some();
        let has_sources = |one: &&Path| (file.starts_with(one.join("src")) || file.starts_with(one.join("include"))) && build::has_sources(one) || file.parent() == Some(one) && if C.has(&file) { make::has_one(one) && !build::beside(one).is_empty() } else { C.is_in(one) && !flat::is_one(one) };
        // `src` itself isn't one, if there's a project around it
        let is_flat = |one: &&Path| flat::is_one(one);
        let mut above = file.ancestors().skip(1);
        above.clone().find(has_commands).or_else(|| above.find(has_sources)).or_else(|| file.parent().filter(is_flat)).map(Path::to_path_buf)
    }

    fn notation(&self) -> plain::Notation {
        use plain::{Inside, Notation};
        Notation { comment: ("/*", "*/"), is_nested: false, texts: &[("\"", Inside::OneLine)], has_primes: false, goes_on: true }
    }

    fn borrows(&self, text: &str) -> Vec<(Text, u32)> {
        let read = source::read("", text);
        let own: FxHashSet<&str> = read.heads.iter().filter(|one| one.kind == source::Kind::Body).map(|one| &*one.name).collect();
        read.source.words.iter().filter(|one| !own.contains(&*one.0)).cloned().collect()
    }

    fn open(&self, root: &Path, kept: &Path) -> Box<dyn Project> {
        Box::new(CProject::new(root, kept))
    }
}

struct CProject {
    root: PathBuf,
    files: Files,
    kept: PathBuf,
    library: Arc<dyn Bodies>,
    /// Everything that was compiled last time, as it is now.
    texts: FxHashMap<PathBuf, FileText>,
    built: FxHashMap<Job, Built>,
    /// Uncompiled `.c` and `.h` files of the project, and whether they have a `holds:` line.
    unused: FxHashMap<PathBuf, (Stamp, bool)>,
    beyond: beyond::Beyond,
    /// Counts the looks.
    turn: u32,
    /// Which glibc the compiler takes with these words. Only for one look: the next time, there may be another one.
    libraries: Mutex<FxHashMap<Vec<String>, Arc<OnceLock<Option<Text>>>>>,
}

struct FileText {
    mark: u64,
    /// Does it mention `NDEBUG`? Then a build without assertions can be another program.
    has_ndebug: bool,
    /// If it's one of the project's.
    read: Option<Arc<Read>>,
}

impl FileText {
    /// Does the compiler have to see another text?
    fn is_changed(&self) -> bool {
        self.read.as_ref().is_some_and(|one| one.is_changed())
    }
}

/// One file in one build. The project can compile the same file several times, with different words: then the ids differ.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct Job {
    id: String,
    /// 0 is the usual one. The others are without assertions.
    build: usize,
}

struct Built {
    order: Order,
    turn: u32,
    /// Each file that went in, with the mark of its text.
    files: Vec<(PathBuf, u64)>,
    helped: Vec<PathBuf>,
    /// What stands in there, if it doesn't compile.
    unread: Option<unread::Unread>,
    result: Result<Good, Vec<Trouble>>,
}

struct Good {
    /// The same IR has the same mark.
    mark: u64,
    unit: Arc<Unit>,
    /// Functions without a body that the project declares by itself, and such variables that the library has as well.
    declared: Vec<Text>,
    /// Functions that this file calls without saying what they get: `int strlcpy();`, or nothing at all, as with old headers that don't have them yet.
    unsaid: Vec<Text>,
    /// Functions without a body that it only knows from headers of somebody else, and that the C library doesn't have either.
    strange: Vec<Text>,
    /// What else its variables are called, and what nobody has followed.
    others: Vec<another::Other>,
    /// What it says to the assembler.
    asm: unread::Unread,
    /// For what the compiler may call something by itself, for each function of the unit.
    asked: Vec<by_itself::Help>,
    loose: FxHashMap<Text, names::Loose>,
    bodies: FxHashMap<Text, u64>,
    refused: Vec<(Text, String)>,
    /// Which functions work with a stream that somebody else has opened, and what they take for granted then.
    streams: Vec<streams::Trust>,
    kept: FxHashSet<(Text, u32)>,
    without: Option<String>,
    /// See `listed::version`.
    library: Option<Text>,
    order: order::Order,
}

/// A file has another name in each build.
fn whole_id(id: &str, build: usize) -> String {
    if build > 0 { format!("{id}+NDEBUG{build}") } else { id.into() }
}

/// Nobody knows what any of this really does or has in it.
fn unknown(unit: &mut Unit, why: &str) {
    unit.functions.iter_mut().for_each(|one| unknown_inside(one, why));
    unit.globals.iter_mut().for_each(|one| (one.is_constant, one.may_get_code) = (false, true));
}

fn unknown_inside(function: &mut crate::core::form::Function, why: &str) {
    let place = function.place;
    if let Some(first) = function.blocks.first_mut() {
        first.steps.splice(0..0, [nobody_knows(place, why), Step { place, what: What::Unknown { to: None, kind: Kind::Nothing, why: why.into(), is_harmless: false } }]);
    }
}

pub fn is_system(path: &Path) -> bool {
    path.starts_with("/usr")
}

fn stamp(path: &Path) -> Option<Stamp> {
    use std::os::unix::fs::MetadataExt;
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.len(), meta.modified().ok(), meta.ctime(), meta.ctime_nsec()))
}

fn has_holds(path: &Path) -> bool {
    let Ok(bytes) = walk::read(path) else { return false };
    let text = String::from_utf8_lossy(&bytes);
    if !crate::core::lines::may_be_in(&text) {
        return false;
    }
    let read = source::read("", &text);
    read.heads.iter().any(|one| !one.uses.is_empty() || !one.lines.is_empty()) || read.troubles.iter().any(|one| !one.is_note)
}

/// What's in a file, and its mark. One that isn't there has the mark 0: that's not the same as an empty one.
fn text_of(path: &Path) -> (Vec<u8>, u64) {
    let Ok(bytes) = walk::read(path) else { return (vec![], 0) };
    let mark = hash_bytes(&bytes);
    (bytes, mark)
}

impl CProject {
    fn new(root: &Path, kept: &Path) -> CProject {
        let root = build::clean(root);
        // clang runs somewhere else, and gets these paths
        let kept = std::path::absolute(kept).unwrap_or(kept.into());
        CProject { files: Files::of(&root), root, library: system::bodies(&kept), kept, texts: FxHashMap::default(), built: FxHashMap::default(), unused: FxHashMap::default(), beyond: Default::default(), turn: 0, libraries: Mutex::default() }
    }

    /// Looks again at everything that's known.
    fn refresh(&mut self) {
        let known: Vec<PathBuf> = self.texts.keys().filter(|one| !is_system(one)).cloned().collect();
        for path in known {
            if self.texts[&path].mark != text_of(&path).1 {
                self.texts.remove(&path);
                self.add(&path);
            }
        }
    }

    fn add(&mut self, path: &Path) {
        if !self.texts.contains_key(path) {
            let (bytes, mark) = text_of(path);
            let read = self.files.name(path).filter(|_| !is_system(path)).map(|name| Arc::new(source::read(&name, &String::from_utf8_lossy(&bytes))));
            let has_ndebug = memchr::memmem::find(&bytes, b"NDEBUG").is_some();
            self.texts.insert(path.into(), FileText { mark, has_ndebug, read });
        }
    }

    /// Is it a new file that a compiled one may include? It can stand in front of another one with the same name.
    fn is_new(&self, path: &Path) -> bool {
        let mentions = |name: &str| self.texts.values().filter_map(|one| one.read.as_ref()).any(|one| one.mentions(name));
        !self.texts.contains_key(path) && (path.extension().is_none_or(|one| one != "c") || path.file_name().and_then(|one| one.to_str()).is_none_or(mentions))
    }

    /// What has to be compiled for a full answer, as far as that's known now.
    fn jobs(&self, orders: &[Order]) -> Vec<(Job, Order)> {
        let mut count: FxHashMap<&Path, usize> = FxHashMap::default();
        let mut jobs = vec![];
        for order in orders {
            let number = count.entry(&order.file).or_insert(0);
            *number += 1;
            let id = relative(&order.file, &self.files.base) + &if *number > 1 { format!("#{number}") } else { String::new() };
            let first = Job { id, build: 0 };
            let has_second = match self.built.get(&first).filter(|one| one.order == *order) {
                Some(Built { files, result: Ok(_), .. }) => files.iter().any(|one| self.texts.get(&one.0).is_some_and(|one| one.has_ndebug)),
                // Then it surely includes `assert.h`
                _ => self.texts.get(&order.file).and_then(|one| one.read.as_ref()).is_some_and(|one| one.mentions("assert.h")),
            };
            let last = order.sometimes.len().max(has_second as usize);
            jobs.extend((0..=last).map(|build| (Job { build, ..first.clone() }, order.clone())));
        }
        jobs.sort_by_key(|one| one.0.build);
        jobs
    }

    fn is_fresh(&self, job: &Job, order: &Order) -> bool {
        let Some(built) = self.built.get(job).filter(|one| one.order == *order) else { return false };
        let is_same = |one: &(PathBuf, u64)| self.texts.get(&one.0).is_some_and(|text| text.mark == one.1 && (!text.is_changed() || built.helped.contains(&one.0)));
        // If it didn't compile, nobody knows which files would have been looked at
        built.files.iter().all(is_same) && (built.result.is_ok() || built.turn == self.turn)
    }

    /// Compiles until everything is as new as the files are.
    fn build(&mut self, orders: &[Order]) -> Vec<Job> {
        orders.iter().for_each(|one| self.add(&one.file));
        loop {
            let jobs = self.jobs(orders);
            let mut stale: Vec<&(Job, Order)> = jobs.iter().filter(|one| !self.is_fresh(&one.0, &one.1)).collect();
            if stale.is_empty() {
                let jobs: Vec<Job> = jobs.into_iter().map(|one| one.0).collect();
                self.built.retain(|one, _| jobs.contains(one));
                let used: FxHashSet<&PathBuf> = self.built.values().flat_map(|one| &one.files).map(|one| &one.0).collect();
                self.texts.retain(|one, _| used.contains(one));
                return jobs;
            }
            if self.built.is_empty() {
                // One goes first: once its headers are known, the others needn't be compiled again because of them
                stale.truncate(1);
            }
            let made = in_parallel(&stale, |(job, order)| self.compile(job, order));
            let new: Vec<(Job, Built)> = std::iter::zip(stale.into_iter().map(|one| one.0.clone()), made).collect();
            for (job, mut built) in new {
                for (path, mark) in &mut built.files {
                    self.add(path);
                    *mark = self.texts[path].mark;
                }
                self.built.insert(job, built);
            }
        }
    }

    fn compile(&self, job: &Job, order: &Order) -> Built {
        // Nobody knows yet which headers it takes. Of the other `.c` files, only those count that went in the last time
        let went_in = |path: &Path| self.built.get(job).is_some_and(|one| one.files.iter().any(|one| one.0 == path));
        let helped = self.texts.iter().filter(|one| one.1.is_changed() && (one.0.extension().is_none_or(|one| one != "c") || *one.0 == order.file || went_in(one.0)));
        let helped: Vec<(PathBuf, Arc<Read>)> = helped.filter_map(|one| Some((one.0.clone(), one.1.read.clone()?))).collect();
        let id = whole_id(&job.id, job.build);
        let folder = Passing::new(&self.kept);
        let (files, made) = build::compile(order, job.build, &self.files, &folder.0.join("a"), &helped);
        let glibc = made.as_ref().ok().filter(|_| !order.options.is_foreign).and_then(|made| {
            let words = order.words(job.build);
            let known = self.libraries.lock().unwrap_or_else(|one| one.into_inner()).entry(words).or_default().clone();
            known.get_or_init(|| listed::version(&made.ir, &build::macros_of_library(order, job.build, &folder.0)?)).clone()
        });
        drop(folder);
        let result = made.map(|made| {
            let readable = names::readable(&made.ir);
            let (whole, named, others) = another::resolve(&readable);
            let ir = order::add_columns(&kinds::ask(&calls::there(&whole)));
            let (mut unit, mut declared) = crate::llvm::read_and_declared(&ir, &self.files);
            // What the compiler says about where something is declared isn't the same in each version. So for the names of the library, the text decides
            let unplaced = names::unplaced(&whole);
            let library: Vec<Text> = declared.iter().filter(|one| declared::letters(one).is_some()).cloned().collect();
            let said = self.declared(&unplaced.iter().copied().chain(library.iter().map(|one| &**one)).collect::<Vec<_>>(), &files);
            declared.retain(|one| !unplaced.contains(&&**one) && said.get(&**one) != Some(&false));
            declared.extend(said.iter().filter(|one| *one.1).map(|one| Text::from(*one.0)).chain(named.iter().cloned()));
            let asked: FxHashMap<&str, by_itself::Help> = by_itself::asked(&ir).into_iter().collect();
            let watched = if order.watched(job.build) { by_itself::WATCHES } else { 0 };
            let asked = unit.functions.iter().map(|one| asked.get(&**unit.name(one.symbol)).copied().unwrap_or(by_itself::Help::MAX ^ by_itself::WATCHES) | watched).collect();
            self.hide(&mut unit, &files, &named);
            another::note(&mut unit, &others);
            let strange = names::strange(&unit, &declared, &unplaced);
            let own_variables = self.own_variables(&unit, &files);
            // What the compiler has left out could have been a store
            let unwritten = if made.undefined.is_empty() { unwritten::all(&readable) } else { vec![] };
            for one in unit.symbols.iter().filter(|one| unwritten.contains(&&*one.name)) {
                if let crate::core::form::Is::Global(at) = one.is {
                    let global = &mut unit.globals[at as usize];
                    (global.is_constant, global.may_get_code) = (true, false);
                }
            }
            kinds::doubt(&mut unit);
            // `calls` gives another name to what somebody takes the address of, and behind `may_be_missing`, nobody sees any more whose address that was
            later::note(&mut unit);
            names::may_be_missing(&mut unit, &readable);
            types::open_enums(&mut unit);
            let reached = names::reached(&whole);
            let streams = streams::note(&unit, &declared, &reached);
            calls::complete(&mut unit, &ir, &declared);
            exact::note(&mut unit, &whole, &declared, &reached, calls::text);
            calls::nonnull(&mut unit, &whole);
            calls::begin(&mut unit, &whole, &id);
            (unit.globals_stay, unit.shows_unset) = (true, true);
            names::own(&mut unit, &id, &reached);
            let left = order.left(job.build);
            let of_left = if left.is_empty() { 0 } else { hash_bytes(left.join(" ").as_bytes()) };
            if !left.is_empty() {
                unknown(&mut unit, &format!("is compiled with `{}`, and nobody here knows what that does to it", left.join(" ")));
            }
            if let Some(why) = &made.strange {
                unknown(&mut unit, why);
            }
            for (path, line, why) in &made.undefined {
                if let Some(file) = self.files.name(path) {
                    let is_inside = source::read(&file, &String::from_utf8_lossy(&text_of(path).0)).is_in_function(*line);
                    order::doubt_line(&mut unit, &file, *line, why, is_inside);
                }
            }
            let texts: Vec<_> = unit.files.iter().map(|one| (self.files.base.join(&**one), std::cell::OnceCell::new())).collect();
            let (texts, rooms) = (order::Texts::new(&texts), lives::rooms(&whole));
            lives::end(&mut unit, &rooms, &texts, &declared);
            let order = order::Order::of(&unit, &rooms.0, &texts, &kinds::apart(&whole));
            order::drop_columns(&mut unit);
            let kept: FxHashSet<(Text, u32)> = made.kept.iter().filter_map(|one| Some((self.files.name(&one.0)?, one.1))).collect();
            Good { asked, streams, library: glibc.clone(), mark: hash_bytes(made.ir.as_bytes()) ^ hash_bytes(format!("{glibc:?}").as_bytes()) ^ u64::from(watched) ^ of_left ^ kept.iter().map(|one| hash_bytes(format!("{one:?}").as_bytes())).fold(0, u64::wrapping_add), kept, order, asm: unread::by_assembler(&whole), strange, loose: self.loose(&whole, &others, &files), others, bodies: names::bodies(&whole), unit: Arc::new(unit), declared: declared.into_iter().chain(own_variables).collect(), unsaid: names::unsaid(&whole), refused: made.refused, without: made.without }
        });
        let files = files.into_iter().chain([order.file.clone()]).collect::<std::collections::BTreeSet<_>>().into_iter().map(|one| (one, 0)).collect();
        let unread = result.is_err().then(|| unread::read(order));
        Built { order: order.clone(), turn: self.turn, unread, files, helped: helped.into_iter().map(|one| one.0).collect(), result }
    }

    /// `__attribute__((nodebug))`: the compiler says nothing about how this is written, so nobody knows what in there has no order, or when it's gone.
    /// Everything in clang's own headers is like that. `named`: the functions that `another` has made.
    fn hide(&self, unit: &mut Unit, files: &[PathBuf], named: &[Text]) {
        let hidden = unit.functions.iter().filter(|one| one.place.line == 0).map(|one| unit.name(one.symbol)).filter(|one| !named.contains(one)).cloned();
        let (theirs, mut ours): (Vec<Text>, Vec<Text>) = hidden.partition(|one| one.starts_with('_'));
        let says_so = |one: &PathBuf| !is_system(one) && memchr::memmem::find(&text_of(one).0, b"nodebug").is_some();
        if !theirs.is_empty() && files.iter().any(says_so) {
            ours.extend(self.declared(&theirs.iter().map(|one| &**one).collect::<Vec<_>>(), files).into_keys().map(Text::from));
        }
        for at in 0..unit.functions.len() {
            if unit.functions[at].place.line == 0 && ours.contains(unit.name(unit.functions[at].symbol)) {
                unknown_inside(&mut unit.functions[at], "is hidden from debuggers, and what's odd about it is hidden with that");
            }
        }
    }

    /// Which of these functions does one of these files of the project declare by itself, and does it say what they get? Whoever has one of his own does.
    /// Old code only has a `char *getenv();`, and that's the library's.
    fn declared<'a>(&self, names: &[&'a str], files: &[PathBuf]) -> FxHashMap<&'a str, bool> {
        let (mut names, mut found) = (names.to_vec(), FxHashMap::default());
        for path in files.iter().filter(|one| !is_system(one) && self.files.name(one).is_some()) {
            let bytes = text_of(path).0;
            let (text, tokens) = (String::from_utf8_lossy(&bytes), std::cell::OnceCell::new());
            names.retain(|name| {
                let has_name = memchr::memmem::find(&bytes, name.as_bytes()).is_some();
                let Some(says_all) = has_name.then(|| tokens.get_or_init(|| Tokens::of(&text)).declares(name)).flatten() else { return true };
                *found.entry(*name).or_insert(false) |= says_all;
                !says_all
            });
        }
        found
    }

    /// Those of these names about which one of these files of the project says such a thing.
    fn said(&self, names: &[&Text], files: &[PathBuf], says: fn(&Tokens, &str) -> bool) -> Vec<Text> {
        let mut found: Vec<Text> = vec![];
        for path in files.iter().filter(|one| !names.is_empty() && !is_system(one) && self.files.name(one).is_some()) {
            let bytes = text_of(path).0;
            if names.iter().any(|name| memchr::memmem::find(&bytes, name.as_bytes()).is_some()) {
                let text = String::from_utf8_lossy(&bytes);
                let tokens = Tokens::of(&text);
                found.extend(names.iter().filter(|name| says(&tokens, name)).map(|one| Text::clone(one)));
            }
        }
        found
    }

    /// The variables of the library that this unit uses, if the project declares them by itself.
    fn own_variables(&self, unit: &Unit, files: &[PathBuf]) -> Vec<Text> {
        let names: Vec<&Text> = unit.outer.iter().map(|one| unit.name(one.symbol)).filter(|one| system::is_variable(one)).collect();
        self.said(&names, files, |all, name| all.has_variable(name))
    }

    /// An `inline` function called like one of the library is there for its own file alone, unless `extern inline int abs(int x);` comes behind it. Clang
    /// doesn't say that, and nobody else gets to hear whether it's so: then it can be the one or the other.
    fn loose(&self, ir: &str, others: &[another::Other], files: &[PathBuf]) -> FxHashMap<Text, names::Loose> {
        let mut all = names::loose(ir);
        others.iter().filter(|one| one.real.is_some() && !one.is_weak).for_each(|one| _ = all.remove(&one.name));
        let names: Vec<&Text> = all.iter().filter(|one| *one.1 == names::Loose::Inline && declared::letters(one.0).is_some()).map(|one| one.0).collect();
        let extern_too = self.said(&names, files, |all, name| all.has_extern(name));
        all.extend(extern_too.into_iter().map(|one| (one, names::Loose::Weak)));
        all
    }

    /// The macros in which something leaves no value behind, and those that mix such things with others.
    fn quiet_macros(&self) -> [FxHashSet<&str>; 2] {
        let all = || self.texts.values().filter_map(|one| one.read.as_ref()).flat_map(|one| &one.macros);
        let mut hides: FxHashSet<&str> = all().filter(|one| one.2).map(|one| &*one.0).collect();
        if hides.is_empty() {
            return Default::default();
        }
        let tokens: Vec<(&str, Tokens)> = all().map(|one| (&*one.0, Tokens::of(&one.1))).collect();
        let mut users: FxHashMap<&str, Vec<&str>> = FxHashMap::default();
        for (name, all) in &tokens {
            (0..all.len()).filter_map(|at| all.word(at)).for_each(|word| users.entry(word).or_default().push(name));
        }
        let mut todo: Vec<&str> = hides.iter().copied().collect();
        while let Some(one) = todo.pop() {
            todo.extend(users.remove(one).into_iter().flatten().filter(|user| hides.insert(user)));
        }
        let mixes = tokens.iter().filter(|one| hides.contains(one.0) && one.1.mixes(&|one| hides.contains(one))).map(|one| one.0).collect();
        [hides, mixes]
    }

    /// `.c` and `.h` files of the project that no build has read, and that have a `holds:` line.
    fn uncompiled(&mut self, changed: &[PathBuf]) -> Vec<PathBuf> {
        for one in changed {
            self.unused.remove(&build::clean(one));
        }
        let (mut found, mut seen) = (vec![], FxHashSet::default());
        let goes_into = |one: &Path| !one.file_name().is_some_and(|one| one.as_encoded_bytes().starts_with(b".")) && !plain::is_made(one);
        for path in Walk::new(&self.root, &self.root, &goes_into).filter(|one| C.has(one) && !self.texts.contains_key(one) && !one.starts_with(&self.kept)) {
            let Some(now) = stamp(&path) else { continue };
            let has = match self.unused.get(&path) {
                Some(&(old, has)) if old == now => has,
                _ => {
                    let has = has_holds(&path);
                    self.unused.insert(path.clone(), (now, has));
                    has
                }
            };
            if has {
                found.push(path.clone());
            }
            seen.insert(path);
        }
        self.unused.retain(|one, _| seen.contains(one));
        found.sort();
        found
    }
}

/// Of another build, only those files count that come out differently, and those that lead to one of them.
fn different<'a>(first: &[(&str, &Good)], second: Vec<(&'a str, &'a Good)>) -> Vec<(&'a str, &'a Good)> {
    let (mut found, mut rest): (Vec<_>, Vec<_>) = second.into_iter().partition(|one| first.iter().all(|first| first.1.mark != one.1.mark));
    let mut names: FxHashSet<&Text> = found.iter().flat_map(|one| names::defined(&one.1.unit)).collect();
    loop {
        let (more, others): (Vec<_>, Vec<_>) = rest.into_iter().partition(|one| one.1.unit.symbols.iter().any(|one| names.contains(&one.name)));
        if more.is_empty() {
            return found;
        }
        names.extend(more.iter().flat_map(|one| names::defined(&one.1.unit)));
        (found, rest) = ([found, more].concat(), others);
    }
}

impl Project for CProject {
    fn look(&mut self, named: &[PathBuf], changed: &[PathBuf]) -> Look {
        let mut look = Look { shown: Some(names::shown), bodies: Some(self.library.clone()), ..Look::default() };
        let build::Plan { orders, closed, troubles } = match build::plan(&self.root) {
            Ok(plan) => plan,
            Err(troubles) => return Look { troubles, ..look },
        };
        look.troubles.extend(troubles);
        // Before anybody reads what comes out of it
        if let (Some(first), Err(what)) = (orders.first(), clang::find()) {
            let file = self.files.shown(&first.file).into();
            // Said once, and not again for each file
            let sources = named.iter().map(|one| Arc::new(Source { file: self.files.shown(one).into(), ..Source::default() })).collect();
            return Look { troubles: vec![Trouble { file, line: 0, what, is_note: false }], is_helpless: true, sources, ..look };
        }
        self.turn += 1;
        if self.files.compiles(orders.iter().map(|one| &*one.file)) {
            // Somebody may have read one before it belonged to the project, and then nobody has looked for its lines
            self.texts.clear();
            self.built.clear();
        }
        self.files.forget();
        self.libraries.lock().unwrap_or_else(|one| one.into_inner()).clear();
        self.refresh();
        if changed.iter().any(|one| self.is_new(&build::clean(one))) {
            self.built.clear();
        }
        let jobs = self.build(&orders);
        self.beyond.look(&self.root, &orders, |one| self.texts.contains_key(one), &self.kept);
        let mut broken: FxHashSet<Text> = FxHashSet::default();
        let mut builds: Vec<Vec<(&str, &Good)>> = vec![vec![]; jobs.iter().map(|one| one.build + 1).max().unwrap_or(1)];
        for job in &jobs {
            let built = &self.built[job];
            match &built.result {
                Ok(good) => {
                    look.troubles.extend(good.without.iter().filter_map(|one| Some(Trouble { file: self.files.name(&built.order.file)?, line: 0, what: one.clone(), is_note: true })));
                    let same = &mut builds[job.build];
                    // The project may compile a file several times, and nothing is different
                    if same.iter().all(|one| one.1.mark != good.mark) {
                        same.push((&job.id, good));
                    }
                }
                Err(troubles) if job.build > 0 => look.troubles.extend(troubles.iter().map(|one| Trouble { what: format!("with NDEBUG, this doesn't compile: {}", one.what), is_note: true, ..one.clone() })),
                Err(troubles) => {
                    broken.extend(self.files.name(&built.order.file));
                    look.troubles.extend(troubles.iter().cloned());
                }
            }
        }
        let first = std::mem::take(&mut builds[0]);
        let mut all: Vec<(usize, &str, &Good)> = first.iter().map(|one| (0, one.0, one.1)).collect();
        let mut seen: Vec<Vec<u64>> = vec![];
        for (build, mut one) in builds.into_iter().enumerate().skip(1) {
            // What never mentions `NDEBUG` is the same in all builds, but it may call something that isn't
            let has_one: FxHashSet<&str> = jobs.iter().filter(|one| one.build == build).map(|one| &*one.id).collect();
            one.extend(first.iter().filter(|one| !has_one.contains(one.0)));
            let one = different(&first, one);
            let marks = one.iter().map(|one| one.1.mark).collect();
            if !seen.contains(&marks) {
                all.extend(one.into_iter().map(|one| (build, one.0, one.1)));
                seen.push(marks);
            }
        }
        let mut outside = system::beside_calls();
        let what = "this is a link that leads out of the project, and nobody follows those. What's in there may belong to the program. With a `compile_commands.json`, it does";
        look.troubles.extend(closed.iter().map(|one| Trouble { file: relative(one, &self.files.base).into(), line: 0, what: what.into(), is_note: false }));
        let anything = unread::Unread::anything(None);
        let of_files = jobs.iter().filter_map(|one| Some((&*one.id, self.built[one].unread.as_ref()?))).chain(all.iter().map(|one| (one.1, &one.2.asm)));
        let unread: Vec<(Option<&str>, &unread::Unread)> = of_files.map(|one| (Some(one.0), one.1)).chain(closed.first().map(|_| (None, &anything))).chain(self.beyond.all().into_iter().map(|one| (None, one))).collect();
        let names::Linked { units: mut linked, made, behind, unclear, by_itself } = names::link(&all, &unread, &mut outside);
        let unread: Vec<&unread::Unread> = unread.into_iter().map(|one| one.1).collect();
        let first = unread.iter().filter(|one| one.runs_around_main()).min_by_key(|one| one.beyond.is_some()).and_then(|one| one.beyond.as_ref());
        let around = first.map_or("a file that doesn't compile may run something in front of `main` or behind it".into(), |file| beyond::why(file, "it may run something in front of `main` or behind it"));
        outside.insert(names::UNREAD.into(), Outside::open(around));
        calls::settle(&linked, &mut outside);
        let kept = later::settle(&linked, &made, &unread, &mut outside);
        for (unit, (.., good)) in std::iter::zip(&mut linked, &all).filter(|one| !kept.has_cookies && !one.1.2.streams.is_empty()) {
            let unit = Arc::make_mut(unit);
            let is_one = |name: &Text| name.starts_with("std") || outside.get(name).is_some_and(|one| later::uses_streams(name, one.needs));
            let all = good.streams.iter().filter(|one| one.exchanged.as_ref().is_none_or(|name| kept.exchanges && is_one(name)));
            unit.assumed.extend(all.map(|one| (unit.functions[one.function as usize].symbol, one.what.clone())));
        }
        let mut exact = exact::settle(&linked, &kept, &mut outside);
        let limited = self.texts.values().filter_map(|one| one.read.as_ref()).flat_map(|one| &one.heads).filter(|one| !one.lines.is_empty()).map(|one| &*one.name).collect();
        let list = listed::list_for(all.iter().map(|one| &one.2.library));
        let at_most = list.map(|one| listed::at_most(&linked, one, &outside)).unwrap_or_default();
        order::mark(&mut linked, &all.iter().map(|one| &one.2.order).collect::<Vec<_>>(), (&outside, &at_most), &self.quiet_macros(), &limited);
        // Up to here, each step has to stay where `Order` has seen it
        for ((unit, function), why) in unclear {
            unknown_inside(&mut Arc::make_mut(&mut linked[unit]).functions[function], &why);
        }
        names::by_itself(&mut linked, &by_itself, &mut outside);
        names::around(&mut linked, &all.iter().map(|one| (one.0, one.1)).collect::<Vec<_>>(), unread.iter().any(|one| one.runs_around_main()));
        // Nobody but the core looks at the names after this
        let (listed, same) = list.map(|one| listed::settle(&mut linked, one, &mut outside)).unwrap_or_default();
        look.listed = Arc::new(listed);
        exact.extend(same);
        look.bodies = Some(Arc::new(system::Without::new(self.library.clone(), exact, kept.changed.into_iter().chain(all.iter().flat_map(|one| one.2.unsaid.iter().cloned())))));
        let job = |build, id: &str| self.built.get(&Job { id: id.into(), build });
        let files_of = |build, id: &str| {
            job(build, id).or(job(0, id)).into_iter().flat_map(|one| &one.files).filter_map(|one| self.files.name(&one.0)).collect()
        };
        let label = |build: usize, id: &str| {
            let words = job(build, id).filter(|one| one.result.as_ref().is_ok_and(|one| one.without.is_none())).and_then(|one| one.order.sometimes.get(build - 1)).map_or(&[][..], |one| one.words());
            words.iter().fold("with NDEBUG".to_string(), |all, one| all + " " + one).into()
        };
        let compiled: Vec<Compiled> = std::iter::zip(&linked, &all).map(|(unit, (build, id, good))| Compiled { unit: unit.clone(), files: files_of(*build, id), second: (*build > 0).then(|| label(*build, id)), refused: &good.refused, kept: &good.kept }).collect();
        let mut reads: Vec<(Text, Arc<Read>)> = self.texts.values().filter_map(|one| Some((one.read.as_ref()?.source.file.clone(), one.read.clone()?))).collect();
        reads.sort_by(|a, b| a.0.cmp(&b.0));
        list::list(&mut look, &reads, &compiled, &broken, &behind);
        for one in named.iter().map(|one| build::clean(one)).filter(|one| !self.texts.contains_key(one)) {
            look.troubles.push(Trouble { file: self.files.shown(&one).into(), line: 0, what: UNCOMPILED.into(), is_note: false });
        }
        // Without its `Makefile`, it may be no project any more, and then its files are looked at one by one
        if named.is_empty() && C.is_in(&self.root) {
            for one in self.uncompiled(changed) {
                look.troubles.push(Trouble { file: relative(&one, &self.files.base).into(), line: 0, what: UNCOMPILED.into(), is_note: true });
            }
        }
        look.units = linked;
        look.outside = Arc::new(outside);
        look
    }
}
