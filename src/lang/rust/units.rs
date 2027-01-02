//! What the compiled pieces of a crate say, after what's special about Rust has been set right in them.

use super::build::{self, How, MADE, Made, Said};
use super::library;
use super::list::Index;
use super::origin::{Defined, Origins};
use super::plan::Call;
use super::read::{self, Read, bare};
use super::room::Sizes;
use super::types::Rusts;
use crate::llvm::Dialect;
use crate::llvm::debug::{Metadata, Types};
use crate::core::check::in_parallel;
use crate::core::packed;
use crate::times::Part;
use crate::lang::walk;
use crate::core::form::{Access, Case, End, Function, Is, Jump, Kind, Place, Reg, Step, Symbol, Text, Thrown, Type, TypeId, Unit, Unread, Val, What, Who};
use rustc_hash::{FxHashMap, FxHashSet};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// Each piece with a number for its text. The core knows an old one again if it's really the same.
#[derive(Default)]
pub struct Known {
    pieces: Mutex<FxHashMap<PathBuf, Piece>>,
    /// How many there are in each file where somebody has packed them. They're in `pieces` by `part_of`.
    packs: Mutex<FxHashMap<PathBuf, usize>>,
}

/// More than that takes much longer, and saves little.
const LEVEL: i32 = 3;

fn part_of(file: &Path, at: usize) -> PathBuf {
    file.join(at.to_string())
}

/// What the compiler says about the heads of its functions, by their place in the piece.
pub type Heads = FxHashMap<usize, Head>;

#[derive(Default)]
pub struct Head {
    /// In the source. The linker can know it under another name.
    pub name: String,
    /// It's one of many: there's another one for each type.
    pub has_kinds: bool,
    pub inputs: Vec<Named>,
}

/// An input that has a name.
pub struct Named {
    /// Its place, beginning with 0.
    pub at: usize,
    pub name: Text,
    /// Where the name stands. If a macro gets it with `$name:ident`, that's in the text of the macro.
    pub file: Option<Text>,
    pub line: u32,
}

struct Piece {
    mark: u64,
    sizes: Sizes,
    /// Nothing, if nobody will ask for it again: `asks_once`.
    what: Option<Content>,
    /// Somebody has asked for it since the last `forget`.
    is_used: bool,
}

#[derive(Clone)]
struct Content {
    unit: Arc<Unit>,
    heads: Arc<Heads>,
    unplaced: Arc<Vec<Unplaced>>,
    /// The number of what the compiler has said about those. 0 if nobody has asked, and then they still stand in the text of the macro.
    origins: u64,
}

/// A function that a macro has written, if the text leaves open which use of it that was.
struct Unplaced {
    symbol: Text,
    /// Where the text of the macro stands. Nobody knows the lines in the file of another crate.
    file: Text,
    lines: RangeInclusive<u32>,
    /// The macro isn't used in any other file. So whoever asks about that one sees what it writes, also in the text of the macro.
    is_seen: bool,
}

/// What there is to know about a crate of the project before its pieces can be read.
pub struct About<'a> {
    pub name: &'a str,
    pub base: &'a Path,
    /// The folders of all packages that belong to the project. They may lie somewhere else.
    pub near: Vec<&'a Path>,
    /// How it was compiled.
    pub how: How<'a>,
    /// Its files, and how they're called.
    pub names: FxHashMap<PathBuf, Text>,
    /// The files of the other crates, and their copies. What's generic or `#[inline]` in there gets compiled in this one, too.
    pub others: &'a FxHashMap<PathBuf, Text>,
    pub reads: &'a [Arc<Read>],
    /// What the functions that we've put in begin with.
    pub letters: &'a str,
    /// The names of all functions with limits.
    pub limited: &'a FxHashSet<String>,
    /// Where those come from that macros have written. Only filled if somebody has to know.
    pub origins: OnceLock<Option<Origins>>,
    /// Does somebody have to? That's said once for the whole crate. Its debug build has to do as the other one, or its functions stand somewhere else.
    pub has_to_ask: OnceLock<bool>,
}

impl About<'_> {
    /// The compiler takes longer to say where a macro was used than to compile it all. Nobody asks if people see everything anyway, in the one file where the macro
    /// stands and is used, and if nothing there has to do with a line with `holds:`, or with a function that they see in the text. Then these functions stay where the
    /// compiler puts them: in the text of the macro, all of its uses together.
    fn origins(&self, made: &Made, all: &[Content]) -> Option<&Origins> {
        let has_to = || {
            let promised = self.reads.iter().flat_map(|one| &one.functions).filter(|one| one.has_body && (one.uses.is_some() || one.is_input)).map(|one| bare(&one.short));
            let wanted: FxHashSet<&str> = promised.chain(self.limited.iter().map(String::as_str)).collect();
            // It has seen each name with limits, also where it has computed the call itself, so that no function shows it any more
            let said: Vec<_> = made.said.iter().filter(|one| one.used.is_some() && self.is_limited(one)).filter_map(|one| Some((self.names.get(&one.file).or(self.others.get(&one.file))?, one.line))).collect();
            let is_named = |one: &Unplaced| said.iter().any(|(file, line)| **file == one.file && one.lines.contains(line)) || library::path_of(&one.symbol).split("::").any(|one| wanted.contains(bare(one)));
            let unplaced = || all.iter().flat_map(|one| &*one.unplaced);
            unplaced().any(|one| !one.is_seen || is_named(one)) || !self.limited.is_empty() && {
                let index = Index::new(all.iter().map(|one| one.unit.clone()).collect());
                let near = self.near_limits(&index);
                unplaced().any(|one| near.contains(&one.symbol))
            }
        };
        if *self.has_to_ask.get_or_init(has_to) {
            return self.origins.get_or_init(|| Origins::new(&self.how)).as_ref();
        }
        super::origin::not_needed(&self.how);
        None
    }

    /// Whatever gets to something with limits. It needn't say its name: a table has it, or another function gives it. What's in another crate of ours can be anything.
    fn near_limits<'i>(&self, index: &'i Index) -> FxHashSet<&'i Text> {
        let ours: FxHashSet<&str> = self.how.plan.calls.iter().filter(|one| one.is_ours).map(|one| &*one.name).collect();
        let is_end = |one: &&Text| names_one_of(one, self.limited) || !index.defines(one) && Defined::new(one).is_some_and(|one| ours.contains(&*one.name));
        index.leading_to(index.named().filter(is_end), |_, _| true)
    }

    /// Has the compiler said this about something with limits? See `copy.rs` for the mark.
    fn is_limited(&self, said: &Said) -> bool {
        said.code == "deprecated" && (said.what.contains(": holds") || said.what.split('`').nth(1).and_then(|one| one.rsplit("::").next()).is_some_and(|one| self.limited.contains(bare(one))))
    }
}

/// Does this name of something compiled have one of these in it? It can be the function itself, or something that the function is made for: `map::<_, days>`.
/// A `new` of the library alone is none of ours. If it's no name of Rust's, such as one with `#[export_name]`, nobody can tell. But what only one piece has is none of those.
fn names_one_of(symbol: &str, all: &FxHashSet<String>) -> bool {
    let Some(text) = symbol.trim_start_matches(DEBUG).strip_prefix("_R") else { return !symbol.contains(['.', ':']) && !["memcpy", "memmove", "memset", "memcmp", "bcmp"].contains(&symbol) };
    // `4days`: how long it is, and then the name itself. One that begins with a number has a `_` in between. Other letters than those of ASCII come in code
    let word = |at: usize| {
        let digits = text[at..].bytes().take_while(u8::is_ascii_digit).count();
        let rest = &text[at + digits..];
        rest.strip_prefix('_').unwrap_or(rest).get(..text[at..at + digits].parse().ok().filter(|_| !text[at..].starts_with('0'))?)
    };
    let count = (0..text.len()).filter(|at| text.as_bytes()[*at].is_ascii_digit()).filter_map(word).filter(|one| all.contains(*one)).count();
    let is_foreign = || Defined::new(symbol).is_some_and(|one| ["core", "alloc", "std"].contains(&&*one.name) && one.path.rsplit("::").next().is_some_and(|one| all.contains(one)));
    all.iter().any(|one| !one.is_ascii()) || count > 1 || count == 1 && !is_foreign()
}

