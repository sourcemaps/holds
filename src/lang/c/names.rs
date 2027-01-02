//! In C, the same name can mean something else in each file, and in each build. So here every function and every global gets a name that nobody
//! else has: `count@src/a.c` for `static int count`. What a name means from another file is the linker's business, and `link` does the same.
//!
//! It's also the only place that says whose a function is if the library has one with this name. Afterwards the name itself says it, in each file for
//! itself: `rand` is the library's, `rand@own` is the project's, and `rand@either` or `rand@somebody` can be both. So whoever asks for `rand` anywhere
//! behind it (what it needs, what it gives, what it keeps for later) only ever gets those calls that surely go to the library.

use super::Good;
use super::calls::{AROUND, IN_TEXTS, THROUGH, WITHIN, call};
use super::declared::letters;
use super::later::{KEEPS, handled_by};
use super::system::is_variable;
use super::unread::Unread;
use crate::core::form::{Block, BlockId, End, Is, Jump, Kind, MORE_INPUTS, Outer, Reg, SymId, Symbol, Text, Unit, Val, What};
use crate::core::words::Needs;
use crate::lang::{Calls, Keeps, Outside};
use crate::llvm::by_itself;
use rustc_hash::{FxHashMap, FxHashSet, FxHasher};
use std::borrow::Cow;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// As people write it.
pub fn shown(name: &str) -> String {
    name.split('@').next().unwrap_or(name).into()
}

/// What only this unit sees gets its name. Helpers keep theirs: `Fits::Asks` looks for it in the same unit. `reached`: others can get there after all.
pub fn own(unit: &mut Unit, id: &str, reached: &FxHashSet<&str>) {
    for one in unit.symbols.iter_mut().filter(|one| one.is_private && one.is != Is::Elsewhere && !one.name.starts_with("__holds_")) {
        one.is_private = !reached.contains(&*one.name);
        one.name = format!("{}@{id}", one.name).into();
    }
    unit.index.clear();
}

/// What's `static` here, but has another name that others see, or that the assembler knows: `void set(FILE *) __attribute__((alias("keep")))`
pub fn reached(ir: &str) -> FxHashSet<&str> {
    let is_word = |one: char| one.is_alphanumeric() || matches!(one, '_' | '.' | '$');
    let named = ir.lines().filter(|one| one.starts_with('@') && (one.contains(" alias ") || one.contains(" ifunc "))).flat_map(|one| one.split('@').skip(2));
    let told = ir.lines().filter(|one| one.starts_with("module asm ") || one.contains(" asm ")).flat_map(move |one| one.split(move |one| !is_word(one)));
    named.map(move |one| one.split(move |one| !is_word(one)).next().unwrap_or(one)).chain(told).collect()
}

/// What stands in a file, or doesn't, and isn't the last word about its name.
#[derive(Clone, Copy, PartialEq)]
pub enum Loose {
    /// `weak`: another file can have a better one. Or it's another name for something.
    Weak,
    /// `weak`, and there's no body: maybe nobody has it.
    Maybe,
    /// With `-fcommon`, a variable without a first value. All files share one.
    Common,
    /// `inline`, but neither `static` nor `extern`: the compiler may as well take the one that another file has.
    Inline,
}

/// `define weak dso_local i32 @name(`, `declare extern_weak i32 @name(`, `@name = common dso_local global i32 0`, `@name = dso_local alias i32, ptr @other`
pub fn loose(ir: &str) -> FxHashMap<Text, Loose> {
    let parts = |line| match str::strip_prefix(line, "@") {
        Some(line) => line.split_once(" = "),
        None => line.strip_prefix("define ").or(line.strip_prefix("declare ")).and_then(|one| Some((one.split_once('@')?.1.split('(').next()?, one))),
    };
    let how = |rest: &str| {
        rest.split('@').next().unwrap_or(rest).split(' ').find_map(|word| match word {
            "weak" | "weak_odr" | "linkonce" | "linkonce_odr" | "alias" | "ifunc" => Some(Loose::Weak),
            "extern_weak" => Some(Loose::Maybe),
            "common" => Some(Loose::Common),
            "available_externally" => Some(Loose::Inline),
            _ => None,
        })
    };
    ir.lines().filter_map(parts).filter_map(|(name, rest)| Some((name.trim_matches('"').into(), how(rest)?))).collect()
}

