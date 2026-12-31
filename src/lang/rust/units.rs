//! What the compiled pieces of a crate say, after what's special about Rust has been set right in them.

use super::build::{Copy, Made};
use super::library;
use super::read::{self, IsSet, MacroUse, Read, bare};
use super::types::Rusts;
use crate::llvm::Dialect;
use crate::llvm::debug::{Metadata, Types};
use crate::core::check::in_parallel;
use crate::core::form::{Access, Case, End, Function, Is, Jump, Kind, Place, Step, Symbol, Text, Type, TypeId, Unit, Val, What, Who};
use rustc_hash::{FxHashMap, FxHashSet};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Each piece with a number for its text. The core knows an old one again if it's really the same.
#[derive(Default)]
pub struct Known(Mutex<FxHashMap<PathBuf, Piece>>);

/// What the compiler says about the heads of its functions, by their place in the piece.
pub type Heads = FxHashMap<usize, Head>;

#[derive(Default)]
pub struct Head {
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
    unit: Arc<Unit>,
    heads: Arc<Heads>,
    /// Somebody has asked for it since the last `forget`.
    is_used: bool,
}

type Use<'a> = (&'a Text, MacroUse<'a>);

/// What there is to know about a crate of the project before its pieces can be read.
pub struct About<'a> {
    pub name: &'a str,
    pub base: &'a Path,
    /// The folders of all packages that belong to the project. They may lie somewhere else.
    pub near: Vec<&'a Path>,
    pub copy: Option<&'a Copy>,
    /// Its files, and how they're called.
    pub names: FxHashMap<PathBuf, Text>,
    /// The files of the other crates, and their copies. What's generic or `#[inline]` in there gets compiled in this one, too.
    pub others: &'a FxHashMap<PathBuf, Text>,
    pub reads: &'a [Arc<Read>],
    pub is_set: IsSet<'a>,
    /// What the functions that we've put in begin with.
    pub letters: &'a str,
}