/// Who uses which macro, as far as the text says that.
struct Uses<'a> {
    /// Outside of the text of macros: the file and the line, the macro, and the function around it, if that's really called so.
    all: Vec<(&'a Text, u32, &'a str, Option<&'a str>)>,
    /// Macros that use another one, and the name of that one.
    around: FxHashSet<(&'a str, &'a str)>,
    /// Somebody else can use these as well.
    handed: BTreeSet<&'a str>,
    /// There can be others.
    is_open: bool,
}

impl<'a> Uses<'a> {
    /// `has_all`: these are all files that the compiler has read. Otherwise `include!` can bring in one more.
    fn new(reads: &'a [Arc<Read>], has_all: bool) -> Self {
        let mut all: Vec<_> = reads.iter().flat_map(|read| read.uses_of_macros().map(|(name, line, around)| (&read.file, line, name, around))).collect();
        all.sort();
        let names: FxHashSet<&str> = reads.iter().flat_map(|one| &one.macros).map(|one| &*one.name).collect();
        let handed = reads.iter().flat_map(|one| one.hands_on_macros(&names).filter_map(|name| names.get(name).copied()).collect::<Vec<_>>()).collect();
        Uses { all, around: reads.iter().flat_map(|one| one.macros_in_macros()).collect(), handed, is_open: reads.iter().any(|one| one.hides_macros() || !has_all && one.text.contains("include!")) }
    }

    /// The only use that can have written something of this macro into this path. Nothing: there are more of them, and only the compiler knows. Without a path, it
    /// can be in any function.
    fn only(&self, name: &str, path: Option<&str>) -> Option<(&'a Text, u32)> {
        let names = self.leading_to(name)?;
        let is_there = |around: &str| path.is_none_or(|path| path.split("::").any(|one| one == around));
        let mut found = self.all.iter().filter(|one| names.contains(one.2) && one.3.is_none_or(is_there)).map(|one| (one.0, one.1));
        let first = found.next()?;
        found.all(|one| one == first).then_some(first)
    }

    /// Is something of this macro only written into this file?
    fn are_all_in(&self, name: &str, file: &Text) -> bool {
        self.leading_to(name).is_some_and(|names| {
            let mut found = self.all.iter().filter(|one| names.contains(one.2)).peekable();
            found.peek().is_some() && found.all(|one| one.0 == file)
        })
    }

    /// This macro, and those that may write it. Nothing: there can be others.
    fn leading_to<'n>(&self, name: &'n str) -> Option<FxHashSet<&'n str>> where 'a: 'n {
        let mut names = FxHashSet::from_iter([name]);
        while let Some(more) = self.around.iter().find(|one| names.contains(one.1) && !names.contains(one.0)) {
            names.insert(more.0);
        }
        (!self.is_open && !names.iter().any(|one| self.handed.contains(one))).then_some(names)
    }
}

impl Known {
    /// Of a crate of the project.
    pub fn units(&self, made: &Made, about: &About<'_>) -> Vec<(Arc<Unit>, Arc<Heads>)> {
        let files: FxHashSet<&Text> = about.reads.iter().map(|one| &one.file).collect();
        // One that ends in `.rs` and isn't here yet gets read before the next round, see `Rounds::learn`
        let uses = Uses::new(about.reads, about.names.values().all(|one| one.ends_with(".rs") || files.contains(one)));
        let seed = seed_of(Some(about), &uses);
        let mut all = in_parallel(&made.units, |path| self.read(path, made, seed, Some(about), &uses, None));
        if all.iter().any(|one| !one.unplaced.is_empty()) {
            let origins = about.origins(made, &all);
            let number = origins.map_or(0, Origins::mark);
            let again: Vec<usize> = (0..all.len()).filter(|at| !all[*at].unplaced.is_empty() && all[*at].origins != number).collect();
            let new = in_parallel(&again, |at| self.read(&made.units[*at], made, seed, Some(about), &uses, Some(origins)));
            std::iter::zip(again, new).for_each(|(at, one)| all[at] = one);
        }
        if !made.units.iter().all(|one| build::is_folded(one)) {
            let _timed = Part::new("packs the text of our own pieces", 0);
            let _ = build::fold(made);
        }
        all.into_iter().map(|one| (one.unit, one.heads)).collect()
    }

    /// The same for crates that aren't the project's own, one list for each. What the compiler has written for them gets read once, and then it's packed.
    pub fn of_others(&self, all: &[&Made]) -> Vec<Vec<Arc<Unit>>> {
        let uses = Uses::new(&[], false);
        let seed = seed_of(None, &uses);
        let known = in_parallel(all, |made| self.unpacked(made));
        let left: Vec<(usize, &PathBuf)> = known.iter().enumerate().filter(|one| one.1.is_none()).flat_map(|(at, _)| all[at].units.iter().map(move |path| (at, path))).collect();
        let read = in_parallel(&left, |(at, path)| self.read(path, all[*at], seed, None, &uses, None).unit);
        let mut found: Vec<Vec<Arc<Unit>>> = known.iter().map(|one| one.clone().unwrap_or_default()).collect();
        std::iter::zip(&left, read).for_each(|(one, unit)| found[one.0].push(unit));
        let new: Vec<usize> = (0..all.len()).filter(|at| known[*at].is_none() && !all[*at].units.is_empty()).collect();
        for (at, packed) in std::iter::zip(&new, in_parallel(&new, |&at| self.pack(all[at], &found[at]))) {
            found[*at] = packed.unwrap_or_else(|| std::mem::take(&mut found[*at]));
        }
        found
    }

    /// Nothing: nobody has packed it.
    fn unpacked(&self, made: &Made) -> Option<Vec<Arc<Unit>>> {
        let file = made.units.iter().find(|one| build::is_packed(one))?;
        // Whoever took that for a crate with nothing in it would find nothing wrong with anybody who calls it
        Some(self.unpack(file, made.is_old).unwrap_or_else(|| {
            build::forget(file);
            let why = format!("what `holds` has kept of `{}` is damaged. The next check makes it again", file.parent().and_then(Path::file_name).unwrap_or_default().to_string_lossy());
            vec![Arc::new(Unit { unread: Some(Unread { file: Text::default(), why: why.into() }), ..Unit::default() })]
        }))
    }

    fn unpack(&self, file: &PathBuf, is_old: bool) -> Option<Vec<Arc<Unit>>> {
        let many = self.packs.lock().unwrap().get(file).copied().filter(|_| is_old);
        if let Some(many) = many {
            let mut all = self.pieces.lock().unwrap();
            let one = |at: usize| {
                let one = all.get_mut(&part_of(file, at))?;
                one.is_used = true;
                Some(one.what.as_ref()?.unit.clone())
            };
            if let Some(found) = (0..many).map(one).collect() {
                return Some(found);
            }
        }
        let _timed = Part::new("gets the pieces of a crate that are packed", std::fs::metadata(file).map_or(0, |one| one.len()));
        let bytes = walk::read_up_to(file, MADE).ok()?;
        let (sum, bytes) = bytes.split_first_chunk::<8>()?;
        let bytes = Some(bytes).filter(|one| hash_of(one, 0) == u64::from_le_bytes(*sum)).and_then(|one| zstd::stream::decode_all(one).ok())?;
        let all: Vec<(Unit, (Sizes, u64))> = packed::unpack(bytes, crate::lang::asks_once())?;
        let all: Vec<_> = all.into_iter().map(|(unit, about)| (Arc::new(unit), about)).collect();
        self.keep_all(file, all.iter().map(|one| (&one.0, one.1.0.clone(), one.1.1)));
        Some(all.into_iter().map(|one| one.0).collect())
    }