/// `extern int there(void) __attribute__((weak));`: if nobody has one, its address is null, and that's no mistake. So whoever works with the address doesn't know
/// it. Whoever calls it or looks at what it leads to counts on it being there.
pub fn may_be_missing(unit: &mut Unit, ir: &str) {
    let maybe: FxHashSet<Text> = loose(ir).into_iter().filter(|one| one.1 == Loose::Maybe).map(|one| one.0).collect();
    let is_it: Vec<bool> = unit.symbols.iter().map(|one| one.is == Is::Elsewhere && maybe.contains(&one.name)).collect();
    if !is_it.contains(&true) {
        return;
    }
    fn doubt(val: &mut Val, is_it: &[bool]) {
        match val {
            Val::Sym(one, _) if is_it[one.at()] => *val = Val::Unknown(Kind::Address, "is the address of something that nobody has to have: it's `weak`".into()),
            Val::Many(all) => *all = all.iter().cloned().map(|mut one| (doubt(&mut one, is_it), one).1).collect(),
            _ => {}
        }
    }
    unit.globals.iter_mut().flat_map(|one| &mut one.parts).for_each(|one| doubt(&mut one.1, &is_it));
    for block in unit.functions.iter_mut().flat_map(|one| &mut one.blocks) {
        for step in &mut block.steps {
            let vals: Vec<&mut Val> = match &mut step.what {
                What::Compare { a, b, .. } => vec![a, b],
                What::Turn { a: val, .. } | What::Move { from: val, .. } | What::Put { val, .. } | What::Store { val, .. } => vec![val],
                What::Choose { yes, no, .. } => vec![yes, no],
                What::Call { args, .. } => args.iter_mut().map(|one| &mut one.0).collect(),
                _ => vec![],
            };
            vals.into_iter().for_each(|one| doubt(one, &is_it));
        }
        let vals: Vec<&mut Val> = match &mut block.end {
            End::Give(val) => val.iter_mut().collect(),
            End::Goto(jump) => jump.with.iter_mut().collect(),
            End::If { yes, no, .. } => yes.with.iter_mut().chain(&mut no.with).collect(),
            End::Switch { cases, other, .. } => cases.iter_mut().flat_map(|one| &mut one.1.with).chain(&mut other.with).collect(),
            End::Crash(..) | End::Never => vec![],
        };
        vals.into_iter().for_each(|one| doubt(one, &is_it));
    }
}

/// Functions without a body, if the compiler doesn't say where they're declared. For one that nobody declares, it says where it's called, and for
/// `char *getenv();`, only some versions say anything.
pub fn unplaced(ir: &str) -> Vec<&str> {
    let made_up: FxHashSet<&str> = ir.lines().filter(|one| one.contains("!DISubprogram(") && one.contains("DIFlagArtificial")).filter_map(|one| one.split(' ').next()).collect();
    let is_placed = |one: &&str| one.strip_prefix("!dbg ").is_some_and(|one| !made_up.contains(one.split(' ').next().unwrap_or(""))) && !one.contains("(...)");
    let all = ir.lines().filter_map(|one| one.strip_prefix("declare ")).filter(|one| !is_placed(one));
    all.filter_map(|one| one.split_once('@')?.1.split('(').next()).filter(|one| !one.starts_with("llvm.")).collect()
}

/// Functions without a body that this file only knows from headers of somebody else, and that the C library doesn't have either. `declared`: what the
/// project declares by itself. For the `unplaced` ones, nobody says.
pub fn strange(unit: &Unit, declared: &[Text], unplaced: &[&str]) -> Vec<Text> {
    let outer: FxHashSet<SymId> = unit.outer.iter().map(|one| one.symbol).collect();
    let is_one = |(at, one): &(SymId, &Symbol)| one.is == Is::Elsewhere && !outer.contains(at) && !one.name.starts_with("llvm.") && letters(&one.name).is_none() && !declared.contains(&one.name) && !unplaced.contains(&&*one.name);
    (0..).map(SymId::new).zip(&unit.symbols).filter(is_one).map(|one| one.1.name.clone()).collect()
}

/// A mark for what each function does that others see. Two files can have the same one from a header, and make something else of it.
pub fn bodies(ir: &str) -> FxHashMap<Text, u64> {
    let texts: FxHashMap<&str, &str> = ir.lines().filter(|one| one.starts_with('@') && (one.contains(" = private ") || one.contains(" = internal "))).filter_map(|one| one.split(", !").next()?.split_once(" = ")).collect();
    let is_word = |one: char| one.is_alphanumeric() || matches!(one, '@' | '.' | '_');
    let of = |text: &str| {
        let mut all = FxHasher::default();
        // Numbers for what stands elsewhere aren't the same in each file, and neither are those of texts
        for line in text.lines().skip(1).take_while(|one| *one != "}").filter(|one| !one.contains("@llvm.dbg.")) {
            let line = line.split(", !").next().unwrap_or(line).split(" #").next().unwrap_or(line);
            line.split(|one| !is_word(one)).map(|one| texts.get(one).copied().unwrap_or(one)).for_each(|one| one.hash(&mut all));
            line.matches(|one| !is_word(one)).for_each(|one| one.hash(&mut all));
        }
        all.finish()
    };
    let all = ir.split("\ndefine ").skip(1).filter(|one| !one.starts_with("internal "));
    all.filter_map(|one| Some((one.split_once('@')?.1.split('(').next()?.trim_matches('"').into(), of(one)))).collect()
}

/// Something with a body that other files can see.
#[derive(Clone, Copy)]
struct Stands<'a> {
    /// A place in the list of files, and one among the symbols there.
    file: usize,
    symbol: usize,
    how: Option<Loose>,
    is_code: bool,
    /// Where that is, and what it does. Two files can have the same one from a header.
    body: (&'a Text, u32, Option<&'a u64>),
}

impl Stands<'_> {
    fn is_inline(&self) -> bool {
        self.how == Some(Loose::Inline)
    }
}

/// Whom does a file mean by a name?
enum Meant<'a> {
    /// Nobody in this project.
    Nobody,
    One(Stands<'a>),
    /// It isn't the same one in every program, or nobody can see here whether it is.
    Either,
}