impl Known {
    /// `about`: nothing for a crate that isn't the project's own.
    pub fn units(&self, made: &Made, about: Option<&About<'_>>) -> Vec<(Arc<Unit>, Arc<Heads>)> {
        // The text of a piece doesn't say where the macros are used that have written something in it
        let (reads, is_set) = about.map_or((&[][..], &(|_: &str| true) as IsSet<'_>), |one| (one.reads, one.is_set));
        let macros: FxHashSet<&str> = reads.iter().flat_map(|one| &one.macros).map(|one| &*one.name).collect();
        let uses: Vec<Use<'_>> = reads.iter().flat_map(|read| read.uses_of_macros(&macros, is_set).into_iter().map(|one| (&read.file, one))).collect();
        let lines = reads.iter().filter(|one| !one.macros.is_empty()).map(|one| format!("{} {:?}", one.file, one.macros.iter().map(|one| (one.first, one.last)).collect::<Vec<_>>()));
        let includes = reads.iter().filter(|one| one.text.contains("include!")).map(|one| format!("inc {} {:?}", one.file, one.included_at("")));
        let mut names: Vec<String> = about.iter().flat_map(|one| one.names.iter().chain(one.others)).map(|one| format!("{one:?}")).chain(lines).chain(includes).chain(uses.iter().map(|one| format!("{one:?}"))).collect();
        names.sort();
        let seed = super::plan::hash(names.concat().as_bytes());
        in_parallel(&made.units, |path| {
            // The compiler finds a new name for the same piece each time
            let old = |is_it: &dyn Fn(&PathBuf, &Piece) -> bool| {
                let mut all = self.0.lock().unwrap();
                let one = all.iter_mut().find(|one| is_it(one.0, one.1))?.1;
                one.is_used = true;
                Some((one.unit.clone(), one.heads.clone()))
            };
            if made.is_old && about.is_none() && let Some(unit) = old(&|one, _| one == path) {
                return unit;
            }
            let text = std::fs::read(path).unwrap_or_default();
            let mark = hash_of(&text, seed);
            if let Some(unit) = old(&|_, one| one.mark == mark) {
                return unit;
            }
            let none = FxHashMap::default();
            let dialect = Rusts { base: about.map_or(Path::new(""), |one| one.base), names: about.map_or(&none, |one| &one.names), copy: about.and_then(|one| one.copy), others: about.map_or(&none, |one| one.others) };
            let text = std::str::from_utf8(&text).unwrap_or("");
            let mut unit = crate::llvm::read(text, &dialect);
            erased_kinds(&mut unit, text, &dialect);
            says_caught(&mut unit);
            let heads = Arc::new(if about.is_some() { heads(&unit, text, &dialect) } else { Heads::default() });
            // The table of the library knows its own variables. The others are C's, such as `environ`, and anybody can change those
            let symbols = &unit.symbols;
            unit.outer.retain(|one| !symbols[one.symbol as usize].name.starts_with("_R") && !symbols[one.symbol as usize].name.starts_with("_ZN"));
            if let Some(about) = about {
                own_places(&mut unit, about, &uses);
            }
            set_right(&mut unit);
            let unit = Arc::new(unit);
            self.0.lock().unwrap().insert(path.clone(), Piece { mark, unit: unit.clone(), heads: heads.clone(), is_used: true });
            (unit, heads)
        })
    }

    /// Forgets the pieces that nobody has asked for since the last time.
    pub fn forget(&self) {
        self.0.lock().unwrap().retain(|_, one| std::mem::take(&mut one.is_used));
    }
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
    let numbers: FxHashMap<&str, usize> = unit.functions.iter().enumerate().filter(|one| one.1.is_ours).map(|(at, one)| (&*unit.symbols[one.symbol as usize].name, at)).collect();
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
            found.insert(*number, Head { has_kinds: name.ends_with('>'), inputs: vec![] });
            by_id.insert(id.to_string(), *number);
        }
    }
    let files: FxHashMap<&str, Option<Text>> = all("!DIFile(filename: \"").into_iter().map(|(id, line)| {
        let folder = part(line, "directory: \"").unwrap_or_default();
        (id, dialect.ours(&Path::new(&folder).join(part(line, "(filename: \"").unwrap_or_default()).to_string_lossy()))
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
        let end = if let End::Crash(at) = &mut one.end { Some(at) } else { None };
        one.steps.iter_mut().map(|one| &mut one.place).chain(end)
    });
    std::iter::once(&mut one.place).chain(inside)
}

/// Whoever this is, it can do anything with what it gets.
const KEEPS: &str = "holds::keeps";