    fn keep_all<'a>(&self, file: &Path, all: impl Iterator<Item = (&'a Arc<Unit>, Sizes, u64)>) {
        let mut pieces = self.pieces.lock().unwrap();
        let mut many = 0;
        for (unit, sizes, mark) in all {
            let what = (!crate::lang::asks_once()).then(|| Content { unit: unit.clone(), heads: Arc::default(), unplaced: Arc::default(), origins: 0 });
            pieces.insert(part_of(file, many), Piece { mark, sizes, what, is_used: true });
            many += 1;
        }
        self.packs.lock().unwrap().insert(file.into(), many);
    }

    /// Everything that there is to know about these pieces, in one file. One that nobody could read stays as it is, so that whoever looks for the reason finds it. Gives the same pieces with their code still packed, if that's enough.
    fn pack(&self, made: &Made, units: &[Arc<Unit>]) -> Option<Vec<Arc<Unit>>> {
        if units.iter().any(|one| one.unread.is_some()) {
            return None;
        }
        let _timed = Part::new("packs the pieces of a crate", 0);
        let about: Option<Vec<(Sizes, u64)>> = {
            let pieces = self.pieces.lock().unwrap();
            made.units.iter().map(|one| pieces.get(one).map(|one| (one.sizes.clone(), one.mark))).collect()
        };
        let about = about.filter(|one| one.len() == units.len())?;
        let all: Vec<(&Unit, &(Sizes, u64))> = std::iter::zip(units.iter().map(|one| &**one), &about).collect();
        let plain = packed::pack(&all);
        let bytes = zstd::bulk::compress(&plain, LEVEL).ok()?;
        let bytes = [&hash_of(&bytes, 0).to_le_bytes()[..], &bytes].concat();
        let later = || Some(packed::unpack::<Vec<(Unit, (Sizes, u64))>>(plain, true)?.into_iter().map(|one| Arc::new(one.0)).collect());
        let Some(file) = build::pack(made, &bytes) else { return if crate::lang::asks_once() { later() } else { None } };
        // The next look finds them under the new name
        {
            let mut pieces = self.pieces.lock().unwrap();
            made.units.iter().for_each(|one| _ = pieces.remove(one));
        }
        self.keep_all(&file, std::iter::zip(units, about).map(|(unit, about)| (unit, about.0, about.1)));
        if crate::lang::asks_once() { later() } else { None }
    }

    /// One piece. `origins`: nothing if nobody knows yet whether the compiler has to say something about it, and then anything that's known will do.
    fn read(&self, path: &PathBuf, made: &Made, seed: u64, about: Option<&About<'_>>, uses: &Uses<'_>, origins: Option<Option<&Origins>>) -> Content {
        // The compiler finds a new name for the same piece each time
        let old = |is_it: &dyn Fn(&PathBuf, &Piece) -> bool| {
            let mut all = self.pieces.lock().unwrap();
            let one = all.iter_mut().find(|one| is_it(one.0, one.1))?.1;
            one.is_used = true;
            one.what.clone()
        };
        if made.is_old && about.is_none() && let Some(one) = old(&|one, _| one == path) {
            return one;
        }
        let (text, mark) = {
            let _timed = Part::new("gets a piece from the disk, and its mark", 0);
            let text = build::piece_text(path);
            let mark = hash_of(text.as_deref().unwrap_or_default(), seed);
            (text, mark)
        };
        let number = origins.flatten().map_or(0, Origins::mark);
        // Nobody may take one that can't be read for a piece with nothing in it
        let Some(text) = text else {
            build::forget(path);
            let why = format!("what the compiler has written for `{}` can't be read any more. The next check makes it again", path.file_name().unwrap_or_default().to_string_lossy());
            return Content { unit: Arc::new(Unit { unread: Some(Unread { file: Text::default(), why: why.into() }), ..Unit::default() }), heads: Arc::default(), unplaced: Arc::default(), origins: number };
        };
        // The same text of a macro can come from another use now
        if let Some(one) = old(&|_, one| one.mark == mark && (origins.is_none() || one.what.as_ref().is_some_and(|one| one.unplaced.is_empty() || one.origins == number))) {
            return one;
        }
        let _timed = Part::new(if about.is_some() { "reads a piece of ours" } else { "reads a piece of others" }, text.len() as u64);
        let none = FxHashMap::default();
        let dialect = Rusts { base: about.map_or(Path::new(""), |one| one.base), names: about.map_or(&none, |one| &one.names), copy: about.and_then(|one| one.how.copy.as_ref()), others: about.map_or(&none, |one| one.others) };
        let text = std::str::from_utf8(&text).unwrap_or("");
        let mut unit = crate::llvm::read(text, &dialect);
        erased_kinds(&mut unit, text, &dialect);
        says_caught(&mut unit);
        super::memory::in_sections(&mut unit, text);
        let heads = Arc::new(if about.is_some() { heads(&unit, text, &dialect) } else { Heads::default() });
        // The table of the library knows its own variables. The others are C's, such as `environ`, and anybody can change those
        let symbols = &unit.symbols;
        unit.outer.retain(|one| !symbols[one.symbol.at()].name.starts_with("_R") && !symbols[one.symbol.at()].name.starts_with("_ZN"));
        let unplaced = Arc::new(about.map_or(vec![], |about| own_places(&mut unit, about, uses, origins.flatten())));
        set_right(&mut unit);
        if crate::lang::asks_once() {
            for one in &mut unit.functions {
                one.blocks.iter_mut().for_each(|one| one.steps.shrink_to_fit());
                one.blocks.shrink_to_fit();
            }
            unit.functions.shrink_to_fit();
        }
        let what = Content { unit: Arc::new(unit), heads, unplaced, origins: number };
        // Whoever changes one gets a copy as long as it's in here. So it only stays if somebody will ask for it again
        let kept = (!crate::lang::asks_once()).then(|| what.clone());
        self.pieces.lock().unwrap().insert(path.clone(), Piece { mark, sizes: Sizes::new(text), what: kept, is_used: true });
        what
    }

    /// Forgets the pieces that nobody has asked for since the last time.
    pub fn forget(&self) {
        self.pieces.lock().unwrap().retain(|_, one| std::mem::take(&mut one.is_used));
        let mut packs = self.packs.lock().unwrap();
        let pieces = self.pieces.lock().unwrap();
        packs.retain(|file, _| pieces.contains_key(&part_of(file, 0)));
    }

    /// What all these pieces say about how big something is.
    pub fn sizes(&self) -> Sizes {
        let mut all = Sizes::default();
        self.pieces.lock().unwrap().values().for_each(|one| all.add(&one.sizes));
        all
    }
}

/// The text of a piece doesn't say where the macros are used that have written something in it. So this goes into its number as well.
fn seed_of(about: Option<&About<'_>>, uses: &Uses<'_>) -> u64 {
    let reads = about.map_or(&[][..], |one| one.reads);
    let lines = reads.iter().filter(|one| !one.macros.is_empty()).map(|one| format!("{} {:?}", one.file, one.macros.iter().map(|one| (one.first, one.last)).collect::<Vec<_>>()));
    let includes = reads.iter().filter(|one| one.text.contains("include!")).map(|one| format!("inc {} {:?}", one.file, one.included_at("")));
    let mut names: Vec<String> = about.iter().flat_map(|one| one.names.iter().chain(one.others)).map(|one| format!("{one:?}")).chain(lines).chain(includes).collect();
    names.sort();
    let mut around: Vec<_> = uses.around.iter().collect();
    around.sort();
    names.push(format!("{:?} {around:?} {:?} {}", uses.all, uses.handed, uses.is_open));
    super::plan::hash(names.concat().as_bytes())
}