/// What one build has itself.
#[derive(Default)]
struct Build<'a> {
    ids: FxHashSet<&'a str>,
    names: FxHashMap<&'a str, Vec<Stands<'a>>>,
    /// How many programs there may be, with what it takes from the first build.
    mains: usize,
}

/// Everything that decides who is meant by a name. `meant` is the only one that asks for it.
struct Names<'a> {
    /// The files, and from which build each one is.
    files: &'a [(usize, &'a str, &'a Good)],
    has_main: Vec<bool>,
    builds: Vec<Build<'a>>,
    /// What nobody could read, and in which file that stands.
    unread: Vec<(Option<&'a str>, &'a Unread)>,
    /// There's one more somewhere: a file asks for it that's never in one program with any that has it.
    missed: FxHashSet<&'a str>,
    /// Another name for a variable, and the one that counts.
    same: FxHashMap<&'a str, &'a str>,
}

impl<'a> Names<'a> {
    fn new(files: &'a [(usize, &'a str, &'a Good)], unread: &[(Option<&'a str>, &'a Unread)]) -> Self {
        let mut names = Names {
            files,
            has_main: files.iter().map(|one| one.2.unit.symbols.iter().any(|one| *one.name == *"main" && one.is != Is::Elsewhere)).collect(),
            builds: (0..=files.iter().map(|one| one.0).max().unwrap_or(0)).map(|_| Build::default()).collect(),
            unread: unread.iter().filter(|one| !one.1.makes_nothing()).copied().collect(),
            missed: FxHashSet::default(),
            same: FxHashMap::default(),
        };
        for (file, (build, id, good)) in files.iter().enumerate() {
            let (unit, build) = (&good.unit, &mut names.builds[*build]);
            build.ids.insert(id);
            let stands = |symbol: usize, how: Option<Loose>| {
                let (is_code, place) = match unit.symbols[symbol].is {
                    Is::Function(at) => (true, unit.functions[at as usize].place),
                    Is::Global(at) => (false, unit.globals[at as usize].place),
                    Is::Elsewhere => return None,
                };
                Some(Stands { file, symbol, how, is_code, body: (&unit.files[place.file as usize], place.line, good.bodies.get(&unit.symbols[symbol].name)) })
            };
            for (symbol, one) in unit.symbols.iter().enumerate().filter(|one| !one.1.is_private && one.1.is != Is::Elsewhere) {
                build.names.entry(&one.name).or_default().extend(stands(symbol, good.loose.get(&one.name).copied()));
            }
            for other in &good.others {
                let real = other.real.as_ref().and_then(|real| unit.symbols.iter().position(|one| one.is != Is::Elsewhere && !one.is_private && shown(&one.name) == **real));
                let Some(real) = real else {
                    names.missed.insert(&other.name);
                    continue;
                };
                build.names.entry(&other.name).or_default().extend(stands(real, other.is_weak.then_some(Loose::Weak)));
                let (from, to) = (root(&names.same, &other.name), root(&names.same, &unit.symbols[real].name));
                names.same.extend((from != to).then_some((from, to)));
            }
        }
        let others = names.unread.iter().filter(|one| one.1.may_make("main") && !files.iter().any(|file| Some(file.1) == one.0)).count();
        for build in 0..names.builds.len() {
            names.builds[build].mains = others + (0..files.len()).filter(|one| names.has_main[*one] && names.is_in(*one, build)).count();
        }
        for (file, one) in files.iter().enumerate().filter(|one| names.has_main[one.0]) {
            let asks = one.2.unit.symbols.iter().filter(|one| !one.is_private && one.is == Is::Elsewhere).map(|one| stands_for(&one.name).0);
            let is_missed = |name: &&str| [true, false].iter().any(|is_code| names.all(name, one.0, *is_code).next().is_some() && names.near(name, file, *is_code).is_empty());
            let found: Vec<&str> = asks.filter(is_missed).collect();
            names.missed.extend(found);
        }
        names
    }