/// What a debug build defines gets another name, so that it calls its own functions.
pub fn renamed(units: Vec<Arc<Unit>>) -> Vec<Arc<Unit>> {
    let defined: FxHashSet<Text> = units.iter().flat_map(|one| &one.symbols).filter(|one| one.is != Is::Elsewhere).map(|one| one.name.clone()).collect();
    in_parallel(&units, |unit| {
        let mut unit = (**unit).clone();
        for one in unit.symbols.iter_mut().filter(|one| defined.contains(&one.name)) {
            one.name = format!("{DEBUG}{}", one.name).into();
        }
        unit.index.clear();
        Arc::new(unit)
    })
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
                ty = match &unit.types[ty as usize] {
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
            let to = fun.registers;
            fun.registers += 1;
            block.steps.insert(0, Step { place: fun.place, what: What::Move { to, from: Val::Sym(sym, 0), plus: 0, by: vec![] } });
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

/// Which functions are the project's own, and where they stand.
fn own_places(unit: &mut Unit, about: &About<'_>, uses: &[Use<'_>]) {
    let own: FxHashMap<&Text, &Arc<Read>> = about.reads.iter().map(|one| (&one.file, one)).collect();
    // Also those of another crate of the project, but nobody needs to hear about each function that `bitflags!` writes
    let is_near: Vec<bool> = unit.files.iter().map(|one| [about.base].iter().chain(&about.near).any(|folder| about.base.join(&**one).starts_with(folder))).collect();
    let is_own: Vec<bool> = unit.files.iter().map(|one| about.names.values().any(|own| own == one)).collect();
    for number in 0..unit.functions.len() {
        let here = unit.functions[number].place;
        if let Some(read) = own.get(&unit.files[here.file as usize]) {
            keep_alone(unit, number, read);
        }
        let one = &mut unit.functions[number];
        let name = &unit.symbols[one.symbol as usize].name;
        let here = one.place;
        // In the file of another crate, only what's that one's own stays there. The rest comes from a macro
        let is_of_crate = library::path_of(name).split("::").next().is_some_and(|one| one.trim_start_matches('<') == about.name);
        one.is_ours &= is_own[here.file as usize] || !is_of_crate || is_default(name);
        let macro_at = |place: Place| own.get(&unit.files[place.file as usize])?.macros.iter().find(|one| (one.first..=one.last).contains(&place.line));
        let made_by = macro_at(here).map(|one| (one.name.clone(), one.first..=one.last));
        if one.is_ours && made_by.is_none() && !name.contains(about.letters) {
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
        // A macro has written it, maybe one of another crate. Then it belongs to where that's used, and so does everything from the macro's own text
        if own.get(&unit.files[here.file as usize]).is_some_and(|read| read.is_derived(here.line, &library::shown(name))) {
            continue;
        }
        if made_by.is_some() || !one.is_ours && is_of_crate && is_near[here.file as usize] {
            let parts: FxHashSet<&str> = path.split(|one: char| !one.is_alphanumeric() && one != '_').filter(|one| !one.is_empty() && *one != about.name).collect();
            let fits = |used: &MacroUse<'_>| 2 * parts.iter().filter(|one| used.names.contains(*one)).count() + made_by.as_ref().is_some_and(|one| one.0 == used.name) as usize;
            let best = uses.iter().map(|one| fits(&one.1)).max().unwrap_or(0);
            let mut all = uses.iter().filter(|one| best > 0 && fits(&one.1) == best);
            if let (Some((file, used)), None) = (all.next(), all.next()) {
                let file = unit.files.iter().position(|one| one == *file).unwrap_or_else(|| {
                    unit.files.push((*file).clone());
                    unit.files.len() - 1
                }) as u32;
                let place = Place { file, line: used.line };
                let is_text = |one: &Place| one.file == here.file && made_by.as_ref().is_none_or(|made| made.1.contains(&one.line));
                let one = &mut unit.functions[number];
                one.is_ours = true;
                places(one).enumerate().filter(|one| one.0 == 0 || is_text(one.1)).for_each(|one| *one.1 = place);
                continue;
            }
        }
        let one = &mut unit.functions[number];
        let first = one.blocks.iter().flat_map(|one| &one.steps).map(|one| one.place).find(|one| one.line > 0 && *one != here);
        if let Some(first) = first.filter(|one| is_own[one.file as usize]) {
            (one.is_ours, one.place) = (true, first);
        }
    }
    move_included(unit, &own, &is_own);
}

/// Nobody else has what comes in as `&mut`, also if there's a cell in it. Only behind another `&` that's not so, see `types.rs`.
fn keep_alone(unit: &mut Unit, number: usize, read: &Read) {
    let one = &unit.functions[number];
    let path = library::path_of(&unit.symbols[one.symbol as usize].name);
    let name = path.rsplit("::").next().unwrap_or("");
    let Some(of) = read.functions.iter().find(|of| (of.first..=of.last).contains(&one.place.line) && super::read::bare(&of.short) == name) else { return };
    let is_mut = |name: &str| of.inputs.iter().any(|one| one.name == name && read.is_mut(one));
    let found = one.inputs.iter().flatten().enumerate().filter(|(_, input)| is_mut(&input.name));
    let found: Vec<(usize, TypeId)> = found.filter_map(|(at, input)| match &unit.types[input.ty as usize] {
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
        let has_other = one.blocks.iter().flat_map(|b| b.steps.iter().map(|s| s.place).chain(match b.end { End::Crash(p) => Some(p), _ => None })).any(|p| p.file != here.file && is_own[p.file as usize]);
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
        let is_ready = |one: &Case| waits(one) && one.fields.iter().any(|one| &*one.name == "__awaitee" && ready.contains(&(one.ty as usize)));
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
            at = match &unit.types[at as usize] {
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
    let Type::Num { bits: bits @ 1..=64, signed, only: None, shown } = unit.types[field.ty as usize] else { return false };
    let (least, most) = if signed { (-1 << (bits - 1), (1 << (bits - 1)) - 1) } else { (0, (1 << bits) - 1) };
    let mut only: Vec<(i128, i128)> = ranges.iter().map(|one| (one.0.max(least), one.1.min(most))).filter(|one| one.0 <= one.1).collect();
    only.sort_unstable();
    if only.is_empty() {
        return false;
    }
    field.ty = unit.add_type(Type::Num { bits, signed, only: Some(only.into()), shown });
    unit.types[at as usize] = of;
    true
}

fn set_right(unit: &mut Unit) {
    hide_what_waits(unit);
    let is_quiet = |name: &str| {
        name.contains("var_os") && library::path_of(name) == "std::env::var_os"
    };
    let quiet = unit.symbols.iter().any(|one| is_quiet(&one.name)).then(|| unit.symbol(library::QUIET));
    let (symbols, files) = (&unit.symbols, &unit.files);
    for one in &mut unit.functions {
        if one.is_ours || !library::is_std_file(&files[one.place.file as usize]) {
            continue;
        }
        let name = &symbols[one.symbol as usize].name;
        let path = library::path_of(name);
        // Whoever calls `std::process::abort` means it. A debug build has some that check something, such as whether a file that gets closed is still open
        if !path.starts_with("std::process::") {
            forget_last_words(one, symbols);
        }
        // `std::thread` asks for `RUST_MIN_STACK`. Nobody means that when they say that a function needs the environment
        if path.starts_with("std::thread::") && path.contains("::spawn") {
            for step in one.blocks.iter_mut().flat_map(|one| &mut one.steps) {
                if let (What::Call { who: Who::Known(name), .. }, Some(quiet)) = (&mut step.what, quiet) && is_quiet(&symbols[*name as usize].name) {
                    *name = quiet;
                }
            }
        }
    }
}

/// `rtabort!` says something and ends the program. If the library does that by itself, it's like a crash. So what stands in blocks that lead nowhere
/// else doesn't count.
fn forget_last_words(fun: &mut Function, symbols: &[Symbol]) {
    let aborts = |step: &Step| match &step.what {
        What::Call { who: Who::Known(name), .. } => {
            let path = library::path_of(&symbols[*name as usize].name);
            path == "std::process::abort" || path.ends_with("::abort_internal")
        }
        _ => false,
    };
    let mut last: Vec<bool> = fun.blocks.iter().map(|one| matches!(one.end, End::Crash(_)) && one.steps.iter().any(aborts)).collect();
    let mut is_new = last.contains(&true);
    while std::mem::take(&mut is_new) {
        for (at, block) in fun.blocks.iter().enumerate() {
            let is_last = |to: &Jump| last[to.to as usize];
            let leads_there = match &block.end {
                End::Goto(to) => is_last(to),
                End::If { yes, no, .. } => is_last(yes) && is_last(no),
                End::Switch { cases, other, .. } => is_last(other) && cases.iter().all(|one| is_last(&one.1)),
                End::Give(_) | End::Crash(_) | End::Never => false,
            };
            if leads_there && !last[at] {
                (last[at], is_new) = (true, true);
            }
        }
    }
    for (block, _) in std::iter::zip(&mut fun.blocks, last).filter(|one| one.1) {
        block.steps.clear();
        block.end = End::Crash(fun.place);
    }
}