/// What a crash has done before somebody catches it, see `library::add_caught`. Behind it stands the name of the function that catches it.
pub const CAUGHT: &str = "holds::caught ";

/// Each `catch_unwind` has a function of its own that runs after a crash.
fn says_caught(unit: &mut Unit) {
    for at in 0..unit.functions.len() {
        let one = &unit.functions[at];
        let name = unit.name(one.symbol).clone();
        if one.is_ours || !name.contains("do_catch") || !library::is_std_file(&unit.files[one.place.file as usize]) || !library::path_of(&name).ends_with("::do_catch") {
            continue;
        }
        let who = Who::Known(unit.symbol(&format!("{CAUGHT}{name}")));
        let one = &mut unit.functions[at];
        let place = one.place;
        if let Some(first) = one.blocks.first_mut() {
            first.steps.insert(0, Step { place, what: What::Call { to: None, kind: Kind::Nothing, who, args: vec![], if_crash: None } });
        }
    }
}

/// Types of the library that don't say what they keep. There, only the functions have kinds: `<RawTableInner>::drop_elements::<(u8, Box<dyn Any>)>`.
const ERASED: [&str; 1] = ["RawTableInner"];

/// If one of these kinds can have code in it, a call in there may come out of everything that the function gets, whatever its types say.
fn erased_kinds(unit: &mut Unit, text: &str, dialect: &Rusts<'_>) {
    let is_named = |text: &str| ERASED.iter().any(|one| memchr::memmem::find(text.as_bytes(), one.as_bytes()).is_some());
    if !is_named(text) {
        return;
    }
    let mut lines = vec![];
    for line in text.lines().filter(|one| one.starts_with('!')) {
        let Some((id, said)) = line[1..].split_once(" = ") else { continue };
        let Ok(id) = id.parse::<usize>() else { continue };
        lines.resize(lines.len().max(id + 1), "");
        lines[id] = said;
    }
    let mut types = Types::new(Metadata { lines: std::rc::Rc::new(lines) }, dialect);
    let mut found: FxHashSet<&str> = FxHashSet::default();
    for id in 0..types.metadata.lines.len() as u32 {
        let one = types.metadata.get(id);
        if one.is("DISubprogram") && is_named(one.text("linkageName")) {
            let kinds: Vec<_> = types.params(id).into_iter().map(|one| types.of(one.1)).collect();
            found.extend(kinds.into_iter().any(|one| types.hides_code(one)).then(|| one.text("linkageName")));
        }
    }
    for at in 0..unit.functions.len() {
        if found.contains(&**unit.name(unit.functions[at].symbol)) {
            unit.functions[at].inputs = Err("keeps something of a kind that its type doesn't say".into());
        }
    }
}

/// `!7 = distinct !DISubprogram(name: "wrap<shelf::Safe>", linkageName: "_R..", ..)`, `!9 = !DILocalVariable(name: "x", arg: 1, scope: !7, file: !1, line: 3, ..)`
fn heads(unit: &Unit, text: &str, dialect: &Rusts<'_>) -> Heads {
    let numbers: FxHashMap<&str, usize> = unit.functions.iter().enumerate().filter(|one| one.1.is_ours).map(|(at, one)| (&*unit.symbols[one.symbol.at()].name, at)).collect();
    let all = |kind: &'static str| {
        memchr::memmem::find_iter(text.as_bytes(), kind).map(move |at| {
            let begin = text[..at].rfind('\n').map_or(0, |one| one + 1);
            let line = text[begin..].lines().next().unwrap_or("");
            (line.split(' ').next().unwrap_or(""), line)
        }).collect::<Vec<_>>()
    };
    let part = |line: &'_ str, name: &str| Some(line.split_once(name)?.1.split(['"', ',', ')']).next()?.to_string());
    let (mut found, mut by_id) = (Heads::default(), FxHashMap::default());
    for (id, line) in all("!DISubprogram(name: \"") {
        let Some(name) = line.split_once("(name: \"").and_then(|one| one.1.split('"').next()) else { continue };
        let symbol = part(line, "linkageName: \"").unwrap_or(name.into());
        if let Some(number) = numbers.get(&*symbol).filter(|_| line.contains("DISPFlagDefinition")) {
            found.insert(*number, Head { name: name.into(), has_kinds: name.ends_with('>'), inputs: vec![] });
            by_id.insert(id.to_string(), *number);
        }
    }
    let files: FxHashMap<&str, Option<Text>> = all("!DIFile(filename: \"").into_iter().map(|(id, line)| {
        // A folder can be called `old, (2)`
        let name = |what: &str| line.split_once(what).and_then(|one| one.1.split('"').next()).unwrap_or_default();
        (id, dialect.ours(&Path::new(name("directory: \"")).join(name("(filename: \"")).to_string_lossy()))
    }).collect();
    for (_, line) in all("!DILocalVariable(name: \"") {
        let one = || {
            let (number, at) = (by_id.get(&part(line, " scope: ")?)?, part(line, " arg: ")?.parse::<usize>().ok()?.checked_sub(1)?);
            let file = files.get(&*part(line, " file: ")?).cloned().flatten();
            Some((*number, Named { at, name: bare(&part(line, "(name: \"")?).into(), file, line: part(line, " line: ")?.parse().ok()? }))
        };
        if let Some((number, named)) = one() {
            found.entry(number).or_default().inputs.push(named);
        }
    }
    found
}

/// Which compiled functions of the project stand where.
#[derive(Default)]
pub struct Places(FxHashMap<(Text, u32), Vec<(usize, usize)>>);

impl Places {
    pub fn new(units: &[Arc<Unit>]) -> Self {
        let mut all = Places::default();
        for (at, unit) in units.iter().enumerate() {
            for (number, one) in unit.functions.iter().enumerate().filter(|one| one.1.is_ours) {
                all.0.entry((unit.files[one.place.file as usize].clone(), one.place.line)).or_default().push((at, number));
            }
        }
        all
    }

    /// Only what this crate has compiled of the others. Nobody asks about the body of an `async` function there.
    pub fn of_others(units: &[Arc<Unit>], own: &[Arc<Read>]) -> Self {
        let mut all = Places::new(units);
        let own: FxHashSet<&Text> = own.iter().map(|one| &one.file).collect();
        all.0.retain(|place, _| !own.contains(&place.0));
        all.0.values_mut().for_each(|all| all.retain(|at| !is_later(units[at.0].name(units[at.0].functions[at.1].symbol))));
        all
    }

    /// All that the compiler has made from this function: the piece, and the place in there.
    pub fn of(&self, units: &[Arc<Unit>], file: &Text, one: &read::Function) -> Vec<(usize, usize)> {
        let short = bare(&one.short);
        // The body of an async one begins at its bracket
        let lines = one.top..=if one.is_async { one.last } else { one.head };
        let path = |at: &(usize, usize)| library::path_of(units[at.0].name(units[at.0].functions[at.1].symbol));
        let is_it = |path: &str| {
            let path = path.strip_suffix("::{closure#0}").filter(|_| one.is_async).unwrap_or(path);
            path.rsplit("::").next() == Some(short) || one.export_names.iter().any(|name| path == name)
        };
        let all: Vec<_> = lines.chain(one.macros_at.iter().copied().filter(|line| *line < one.top)).filter_map(|line| self.0.get(&(file.clone(), line))).flatten().map(|at| (*at, path(at))).filter(|one| is_it(&one.1)).collect();
        // If several stand in one line, it's the one with the same name in front
        let is_whole = |path: &str| path.split("::{closure").next().is_some_and(|path| path.ends_with(&format!("::{}", one.name)));
        let has_whole = !one.in_trait && all.iter().any(|one| is_whole(&one.1));
        all.into_iter().filter(|one| !has_whole || is_whole(&one.1)).map(|one| one.0).collect()
    }