    /// The file that may have one with this name, if that's only one that nobody compiles here.
    fn beyond(&self, name: &str) -> Option<&'a Text> {
        self.unread.iter().filter(|one| one.1.may_make(name)).min_by_key(|one| one.1.beyond.is_some())?.1.beyond.as_ref()
    }

    /// Does this build have this file? What it doesn't have itself is from the first one.
    fn is_in(&self, file: usize, build: usize) -> bool {
        self.files[file].0 == build || self.files[file].0 == 0 && !self.builds[build].ids.contains(self.files[file].1)
    }

    /// Everything with this name in this build.
    fn all(&self, name: &str, build: usize, is_code: bool) -> impl Iterator<Item = Stands<'a>> {
        let here = [build, 0].into_iter().take(1 + (build > 0) as usize).filter_map(|one| self.builds[one].names.get(name)).flatten();
        here.filter(move |one| one.is_code == is_code && self.is_in(one.file, build)).copied()
    }

    /// Two files with a `main` are never in the same program.
    fn are_apart(&self, one: usize, other: usize) -> bool {
        one != other && self.has_main[one] && self.has_main[other]
    }

    /// Everything that can be in a program with this file.
    fn near(&self, name: &str, from: usize, is_code: bool) -> Vec<Stands<'a>> {
        self.all(name, self.files[from].0, is_code).filter(|one| !self.are_apart(one.file, from)).collect()
    }

    /// Is that file in each program that has this one? Whoever asks for something that only one file has gets all of it, and also what that one asks for. What the library has as well leads nowhere:
    /// then the linker is content with that.
    fn comes_with(&self, from: usize, file: usize) -> bool {
        let (mut todo, mut seen) = (vec![from], FxHashSet::from_iter([from]));
        while let Some(at) = todo.pop() {
            if at == file {
                return true;
            }
            let (build, _, good) = self.files[at];
            let asks = |one: &&Symbol| !one.is_private && one.is == Is::Elsewhere && letters(&one.name).is_none() && good.loose.get(&one.name) != Some(&Loose::Maybe);
            for one in good.unit.symbols.iter().filter(asks).filter(|one| !self.unread.iter().any(|other| other.1.may_make(&one.name))) {
                let all: Vec<Stands> = [true, false].iter().flat_map(|is_code| self.all(&one.name, build, *is_code)).filter(|one| !one.is_inline()).collect();
                if let [one] = all[..] && seen.insert(one.file) {
                    todo.push(one.file);
                }
            }
        }
        false
    }

    /// The one place that says who is meant if this file says this name. `Either`, if there's any doubt.
    fn meant(&self, name: &str, from: usize, is_code: bool, is_library: bool) -> Meant<'a> {
        self.meant_with(name, from, is_code, is_library, true)
    }

    /// `with_beyond`: does a file count that nobody compiles here? It doesn't for what a compiler calls by itself.
    fn meant_with(&self, name: &str, from: usize, is_code: bool, is_library: bool, with_beyond: bool) -> Meant<'a> {
        let (near, (build, _, good)) = (self.near(name, from, is_code), self.files[from]);
        let (is_common, mains) = (|one: &Stands| one.how == Some(Loose::Common), self.builds[build].mains);
        let all: Vec<Stands> = self.all(name, build, is_code).collect();
        let (inline, firm): (Vec<Stands>, Vec<Stands>) = near.iter().partition(|one| one.is_inline());
        let one = match firm[..] {
            [] => match inline.iter().find(|one| one.file == from).or(inline.first().filter(|_| !is_library)) {
                Some(one) if !is_library => *one,
                // The compiler takes this one or the library's
                Some(_) => return Meant::Either,
                None => return Meant::Nobody,
            },
            // `int count;` in several files is the same one in each program
            _ if all.iter().all(is_common) => all[0],
            [one] => one,
            _ => match firm.iter().filter(|one| !is_common(one)).collect::<Vec<_>>()[..] {
                [one] if mains < 2 => *one,
                _ => return Meant::Either,
            },
        };
        // What's only `inline` gets to no other file. But clang also says that if `extern inline int days(int month);` comes behind it, and that one does
        if inline.iter().any(|other| other.body != one.body) {
            return Meant::Either;
        }
        let is_beside_main = all.iter().any(|one| !one.is_inline() && self.has_main[one.file]);
        // A file that can be anything is no reason to doubt each name
        let counts = |(id, unread): &(Option<&str>, &Unread)| (!unread.is_anything || is_library || is_beside_main) && !all.iter().any(|one| Some(self.files[one.file].1) == *id);
        let has_another = || self.unread.iter().filter(|one| with_beyond || one.1.beyond.is_none()).any(|other| counts(other) && other.1.has_another(name, is_code, (one.body.0, one.body.1)));
        // This file only knows it from a header that isn't the project's, and that one speaks of somebody else
        let is_foreign = || !good.declared.iter().any(|one| **one == *name) && (is_library || good.strange.iter().any(|one| **one == *name));
        let is_weak = one.how == Some(Loose::Weak) || matches!(good.loose.get(name), Some(Loose::Weak | Loose::Maybe));
        let is_doubtful = is_weak || self.missed.contains(name) || mains > 1 && (is_library && (is_beside_main || !self.comes_with(from, one.file)) || is_foreign()) || has_another();
        if is_doubtful { Meant::Either } else { Meant::One(one) }
    }
}

/// What a doubtful variable with several names is called by everybody.
fn root<'a>(same: &FxHashMap<&'a str, &'a str>, name: &'a str) -> &'a str {
    std::iter::successors(Some(name), |one| same.get(one).copied()).last().unwrap_or(name)
}

/// It's another one in each program.
const EITHER: &str = "@either";
/// Somebody has one, but nobody can see what it does.
const SOMEBODY: &str = "@somebody";
/// A variable, and nobody can say which one.
const ANY: &str = "@any";
/// What a call gives and writes that looks like one of the library, but goes to somebody else.
pub const UNCLEAR: &str = "holds.unclear";
const KEEPS_NOTHING: &str = "holds.keeps_nothing";
/// It gives its second input.
const FOUND: &str = "__holds_found";