    /// Every line that a step of one of them has.
    pub fn lines(&self, units: &[Arc<Unit>]) -> FxHashSet<(Text, u32)> {
        let of = |at: &(usize, usize)| units[at.0].functions[at.1].blocks.iter().flat_map(|one| &one.steps).map(|one| (units[at.0].files[one.place.file as usize].clone(), one.place.line)).collect::<FxHashSet<_>>();
        self.0.values().flatten().flat_map(of).collect()
    }

    /// All others, by the lines where they stand.
    pub fn all(&self) -> impl Iterator<Item = (&(Text, u32), &(usize, usize))> {
        self.0.iter().flat_map(|(place, all)| all.iter().map(move |one| (place, one)))
    }
}

/// The text of a constant stands twice in the copy: in a function of ours, where each line is the right one, and then once more, all of it in the last line,
/// see `copy::function_of`. So what's made from the second one gets the lines of the first one.
pub fn right_lines(units: &mut [Arc<Unit>], letters: &str) {
    let ours = format!("{letters}v");
    if !units.iter().flat_map(|one| &one.symbols).any(|one| one.name.contains(&ours)) {
        return;
    }
    // Its path without the functions of ours, and how many of them there are in it
    let path = |unit: &Unit, one: &Function| {
        let path = library::path_of(unit.name(one.symbol));
        let (mine, own): (Vec<&str>, Vec<&str>) = path.split("::").partition(|one| one.starts_with(&ours));
        (own.join("::"), mine.len())
    };
    let mut all: FxHashMap<String, Vec<(usize, usize, usize)>> = FxHashMap::default();
    for (at, unit) in units.iter().enumerate() {
        for (number, one) in unit.functions.iter().enumerate().filter(|one| one.1.is_ours) {
            let (path, count) = path(unit, one);
            all.entry(path).or_default().push((count, at, number));
        }
    }
    for all in all.into_values() {
        let Some(&(most, at, number)) = all.iter().max().filter(|one| one.0 > 0) else { continue };
        let lines: Vec<u32> = places(&mut units[at].functions[number].clone()).map(|one| one.line).collect();
        for (_, at, number) in all.into_iter().filter(|one| one.0 < most) {
            let one = &mut Arc::make_mut(&mut units[at]).functions[number];
            // The same code has the same steps
            let count = if places(one).count() == lines.len() { lines.len() } else { 1 };
            std::iter::zip(places(one), &lines).take(count).for_each(|one| one.0.line = *one.1);
        }
    }
}

/// Where this function begins, and every place in it.
fn places(one: &mut Function) -> impl Iterator<Item = &mut Place> {
    let inside = one.blocks.iter_mut().flat_map(|one| {
        let end = if let End::Crash(at, _) = &mut one.end { Some(at) } else { None };
        one.steps.iter_mut().map(|one| &mut one.place).chain(end)
    });
    std::iter::once(&mut one.place).chain(inside)
}

/// Whoever this is, it can do anything with what it gets.
const KEEPS: &str = "holds::keeps";

/// What a debug build defines gets another name, so that it calls its own functions.
pub fn renamed(units: Vec<Arc<Unit>>) -> Vec<Arc<Unit>> {
    let defined: FxHashSet<Text> = units.iter().flat_map(|one| &one.symbols).filter(|one| one.is != Is::Elsewhere).map(|one| one.name.clone()).collect();
    let rename = |mut unit: Unit| {
        for one in &mut unit.symbols {
            let (mark, name) = one.name.strip_prefix(CAUGHT).map_or(("", &*one.name), |name| (CAUGHT, name));
            if defined.contains(name) {
                one.name = format!("{mark}{DEBUG}{name}").into();
            }
        }
        unit.index.clear();
        Arc::new(unit)
    };
    // Whoever is the only one that has it doesn't need a copy
    if crate::lang::asks_once() { units.into_iter().map(|one| rename(Arc::unwrap_or_clone(one))).collect() } else { in_parallel(&units, |unit| rename((**unit).clone())) }
}

/// Stands in front of a name in C that belongs to something in a program, or that several crates give to something of their own. Nobody else in the project may
/// take one of these for what he calls by that name: another program has another one. Behind it are the crate and the name.
const IN_CRATE: &str = "holds::in ";
/// The same function, where the project itself calls it. See `listed.rs`.
pub const ASKED_BY_US: &str = "holds::asked by us ";

/// The name as it stands in the text: `hook` for `holds::in shelf hook`.
pub fn plain_name(name: &str) -> &str {
    let name = name.strip_prefix(ASKED_BY_US).unwrap_or(name);
    name.strip_prefix(IN_CRATE).and_then(|one| one.split_once(' ')).map_or(name, |one| one.1)
}

/// The names in C that something in these pieces has. What the compiler writes for an allocator has such a name in 1.85 and 1.86, and isn't meant.
pub fn plain_names<'a>(units: impl IntoIterator<Item = &'a Arc<Unit>>) -> FxHashSet<Text> {
    let is_plain = |one: &&Symbol| one.is != Is::Elsewhere && !one.is_private && !["_R", "_ZN", "__rust_", "holds::", DEBUG].iter().any(|begin| one.name.starts_with(begin));
    units.into_iter().flat_map(|one| one.symbols.iter().filter(is_plain)).map(|one| one.name.clone()).collect()
}

/// These are the pieces of one crate. What it has itself can only be meant by others if it's no program, and if it's not one of `twice`.
pub fn call_apart(units: &mut [Arc<Unit>], twice: &FxHashSet<Text>, call: &Call) {
    let mut names = plain_names(&*units);
    names.retain(|one| call.is_program() || twice.contains(one));
    for unit in units.iter_mut().filter(|one| one.symbols.iter().any(|one| names.contains(&one.name))) {
        let unit = Arc::make_mut(unit);
        unit.symbols.iter_mut().filter(|one| names.contains(&one.name)).for_each(|one| one.name = format!("{IN_CRATE}{} {}", call.stem, one.name).into());
        unit.index.clear();
    }
}

/// In these pieces, whoever calls one of these names gets to something in C that nobody else in the project has.
pub fn call_theirs(units: &mut [Arc<Unit>], names: &FxHashSet<Text>) {
    let is_meant = |one: &Symbol| one.is == Is::Elsewhere && names.contains(&one.name);
    for unit in units.iter_mut().filter(|one| one.symbols.iter().any(is_meant)) {
        let unit = Arc::make_mut(unit);
        unit.symbols.iter_mut().filter(|one| is_meant(one)).for_each(|one| one.name = format!("{IN_CRATE}C {}", one.name).into());
        unit.index.clear();
    }
}

/// What more than one of these crates calls by the same name.
pub fn called_twice<'a>(crates: impl IntoIterator<Item = &'a [Arc<Unit>]>) -> FxHashSet<Text> {
    let (mut once, mut twice) = (FxHashSet::default(), FxHashSet::default());
    for name in crates.into_iter().flat_map(plain_names) {
        if !once.insert(name.clone()) {
            twice.insert(name);
        }
    }
    twice
}

/// Is this what an `async` function does when somebody waits for it? For the compiler, that's a closure in it: `_RNC` and what it's in.
pub fn is_later(body: &str) -> bool {
    body.trim_start_matches(DEBUG).starts_with("_RNC")
}

/// Does it stand in a trait, for all types that have nothing of their own, or in a closure there? For the compiler, that's `Y` with the type, the trait and
/// the name, and `X` or `M` if it stands in an `impl`.
pub fn is_default(symbol: &str) -> bool {
    let mut path = symbol.trim_start_matches(DEBUG).strip_prefix("_R").unwrap_or("");
    while let Some(inner) = path.strip_prefix("NC").or(path.strip_prefix('I')) {
        path = inner;
    }
    path.starts_with("NvY")
}

/// An `async` closure (`async |x| ..`) compiles to a closure that returns a coroutine struct without
/// mentioning the coroutine's poll function by symbol. Link the parent closure to its coroutine body so
/// `core::ask` sees the body when the outer closure escapes or is returned.
pub fn link_async_closures(units: &mut [Arc<Unit>]) {
    let mut by_path: FxHashMap<String, (usize, usize)> = FxHashMap::default();
    let mut links: Vec<(usize, usize, Text)> = vec![];
    for (u, unit) in units.iter().enumerate() {
        for (f, fun) in unit.functions.iter().enumerate().filter(|(_, f)| f.is_ours) {
            by_path.entry(library::path_of(unit.name(fun.symbol))).or_insert((u, f));
        }
    }
    for unit in units.iter() {
        for fun in unit.functions.iter().filter(|f| f.is_ours) {
            let Ok([first, ..]) = fun.inputs.as_deref() else { continue };
            let (mut ty, mut is_coroutine) = (first.ty, false);
            for _ in 0..8 {
                ty = match &unit.types[ty.at()] {
                    Type::Struct { fields, .. } if fields.len() == 1 => fields[0].ty,
                    Type::Address { to, .. } => *to,
                    Type::Choice { name, .. } => {
                        is_coroutine = name.starts_with("{async_") || name.starts_with("{coroutine_");
                        break;
                    }
                    _ => break,
                };
            }
            if !is_coroutine {
                continue;
            }
            let sym = unit.name(fun.symbol);
            let path = library::path_of(sym);
            if let Some((parent, _)) = path.rsplit_once("::") && parent.ends_with('}') && let Some(&(pu, pf)) = by_path.get(parent) {
                links.push((pu, pf, sym.clone()));
            }
        }
    }
    for (u, f, child) in links {
        let unit = Arc::make_mut(&mut units[u]);
        let sym = unit.symbol(&child);
        let fun = &mut unit.functions[f];
        if let Some(block) = fun.blocks.first_mut() {
            let to = Reg::after(fun.registers);
            fun.registers += 1;
            block.steps.insert(0, Step { place: fun.place, what: What::Move { to, from: Val::Sym(sym, 0), plus: 0, by: vec![], within: 0 } });
        }
    }
}

/// Stands in front of the name of a function in a debug build.
pub const DEBUG: &str = "__dbg:";

/// Fast, because it has to get through everything that the compiler has written.
fn hash_of(bytes: &[u8], seed: u64) -> u64 {
    let (words, rest) = bytes.as_chunks::<8>();
    let more = |all: u64, one: u64| (all.rotate_left(5) ^ one).wrapping_mul(0x517cc1b727220a95);
    let all = words.iter().fold(seed ^ bytes.len() as u64, |all, one| more(all, u64::from_ne_bytes(*one)));
    rest.iter().fold(all, |all, one| more(all, *one as u64))
}

/// Which functions are the project's own, and where they stand. Gives those of which only `origins` can say it.
fn own_places(unit: &mut Unit, about: &About<'_>, uses: &Uses<'_>, origins: Option<&Origins>) -> Vec<Unplaced> {
    let own: FxHashMap<&Text, &Arc<Read>> = about.reads.iter().map(|one| (&one.file, one)).collect();
    // Also those of another crate of the project, but nobody needs to hear about each function that `bitflags!` writes
    let is_near: Vec<bool> = unit.files.iter().map(|one| [about.base].iter().chain(&about.near).any(|folder| about.base.join(&**one).starts_with(folder))).collect();
    let is_own: Vec<bool> = unit.files.iter().map(|one| about.names.values().any(|own| own == one)).collect();
    // Unless it's one that some macro has got from here
    let given: FxHashSet<&str> = about.reads.iter().flat_map(|one| &one.functions).filter(|one| one.is_input && one.has_body).map(|one| bare(&one.short)).collect();
    let mut unplaced = vec![];
    for number in 0..unit.functions.len() {
        let here = unit.functions[number].place;
        if let Some(read) = own.get(&unit.files[here.file as usize]) {
            keep_alone(unit, number, read);
        }
        let one = &mut unit.functions[number];
        let name = &unit.symbols[one.symbol.at()].name;
        let defined = Defined::new(name);
        // In the file of another crate, only what's that one's own stays there. The rest comes from a macro
        let is_of_crate = defined.as_ref().map_or_else(|| library::path_of(name).split("::").next().is_some_and(|one| one.trim_start_matches('<') == about.name) && !is_default(name), |one| one.name == about.name);
        one.is_ours &= is_own[here.file as usize] || !is_of_crate;
        // A name of C's doesn't say whose it is. But no crate leaves such a function to others, so it's from here
        let is_c = !is_own[here.file as usize] && !name.starts_with("_R");
        let macro_at = |place: Place| own.get(&unit.files[place.file as usize])?.macros.iter().find(|one| (one.first..=one.last).contains(&place.line));
        let made_by = macro_at(here).map(|one| (one.name.clone(), one.first..=one.last));
        if one.is_ours && made_by.is_none() && !is_c && !name.contains(about.letters) {
            continue;
        }
        let name = &name.clone();
        let path = library::path_of(name);
        if name.contains(about.letters) && is_check(&path, about.letters) {
            let one = &mut unit.functions[number];
            one.is_ours = false;
            // Some inputs had to get a name of ours there, see `copy::check`
            for (at, input) in one.inputs.iter_mut().flatten().enumerate() {
                if let Some((_, own)) = input.name.strip_prefix(about.letters).and_then(|one| one.split_once('_')) {
                    input.name = if own.starts_with(|one: char| one.is_ascii_digit()) { format!("input {}", at + 1).into() } else { own.into() };
                }
            }
            continue;
        }
        // It hands the value of a constant to its input, see `copy::function_of`. But no example shall name that one, so it's somebody else who gets it
        if name.contains(about.letters) && path.rsplit("::").next().is_some_and(|one| one.starts_with(about.letters)) {
            let (keeps, none) = (unit.symbol(KEEPS), unit.add_type(Type::Unknown { size: 8, why: "is ours".into(), has_code: false }));
            let one = &mut unit.functions[number];
            one.inputs.iter_mut().flatten().for_each(|one| one.ty = none);
            for step in one.blocks.iter_mut().flat_map(|one| &mut one.steps) {
                if let What::Call { who: who @ Who::Value(_), .. } = &mut step.what {
                    *who = Who::Known(keeps);
                }
            }
        }
        let one = &unit.functions[number];
        if own.get(&unit.files[here.file as usize]).is_some_and(|read| read.is_derived(here.line, &library::shown(name))) {
            continue;
        }
        let first = one.blocks.iter().flat_map(|one| &one.steps).map(|one| one.place).find(|one| one.line > 0 && *one != here).filter(|one| is_own[one.file as usize]);
        // A macro has written it, maybe one of another crate. Then it belongs to where that's used, and so does everything from the macro's own text
        let is_given = || first.is_none() && path.rsplit("::").find(|one| !one.starts_with('{')).is_some_and(|one| given.contains(one));
        if made_by.is_some() || (is_c || !one.is_ours && is_of_crate) && (is_near[here.file as usize] || is_given()) {
            let only = made_by.as_ref().and_then(|made| uses.only(&made.0, defined.as_ref().map(|one| &*one.path))).map(|one| (one.0.clone(), one.1));
            let used = only.or_else(|| {
                let file = &unit.files[here.file as usize];
                let (lines, is_seen) = made_by.as_ref().map_or((0..=u32::MAX, false), |made| (made.1.clone(), uses.are_all_in(&made.0, file)));
                unplaced.push(Unplaced { symbol: name.clone(), file: file.clone(), lines, is_seen });
                let all = std::iter::successors(defined.clone(), Defined::around);
                let (file, line) = all.into_iter().find_map(|one| origins?.of(&one)).or_else(|| origins?.named(name))?;
                Some((about.names.get(&about.how.real(file))?.clone(), *line))
            });
            if let Some((name, line)) = used {
                let file = unit.files.iter().position(|one| *one == name).unwrap_or_else(|| {
                    unit.files.push(name);
                    unit.files.len() - 1
                }) as u32;
                let place = Place { file, line };
                let is_text = |one: &Place| one.file == here.file && made_by.as_ref().is_none_or(|made| made.1.contains(&one.line));
                let one = &mut unit.functions[number];
                one.is_ours = true;
                places(one).enumerate().filter(|one| one.0 == 0 || is_text(one.1)).for_each(|one| *one.1 = place);
                continue;
            }
        }
        if let Some(first) = first {
            let one = &mut unit.functions[number];
            (one.is_ours, one.place) = (true, first);
        }
    }
    move_included(unit, &own, &is_own);
    unplaced
}