/// Which function is this about? And what becomes of a helper if that isn't the library's: it gets the name of whoever is meant, or this one.
fn stands_for(name: &str) -> (&str, Option<&'static str>) {
    let in_text = |one: &&str| IN_TEXTS.split(' ').any(|name| name == *one);
    if let Some((name, _)) = name.split_once(super::exact::NEEDS) {
        // `fclose@needs:open`
        (name, None)
    } else if let Some(name) = name.strip_prefix(THROUGH) {
        (name, None)
    } else if let Some(name) = name.strip_prefix(MORE_INPUTS).and_then(|one| one.strip_prefix(':')) {
        (name, Some(MORE_INPUTS))
    } else if let Some(name) = name.strip_prefix(KEEPS) {
        (name, Some(KEEPS_NOTHING))
    } else if let Some(name) = name.strip_prefix(WITHIN) {
        (name, Some(FOUND))
    } else if let Some((_, name)) = name.strip_prefix("__holds_").and_then(|one| one.split_once(':')) {
        // `__holds_read:sscanf`
        (name, Some(UNCLEAR))
    } else {
        (name.strip_prefix("__holds_").filter(in_text).unwrap_or(name), None)
    }
}

/// What `link` has found out about names.
#[derive(Default)]
pub struct Linked {
    pub units: Vec<Arc<Unit>>,
    /// Functions that the library has as well, and that the linker could take from here.
    pub made: FxHashSet<Text>,
    /// Which `weak` functions stand behind another one: the file that has it.
    pub behind: FxHashMap<Text, Text>,
    /// Functions of these units that use something which is another one in each program, and why nobody knows them.
    pub unclear: Vec<((usize, usize), Text)>,
    pub by_itself: Vec<ByItself>,
}

/// In this function of this unit, the compiler may call something by itself that the project has as well.
pub struct ByItself {
    at: (usize, usize),
    name: Text,
    /// Each that it can be: which unit, and which function in there.
    bodies: Vec<(usize, u32)>,
    /// It's surely the one that stands there, or the library's if nothing does.
    is_sure: bool,
}

/// Files with their ids, and in front of each: from which build is it? Gives their units back in the same order.
/// Whoever is the only one with a name in the first build keeps it, as long as the library has nothing like that. All others get one of their own.
pub fn link(files: &[(usize, &str, &Good)], unread: &[(Option<&str>, &Unread)], outside: &mut FxHashMap<Text, Outside>) -> Linked {
    let mut linked = Linked::default();
    let names = Names::new(files, unread);
    let is_library = |name: &str, is_code: bool| if is_code { letters(name).is_some() } else { is_variable(name) };
    // The project declares them by itself, or a file may have them that nobody could read
    let declared: FxHashSet<&str> = files.iter().flat_map(|one| &one.2.declared).map(|one| &**one).collect();
    let is_doubted = |name: &str| declared.contains(name) || names.unread.iter().any(|one| one.1.may_make(name));
    let is_plain = |name: &str| {
        let is_odd = || is_library(name, true) || is_library(name, false) || name.starts_with("holds.") || name.starts_with("__holds_");
        names.builds[0].names.get(name).is_some_and(|all| all.iter().filter(|one| !one.is_inline()).count() == 1) && !is_odd()
    };
    let id = |file: usize| super::whole_id(files[file].1, files[file].0);
    let called = |one: &Stands| -> Text {
        let name = &files[one.file].2.unit.symbols[one.symbol].name;
        if files[one.file].0 == 0 && !one.is_inline() && is_plain(name) { name.clone() } else { format!("{}@own:{}", shown(name), id(one.file)).into() }
    };
    let outer: Vec<FxHashSet<SymId>> = files.iter().map(|one| one.2.unit.outer.iter().map(|one| one.symbol).collect()).collect();
    // If one file asks for a variable and can't say which one that is, all others have to work with the same one. So nobody gets to see those with a body
    let mut doubtful: FxHashMap<&str, Vec<usize>> = FxHashMap::default();
    for (file, (.., good)) in files.iter().enumerate() {
        for (symbol, one) in good.unit.symbols.iter().enumerate().filter(|one| !one.1.is_private) {
            let asks = match one.is {
                Is::Elsewhere => outer[file].contains(&SymId::new(symbol)),
                Is::Global(_) => good.loose.contains_key(&one.name),
                Is::Function(_) => false,
            };
            if asks && matches!(names.meant(&one.name, file, false, is_library(&one.name, false)), Meant::Either) {
                doubtful.entry(root(&names.same, &one.name)).or_default().push(file);
            }
        }
    }
    let is_hidden = |one: &Stands| {
        let unit = &files[one.file].2.unit;
        let Symbol { name, is: Is::Global(at), .. } = &unit.symbols[one.symbol] else { return false };
        let is_constant = one.how.is_none() && unit.globals[*at as usize].is_constant;
        doubtful.get(root(&names.same, name)).is_some_and(|all| !is_constant && !all.iter().all(|other| names.are_apart(one.file, *other)))
    };
    let any = |name: &str| -> Text { format!("{}{ANY}", root(&names.same, name)).into() };
    // `extern int other __attribute__((alias("real")));`: with any doubt, they can be one variable in this program, and two in the next one
    let has_names = |name: &str| names.same.iter().any(|one| *one.0 == name || *one.1 == name);
    let variable = |name: &str, file: usize| match names.meant(name, file, false, is_library(name, false)) {
        Meant::One(one) if !is_hidden(&one) => called(&one),
        Meant::Nobody if !doubtful.contains_key(root(&names.same, name)) && !is_plain(name) && !is_library(name, true) => name.into(),
        _ => any(name),
    };
    // None: the library's, or somebody's whom nobody here knows. And is it surely one of the project?
    let function = |name: &str, file: usize| -> Option<(Text, bool)> {
        let is_theirs = is_library(name, true);
        match names.meant(name, file, true, is_theirs) {
            Meant::One(one) => Some((called(&one), true)),
            Meant::Either => Some((format!("{name}{EITHER}").into(), false)),
            Meant::Nobody => if is_theirs { is_doubted(name) } else { is_plain(name) }.then(|| (format!("{name}{SOMEBODY}").into(), false)),
        }
    };
    for (file, (build, _, good)) in files.iter().enumerate() {
        let unit = &good.unit;
        let (mut new, mut hidden): (Vec<(usize, Text)>, Vec<usize>) = (vec![], vec![]);
        // Variables with several names, and those that the library has, too. Whoever isn't sure to mean the project's may get that one, and it needs something
        let mut unclear: Vec<(SymId, String)> = vec![];
        for (symbol, one) in unit.symbols.iter().enumerate().filter(|one| !one.1.is_private) {
            let here = || names.builds[*build].names[&*one.name].iter().find(|one| (one.file, one.symbol) == (file, symbol)).copied().expect("it stands here");
            let name = match one.is {
                Is::Elsewhere if outer[file].contains(&SymId::new(symbol)) => {
                    let name = variable(&one.name, file);
                    let is_theirs = || is_library(&one.name, false) && !matches!(names.meant(&one.name, file, false, true), Meant::One(_));
                    if name.ends_with(ANY) && (has_names(&one.name) || is_theirs()) {
                        unclear.push((SymId::new(symbol), format!("`{}` can be something else in each program", one.name)));
                    }
                    name
                }
                Is::Elsewhere => {
                    let (name, instead) = stands_for(&one.name);
                    match (function(name, file), instead) {
                        (None, Some(UNCLEAR | FOUND)) => one.name.split(':').next().unwrap_or_default().into(),
                        (None, _) | (Some((_, false)), Some(KEEPS_NOTHING)) => continue,
                        (Some((new, _)), None) => new,
                        (Some(_), Some(instead)) => instead.into(),
                    }
                }
                Is::Global(_) => {
                    let here = here();
                    let name = if here.how.is_some() { variable(&one.name, file) } else if is_hidden(&here) { any(&one.name) } else { called(&here) };
                    if name.ends_with(ANY) && has_names(&one.name) {
                        unclear.push((SymId::new(symbol), format!("`{}` can be something else in each program", one.name)));
                    }
                    hidden.extend((name != called(&here)).then_some(symbol));
                    name
                }
                Is::Function(_) => {
                    let (here, is_theirs) = (here(), is_library(&one.name, true));
                    match (here.how, names.meant(&one.name, file, true, is_theirs)) {
                        (None, _) => called(&here),
                        // Nobody has another one, so each file takes its own
                        (Some(Loose::Inline), Meant::One(one)) if one.file == file => called(&one),
                        (how, meant) => {
                            hidden.push(symbol);
                            let is_other = |one: &&Stands| one.file != file && (how != Some(Loose::Inline) || (one.body.0, one.body.1) != (here.body.0, here.body.1));
                            if let Some(other) = names.near(&one.name, file, true).iter().filter(is_other).min_by_key(|one| one.how.is_some()) {
                                let how = if how == Some(Loose::Inline) { "inline" } else { "weak" };
                                linked.behind.insert(format!("{}@{}", one.name, id(file)).into(), format!("`{}` has another one with this name, and this one is `{how}`", other.body.0).into());
                            }
                            match meant {
                                Meant::One(one) if how == Some(Loose::Inline) && !is_theirs && one.body == here.body => called(&one),
                                _ => format!("{}{EITHER}", one.name).into(),
                            }
                        }
                    }
                }
            };
            if name != one.name {
                new.push((symbol, name));
            }
        }
        let mut unit = unit.clone();
        if !new.is_empty() || !hidden.is_empty() {
            let unit = Arc::make_mut(&mut unit);
            for symbol in hidden {
                // The body is still there for the lines at it
                let (own, is) = (SymId::new(unit.symbols.len()), unit.symbols[symbol].is);
                unit.symbols.push(Symbol { name: format!("{}@{}", unit.symbols[symbol].name, id(file)).into(), is, is_private: true });
                unit.symbols[symbol].is = Is::Elsewhere;
                match is {
                    Is::Function(at) => unit.functions[at as usize].symbol = own,
                    Is::Global(at) => {
                        let global = &mut unit.globals[at as usize];
                        global.symbol = own;
                        unit.outer.push(Outer { symbol: SymId::new(symbol), size: global.size, align: global.align });
                    }
                    Is::Elsewhere => {}
                }
            }
            for (symbol, name) in new {
                if let Some(shown) = name.strip_suffix(EITHER) {
                    let why = format!("calls `{shown}`, and that can be something else in each program");
                    outside.insert(name.clone(), Outside::open(why));
                } else if let Some(shown) = name.strip_suffix(SOMEBODY).filter(|one| !declared.contains(one)) && let Some(file) = names.beyond(shown) {
                    outside.insert(name.clone(), Outside::open(super::beyond::why(file, &format!("it may have its own `{shown}`"))));
                }
                unit.symbols[symbol].name = name;
            }
            unit.index.clear();
            for (at, function) in unit.functions.iter().enumerate().filter(|_| !unclear.is_empty()) {
                let mut found = FxHashSet::default();
                handled_by(function, &mut found);
                linked.unclear.extend(unclear.iter().filter(|one| found.contains(&one.0)).map(|one| ((file, at), one.1.as_str().into())));
            }
        }
        linked.units.push(unit);
    }
    let all = names.builds.iter().flat_map(|one| &one.names).filter(|one| is_library(one.0, true) && one.1.iter().any(|one| one.is_code && !one.is_inline()));
    linked.made.extend(all.map(|one| Text::from(*one.0)));
    let own = names.builds.iter().flat_map(|one| &one.names).filter(|one| one.1.iter().any(|one| one.is_code)).map(|one| *one.0);
    // Of what nobody could read, only the files that the project compiles. The compiler puts such a call into nearly each function, and somewhere in many repositories there's a small libc for another
    // machine: with one of those, libhydrogen had 6 of 130 functions left. Whoever calls a name himself still gets to hear about them
    let unread: Vec<&Unread> = names.unread.iter().map(|one| one.1).filter(|one| one.beyond.is_none()).collect();
    let may_make = |name: &str| unread.iter().any(|one| one.may_make(name));
    let others = unread.iter().flat_map(|one| one.makes.iter().map(|one| &**one).chain(by_itself::ONE_EACH.into_iter().filter(move |name| one.may_make(name))));
    let own: FxHashMap<&str, by_itself::Help> = own.chain(others).map(|one| (one, by_itself::helps(&shown(one)))).filter(|one| one.1 != 0).collect();
    for (file, (.., good)) in files.iter().enumerate().filter(|_| !own.is_empty()) {
        let asked = good.asked.iter().fold(0, |all, one| all | one);
        for name in own.iter().filter(|one| one.1 & asked != 0).map(|one| *one.0) {
            let (bodies, is_sure) = match names.meant_with(name, file, true, is_library(name, true), false) {
                Meant::One(one) => (vec![one], true),
                Meant::Either => (names.near(name, file, true), !may_make(name)),
                Meant::Nobody if may_make(name) => (vec![], false),
                // Somebody has it in another program
                Meant::Nobody => continue,
            };
            let bodies: Vec<(usize, u32)> = bodies.iter().filter_map(|one| match files[one.file].2.unit.symbols[one.symbol].is {
                Is::Function(at) => Some((one.file, at)),
                _ => None,
            }).collect();
            let functions = good.asked.iter().enumerate().filter(|one| one.1 & own[name] != 0).map(|one| one.0);
            // `memcpy` doesn't copy by calling itself
            let functions = functions.filter(|at| shown(good.unit.name(good.unit.functions[*at].symbol)) != shown(name));
            linked.by_itself.extend(functions.map(|at| ByItself { at: (file, at), name: shown(name).into(), bodies: bodies.clone(), is_sure }));
        }
    }
    linked.by_itself.sort_by(|a, b| (a.at, &a.name).cmp(&(b.at, &b.name)));
    linked
}