/// Nobody else has what comes in as `&mut`, also if there's a cell in it. Only behind another `&` that's not so, see `types.rs`.
fn keep_alone(unit: &mut Unit, number: usize, read: &Read) {
    let one = &unit.functions[number];
    let path = library::path_of(&unit.symbols[one.symbol.at()].name);
    let name = path.rsplit("::").next().unwrap_or("");
    let Some(of) = read.functions.iter().find(|of| (of.first..=of.last).contains(&one.place.line) && super::read::bare(&of.short) == name) else { return };
    let is_mut = |name: &str| of.inputs.iter().any(|one| one.name == name && read.is_mut(one));
    let found = one.inputs.iter().flatten().enumerate().filter(|(_, input)| is_mut(&input.name));
    let found: Vec<(usize, TypeId)> = found.filter_map(|(at, input)| match &unit.types[input.ty.at()] {
        Type::Address { to, access: Access::Many | Access::Shared, .. } => Some((at, *to)),
        _ => None,
    }).collect();
    for (at, to) in found {
        let ty = unit.add_type(Type::Address { to, may_be_null: false, access: Access::Alone });
        if let Ok(inputs) = &mut unit.functions[number].inputs {
            inputs[at].ty = ty;
        }
    }
}

/// Steps in a piece that `include!` brought into a function get the line of that `include!`.
fn move_included(unit: &mut Unit, own: &FxHashMap<&Text, &Arc<Read>>, is_own: &[bool]) {
    let (files, functions) = (&unit.files, &mut unit.functions);
    for one in functions.iter_mut().filter(|one| one.is_ours) {
        let here = one.place;
        let has_other = one.blocks.iter().flat_map(|b| b.steps.iter().map(|s| s.place).chain(match b.end { End::Crash(p, _) => Some(p), _ => None })).any(|p| p.file != here.file && is_own[p.file as usize]);
        if !has_other {
            continue;
        }
        let Some(read) = own.get(&files[here.file as usize]) else { continue };
        for p in places(one).skip(1).filter(|p| p.file != here.file && is_own[p.file as usize]) {
            if let Some(line) = read.include_in(here.line, &files[p.file as usize]) {
                *p = Place { file: here.file, line };
            }
        }
    }
}

/// One of ours that says whether a line fits. Those that begin with `v` have the value of a constant.
pub fn is_check(path: &str, letters: &str) -> bool {
    path.rsplit("::").next().and_then(|one| one.strip_prefix(letters)).is_some_and(|one| one.starts_with(|one: char| one.is_ascii_digit()))
}

/// Between two turns, an `async` function keeps its variables. Not every value can be there, and only its own code knows which ones.
fn hide_what_waits(unit: &mut Unit) {
    // 0 is before the first turn, 1 is behind the last one, and 2 is after a crash
    let waits = |one: &Case| one.tag.is_none_or(|tag| tag > 2);
    let mut later: BTreeMap<usize, Vec<Case>> = BTreeMap::new();
    for (at, one) in unit.types.iter_mut().enumerate() {
        match one {
            Type::Choice { name, cases, .. } if name.starts_with("{async_") => {
                cases.iter_mut().filter(|one| one.tag == Some(0)).for_each(|one| one.name = "async".into());
                later.insert(at, cases.clone());
            }
            // An example then says `async { month: 13 }`
            Type::Struct { name, fields, .. } if name.starts_with("Pin<") && fields.len() == 1 => (*name, fields[0].name) = ("".into(), "0".into()),
            _ => {}
        }
    }
    // Nobody ever waits for one that never waits itself
    loop {
        let ready: Vec<usize> = later.iter().filter(|one| !one.1.iter().any(waits)).map(|one| *one.0).collect();
        let is_ready = |one: &Case| waits(one) && one.fields.iter().any(|one| &*one.name == "__awaitee" && ready.contains(&one.ty.at()));
        let count = later.values().map(Vec::len).sum::<usize>();
        later.values_mut().for_each(|all| all.retain(|one| !is_ready(one)));
        if later.values().map(Vec::len).sum::<usize>() == count {
            break;
        }
    }
    for (at, mut all) in later {
        for field in all.iter_mut().filter(|one| waits(one)).flat_map(|one| &mut one.fields) {
            field.ty = unit.add_type(Type::Unknown { size: unit.size_of(field.ty), why: "is what it has kept over an `.await`".into(), has_code: true });
        }
        if let Type::Choice { cases, .. } = &mut unit.types[at] {
            *cases = all;
        }
    }
}

/// What an `async` function has got lies in the first case of the type that its body works on, and nobody can change it there. So the limits still count.
/// False: this isn't a number.
pub fn limit_later(unit: &mut Unit, body: usize, input: &str, ranges: &[(i128, i128)]) -> bool {
    let Ok([of, ..]) = unit.functions[body].inputs.as_deref() else { return false };
    let mut at = of.ty;
    // `Pin<&mut {async_fn_env#0}>`
    let mut of = {
        let mut found = None;
        for _ in 0..8 {
            at = match &unit.types[at.at()] {
                Type::Struct { fields, .. } if fields.len() == 1 => fields[0].ty,
                Type::Address { to, .. } => *to,
                one => {
                    found = Some(one.clone());
                    break;
                }
            };
        }
        let Some(one) = found else { return false };
        one
    };
    let Type::Choice { cases, .. } = &mut of else { return false };
    let Some(field) = cases.iter_mut().filter(|one| one.tag == Some(0)).flat_map(|one| &mut one.fields).find(|one| &*one.name == input) else { return false };
    let Type::Num { bits: bits @ 1..=64, signed, only: None, shown } = unit.types[field.ty.at()] else { return false };
    let (least, most) = if signed { (-1 << (bits - 1), (1 << (bits - 1)) - 1) } else { (0, (1 << bits) - 1) };
    let mut only: Vec<(i128, i128)> = ranges.iter().map(|one| (one.0.max(least), one.1.min(most))).filter(|one| one.0 <= one.1).collect();
    only.sort_unstable();
    if only.is_empty() {
        return false;
    }
    field.ty = unit.add_type(Type::Num { bits, signed, only: Some(only.into()), shown });
    unit.types[at.at()] = of;
    true
}

fn set_right(unit: &mut Unit) {
    hide_what_waits(unit);
    // `std::thread` asks for `RUST_MIN_STACK`, and nobody means that when they say that a function needs the environment. And who waits for some time needs
    // no clock for it, although the library looks at one: only `waits`
    let is_quiet = |name: &str| {
        name.contains("var_os") && library::path_of(name) == "std::env::var_os" || name.contains("7Instant") && ["std::time::Instant::now", "std::time::Instant::elapsed"].contains(&&*library::path_of(name))
    };
    let quiet = unit.symbols.iter().any(|one| is_quiet(&one.name)).then(|| unit.symbol(library::QUIET));
    let (symbols, files) = (&unit.symbols, &unit.files);
    for one in &mut unit.functions {
        if one.is_ours || !library::is_std_file(&files[one.place.file as usize]) {
            continue;
        }
        let name = &symbols[one.symbol.at()].name;
        let path = library::path_of(name);
        // Whoever calls `std::process::abort` means it. A debug build has some that check something, such as whether a file that gets closed is still open
        if !path.starts_with("std::process::") {
            forget_last_words(one, symbols);
        }
        let asks_for = if path.starts_with("std::thread::") && path.contains("::spawn") { "var_os" } else if path.starts_with("std::sync::") && path.contains("::wait_timeout") { "7Instant" } else { continue };
        for step in one.blocks.iter_mut().flat_map(|one| &mut one.steps) {
            if let (What::Call { who: Who::Known(name), .. }, Some(quiet)) = (&mut step.what, quiet) && symbols[name.at()].name.contains(asks_for) && is_quiet(&symbols[name.at()].name) {
                *name = quiet;
            }
        }
    }
}

/// `rtabort!` says something and ends the program. If the library does that by itself, it's like a crash. So what stands in blocks that lead nowhere
/// else doesn't count.
fn forget_last_words(fun: &mut Function, symbols: &[Symbol]) {
    let aborts = |step: &Step| match &step.what {
        What::Call { who: Who::Known(name), .. } => {
            let path = library::path_of(&symbols[name.at()].name);
            path == "std::process::abort" || path.ends_with("::abort_internal")
        }
        _ => false,
    };
    let mut last: Vec<bool> = fun.blocks.iter().map(|one| matches!(one.end, End::Crash(..)) && one.steps.iter().any(aborts)).collect();
    let mut is_new = last.contains(&true);
    while std::mem::take(&mut is_new) {
        for (at, block) in fun.blocks.iter().enumerate() {
            let is_last = |to: &Jump| last[to.to.at()];
            let leads_there = match &block.end {
                End::Goto(to) => is_last(to),
                End::If { yes, no, .. } => is_last(yes) && is_last(no),
                End::Switch { cases, other, .. } => is_last(other) && cases.iter().all(|one| is_last(&one.1)),
                End::Give(_) | End::Crash(..) | End::Never => false,
            };
            if leads_there && !last[at] {
                (last[at], is_new) = (true, true);
            }
        }
    }
    for (block, _) in std::iter::zip(&mut fun.blocks, last).filter(|one| one.1) {
        block.steps.clear();
        block.end = End::Crash(fun.place, Thrown::Nothing);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_macro_with_one_use_is_known_by_its_text() {
        let line = |rest: &str, path: Option<&str>| {
            let reads = [Arc::new(read::read("a.rs", &format!("macro_rules! make {{ () => {{ fn made() {{}} }} }}\n{rest}")))];
            Uses::new(&reads, false).only("make", path).map(|one| one.1)
        };
        let made = Some("shop::made");
        assert_eq!(line("make!();", made), Some(2));
        assert_eq!(line("macro_rules! more { () => { make!(); } }\nmore!();", made), Some(3));
        // These name it, and nobody uses it there
        assert_eq!(line("fn make() {}\npub(crate) use make;\nmod b { crate::make!(); }", Some("shop::b::made")), Some(4));
        // A function's path says what stands in it. Without a path, it can be either of them
        assert_eq!(line("fn one() { make!(); }\nfn two() { make!(); }", Some("shop::two::made")), Some(3));
        assert_eq!(line("fn one() { make!(); }\nmake!();", made), Some(3));
        assert_eq!(line("fn one() { make!(); }\nmake!();", None), None);
        assert_eq!(line("make!();\nmod b { make!(); }", Some("shop::b::made")), None);
        // Somebody else uses it, or could do so
        let others = [
            "", "other!(make);", "use make as more;\nmore!();", "#[other(make)] fn b() {}", "include!(\"b\");", "macro_rules! more { ($it:ident) => { $it!(); } }",
            "macro_rules! more { () => { macro_rules! again { () => {} } } }",
        ];
        for rest in others {
            assert_eq!(line(&format!("make!();\n{rest}"), made), Some(2).filter(|_| rest.is_empty()), "{rest}");
        }
        let own = Arc::new(read::read("a.rs", "macro_rules! make { () => { fn made() {} } }\nmake!();"));
        for unread in [None, Some("it has more than 64 MB".to_string())] {
            let (mut other, is_known) = (read::read("b.rs", ""), unread.is_none());
            other.unread = unread;
            assert_eq!(Uses::new(&[own.clone(), Arc::new(other)], false).only("make", made).is_some(), is_known);
        }
        // Whoever asks about the file of the macro sees all that it writes, unless some of that is written into another one
        let is_seen = |rest: &str, other: &str| {
            let reads = [("a.rs", format!("macro_rules! make {{ () => {{ fn made() {{}} }} }}\n{rest}")), ("b.rs", other.into())].map(|(file, text)| Arc::new(read::read(file, &text)));
            [false, true].map(|has_all| Uses::new(&reads, has_all).are_all_in("make", &reads[0].file))
        };
        let more = "macro_rules! more { () => { make!(); } }";
        for rest in ["make!();", "make!();\nmod b { make!(); }", &format!("{more}\nmore!();")] {
            assert_eq!(is_seen(rest, ""), [true; 2], "{rest}");
        }
        for (rest, other) in [("", ""), ("", "make!();"), ("make!();", "fn b() { crate::make!(); }"), (&format!("make!();\n{more}"), "more!();")] {
            assert_eq!(is_seen(rest, other), [false; 2], "{rest} {other}");
        }
        // What `include!` brings in is one of these files, if these are all
        for rest in others.into_iter().filter(|one| !one.is_empty()) {
            let wanted = [false, rest.starts_with("include!")];
            assert_eq!((is_seen(&format!("make!();\n{rest}"), ""), is_seen("make!();", rest)), (wanted, wanted), "{rest}");
        }
    }

    #[test]
    fn a_name_has_others_in_it() {
        let has = |symbol: &str, all: &[&str]| names_one_of(symbol, &all.iter().map(|one| one.to_string()).collect());
        let mapped = "_RINvYINtNtNtNtCs4NRVxsYgnAr_4core4iter8adapters6copied6CopiedINtNtNtBc_5slice4iter4IterhEENtNtNtBa_6traits8iterator8Iterator3maphNvCs40aY8439DO_4shop4daysEB25_";
        let (own, new, list) = ("_RNvCs40aY8439DO_4shop4days", "_RNvMCs40aY8439DO_4shopNtB2_5Month3new", "_RNvMNtCscdodAO9FK5_5alloc3vecINtB2_3VechE3newCs40aY8439DO_4shop");
        for (symbol, all, wanted) in [
            (own, vec!["days"], true), (own, vec!["day", "ays", "day_s"], false), (mapped, vec!["days"], true), (mapped, vec!["years"], false), (new, vec!["new"], true), ("__dbg:_RNvCs40aY8439DO_4shop4days", vec!["days"], true),
            // That's the one of `Vec`, and nobody can give that one limits
            (list, vec!["new"], false), (list, vec!["new", "vec"], true),
            // Names of C's, and of what LLVM has in itself. A name with other letters than these is written in another way
            ("days", vec!["years"], true), ("memcpy", vec!["memcpy"], false), ("llvm.ctpop.i8", vec!["days"], false), (own, vec!["j\u{fc}nger"], true),
        ] {
            assert_eq!(has(symbol, &all), wanted, "{symbol} {all:?}");
        }
    }
}

/// A crate that was packed and can't be read any more isn't one with nothing in it: whoever calls it has to hear that.
#[test]
fn a_damaged_pack_is_never_empty() {
    let top = crate::lang::Passing::new(&std::env::temp_dir().join("holds-tests"));
    let file = top.0.join("pieces");
    for bytes in [&b""[..], b"short", &[0; 100]] {
        std::fs::write(&file, bytes).unwrap();
        let made = Made { units: vec![file.clone()], is_old: true, ..Made::default() };
        let all = Known::default().of_others(&[&made]);
        assert!(all.len() == 1 && all[0].len() == 1 && all[0][0].unread.as_ref().is_some_and(|one| one.why.contains("damaged")), "{all:?}");
        assert!(!file.exists(), "the next run has to make it again");
    }
}