/// Calls what the compiler calls by itself, if that's the project's and does more than the library's. An own `memcpy` that only copies changes nothing.
pub fn by_itself(units: &mut [Arc<Unit>], all: &[ByItself], outside: &mut FxHashMap<Text, Outside>) {
    let mut harmless: FxHashMap<(usize, u32), bool> = FxHashMap::default();
    for one in all.iter().flat_map(|one| &one.bodies) {
        let is_quiet = |name: &str| outside.get(name).is_some_and(|one| one.needs == Needs::NOTHING && one.open.is_none() && one.calls == Calls::Nobody && one.keeps != Keeps::Everything);
        harmless.entry(*one).or_insert_with(|| by_itself::is_harmless(units, *one, &is_quiet));
    }
    for ByItself { at: (unit, function), name, bodies, is_sure } in all.iter().filter(|one| !one.is_sure || one.bodies.iter().any(|one| !harmless[one])) {
        let body = match bodies[..] {
            [(other, at)] if *is_sure => {
                let (other, body) = (&units[other], &units[other].functions[at as usize]);
                let Symbol { name, is_private, .. } = &other.symbols[body.symbol.at()];
                (!is_private).then(|| (name.clone(), body.params.iter().map(|one| one.1.clone()).collect::<Vec<Kind>>(), body.gives().unwrap_or(Kind::Nothing)))
            }
            _ => None,
        };
        let (who, params, gives) = body.unwrap_or_else(|| {
            let who: Text = format!("holds.by_itself:{name}").into();
            outside.entry(who.clone()).or_insert_with(|| Outside::open(format!("the compiler may call `{name}` here by itself, and this project can have its own one")));
            (who, vec![], Kind::Nothing)
        });
        by_itself::call(Arc::make_mut(&mut units[*unit]), *function, &who, &params, gives);
    }
}

/// Stands for constructors and destructors in a file that doesn't compile.
pub const UNREAD: &str = "holds.unread";

/// `main` also calls all constructors at its beginning and all destructors at its end: so it needs what they need. Those of a file with another
/// `main` belong to another program. `builds`: the build and the file that each unit comes from. `unread`: a file that doesn't compile may have some, too.
pub fn around(units: &mut [Arc<Unit>], builds: &[(usize, &str)], unread: bool) {
    let main = |unit: &Unit| unit.functions.iter().position(|one| shown(unit.name(one.symbol)) == "main");
    let all: Vec<(usize, Text)> = units.iter().enumerate().flat_map(|(at, unit)| unit.functions.iter().map(|one| unit.name(one.symbol)).filter(|one| one.starts_with(AROUND)).map(move |one| (at, one.clone()))).collect();
    let mains: Vec<Option<usize>> = units.iter().map(|one| main(one)).collect();
    // Then it may end anywhere, and nobody can say where
    let has_exit = units.iter().flat_map(|one| &one.symbols).any(|one| ["exit", "quick_exit"].iter().copied().chain(super::later::ENDS_A_THREAD.split(' ')).any(|name| name == shown(&one.name)));
    for (at, main) in mains.iter().enumerate().filter_map(|(at, one)| Some((at, (*one)?))) {
        // Where a build has no file of its own, it's the same as in the first one
        let (build, id) = builds[at];
        let is_there = |(other, file): (usize, &str)| other == build || other == 0 && !builds.contains(&(build, file)) || build == 0 && !builds.contains(&(other, id));
        let names: Vec<&Text> = all.iter().filter(|one| one.0 == at || mains[one.0].is_none() && is_there(builds[one.0])).map(|one| &one.1).collect();
        if !names.is_empty() || unread {
            let unit = Arc::make_mut(&mut units[at]);
            let mut steps: Vec<_> = names.into_iter().map(|one| (one.contains(":end:"), call(unit.symbol(one), None))).collect();
            if unread {
                steps.extend([false, true].map(|is_end| (is_end, call(unit.symbol(UNREAD), None))));
            }
            let of = |is_end| steps.iter().filter(move |one| one.0 == is_end).map(|one| one.1.clone());
            let (either, ends) = (unit.symbol("holds.either"), unit.symbol("holds.ends"));
            let main = &mut unit.functions[main];
            for block in main.blocks.iter_mut().filter(|one| matches!(one.end, End::Give(_))) {
                block.steps.extend(of(true));
            }
            let (reg, last) = (Reg::after(main.registers), main.blocks.len());
            let to = |to| Jump { to: BlockId::new(to), with: vec![] };
            let mut first = Block { params: vec![], steps: of(false).collect(), end: End::Goto(to(last)) };
            if has_exit {
                main.registers += 1;
                first.steps.push(call(either, Some((reg, Kind::Num(1)))));
                first.end = End::If { when: Val::Reg(reg), yes: to(last + 1), no: to(last) };
            }
            let old = std::mem::replace(&mut main.blocks[0], first);
            main.blocks.extend([old, Block { params: vec![], steps: of(true).chain([call(ends, None)]).collect(), end: End::Give(None) }]);
        }
    }
}

/// `declare i32 @strlcpy(...)`: nobody knows whether what it's called with is what it gets, so `library.c` can't say what comes out.
pub fn unsaid(ir: &str) -> Vec<Text> {
    let of = |line: &str| Some(line.strip_prefix("declare ")?.split_once('@')?.1.split_once("(...)")?.0.trim_matches('"').into());
    ir.lines().filter_map(of).collect()
}

/// `@"gr\C3\B6\C3\9Fe"`, `name: "gr\C3\B6\C3\9Fe"`: names as people write them. What isn't a letter in there stays as it is.
pub fn readable(ir: &str) -> Cow<'_, str> {
    // Any letter outside of ASCII begins with one of these
    if !["\\C", "\\D", "\\E", "\\F"].iter().any(|one| ir.contains(one)) {
        return ir.into();
    }
    let (mut all, mut rest) = (String::with_capacity(ir.len()), ir);
    while let Some(at) = rest.find('"') {
        let (before, name) = rest.split_at(at + 1);
        let end = name.find('"').unwrap_or(name.len());
        let is_name = before.ends_with("@\"") || before.ends_with("ame: \"");
        all += before;
        all += &if is_name { letters_of(&name[..end]) } else { name[..end].into() };
        let behind = (end + 1).min(name.len());
        all += &name[end..behind];
        rest = &name[behind..];
    }
    (all + rest).into()
}

/// `\C3\B6` is an `ö`.
fn letters_of(name: &str) -> Cow<'_, str> {
    if !name.contains('\\') {
        return name.into();
    }
    let (mut bytes, mut rest) = (vec![], name.as_bytes());
    while let Some((first, more)) = rest.split_first() {
        let byte = more.get(..2).filter(|_| *first == b'\\').and_then(|one| u8::from_str_radix(std::str::from_utf8(one).ok()?, 16).ok()).filter(|one| *one >= 0x80);
        bytes.push(byte.unwrap_or(*first));
        rest = if byte.is_some() { &more[2..] } else { more };
    }
    String::from_utf8(bytes).map_or(name.into(), Cow::Owned)
}

/// What this unit has for the others.
pub fn defined(unit: &Unit) -> impl Iterator<Item = &Text> {
    unit.symbols.iter().filter(|one| !one.is_private && one.is != Is::Elsewhere).map(|one| &one.name)
}
