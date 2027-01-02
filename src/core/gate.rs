//! The only way from the search for needs (`follow.rs`, `calls.rs`, `rooms.rs`) to the program. Whoever asks for something here gets it, and it's written down together with a mark of the answer. The next run asks the same questions
//! once more. If every answer still has the same mark, the search would go the same way again, so what it has found out then still counts (`between.rs`).
//!
//! **What must not be broken:**
//! - Everything that an answer gives away has to be in its mark. So each thing that gets handed out is taken apart without `..`: whoever adds a field gets an error, and has to say in both places what becomes of it.
//! - The search may go by nothing else. A switch, a `static` or a thread's memory that it looks at is a question that nobody writes down. Switches are in the key (`between::head`).
//! - Functions and globals have an id here (`Ids`) that doesn't depend on their numbers, as an edit elsewhere changes those. What the search finds out may not depend on the numbers either, so it makes its own marks out of ids.
//!   An id that's another one than last time only costs time.

use super::between::Store;
use super::check::in_parallel;
use super::effects::{Effects, Known, TOLD, UNSEEN};
use super::form::{Block, End, Function, Global, Input, Kind, Place, Reg, SymId, Text, Thrown, Unit, Val, What, Who};
use super::look::Outside;
use super::mark::{Mark, Marking, mark};
use super::program::{Fun, Glob, Program, Target, function, global, names_in};
use super::rooms::{Constants, Table};
use rustc_hash::{FxHashMap, FxHashSet};
use std::cell::RefCell;
use std::hash::Hash;
use std::sync::{Arc, OnceLock, RwLock};

/// What can be asked. Everything else that the search goes by is the same for a whole run (`Flags`), and part of the key.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Ask {
    /// The code of a function, with all that the names in there mean.
    Body,
    /// What everybody may know who calls it.
    Face,
    /// What kind of place a global is.
    Manner,
    /// What's in it.
    Parts,
    /// What's said about a name without a body.
    Outside,
    /// The global that a line of the table names.
    Named,
    /// What has been found out about somebody below.
    Result,
    /// The same by the table's words, on the second way.
    Words,
    /// Does his own code say too little, so that the table's words count for him everywhere?
    Told,
}

pub const ASKS: [Ask; 9] = [Ask::Body, Ask::Face, Ask::Manner, Ask::Parts, Ask::Outside, Ask::Named, Ask::Result, Ask::Words, Ask::Told];

/// A question with the mark of its answer.
pub type Question = (Ask, Mark, Mark);

/// The name of a function without a body, by a number that's the same in each run.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Name(pub u64);

impl Name {
    pub fn of(text: &str) -> Name {
        Name(mark(text) as u64)
    }
}

/// What the language part has said for the whole program.
#[derive(Clone, Copy, Hash)]
pub struct Flags {
    pub numbers_stay_numbers: bool,
    pub others_write_any_time: bool,
    pub deep_calls_crash: bool,
    pub tables_are_open: bool,
    pub has_crash_hook: bool,
    pub has_words: bool,
}

/// An id for each function and each global.
pub struct Ids {
    units: Arc<Vec<Arc<Unit>>>,
    funs: Vec<Vec<Mark>>,
    globs: Vec<Vec<Mark>>,
    fun_at: FxHashMap<Mark, Fun>,
    glob_at: FxHashMap<Mark, Glob>,
    /// Only once somebody asks: to look up what was asked in an earlier run.
    names: OnceLock<FxHashMap<Name, Text>>,
    /// Those that have stood for a function without a body in this run.
    used: RwLock<FxHashMap<Name, Text>>,
}

/// Two that look the same get two ids. Which of them gets which may be the other way round next time, and then the marks of whoever mentions them differ.
fn put_one<T: Copy>(into: &mut FxHashMap<Mark, T>, id: &mut Mark, one: T) {
    for again in 0u64.. {
        match into.entry(*id) {
            std::collections::hash_map::Entry::Vacant(free) => {
                free.insert(one);
                return;
            }
            std::collections::hash_map::Entry::Occupied(_) => *id = mark((*id, again)),
        }
    }
}

impl Ids {
    /// Whoever has a name that nobody else has is called by it. A unit has no name that would be the same next time, and the compiler deals the functions out to the units in another way after an edit, so the copies of
    /// one that several units have, and the constants without a name of their own, are called by what they are and by the first function with a name that leads to them in there.
    pub fn new(program: &Program) -> Ids {
        let units = program.units();
        let numbers: Vec<u32> = (0..units.len() as u32).collect();
        let mut many: FxHashMap<&Text, u32> = FxHashMap::default();
        units.iter().for_each(|unit| unit.functions.iter().for_each(|one| *many.entry(&unit.symbols[one.symbol.at()].name).or_default() += 1));
        let all: Vec<(Vec<Mark>, Vec<Mark>)> = in_parallel(&numbers, |at| {
            let unit = &units[*at as usize];
            let name = |symbol: SymId| &unit.symbols[symbol.at()];
            // A constant that only this unit knows often has a number for a name, and that changes with each edit. So what's in it has to do
            let by_content = |one: &Global| name(one.symbol).is_private && one.is_constant;
            let is_first = |one: SymId, here: Target| !name(one).is_private && program.named(&name(one).name) == here;
            let mut funs: Vec<Option<Mark>> = unit.functions.iter().zip(0..).map(|(one, number)| {
                let text = &name(one.symbol).name;
                (many[text] == 1 || is_first(one.symbol, Target::Fun(Fun(*at, number)))).then(|| mark((1, text)))
            }).collect();
            let mut globs: Vec<Option<Mark>> = unit.globals.iter().zip(0..).map(|(one, number)| is_first(one.symbol, Target::Glob(Glob(*at, number))).then(|| mark((3, &name(one.symbol).name)))).collect();
            // What's in the constants, without who they belong to. Only for those that no function leads to
            let mut texts: Vec<Mark> = unit.globals.iter().map(|one| mark((4, if by_content(one) { "" } else { &*name(one.symbol).name }))).collect();
            for _ in 0..3 {
                texts = unit.globals.iter().zip(&texts).map(|(one, old)| {
                    if !by_content(one) { return *old }
                    let mut hasher = Marking::default();
                    (5, one.size, one.align, one.may_get_code).hash(&mut hasher);
                    parts_of(one, &mut hasher, |name| match program.target(*at, name) {
                        Target::Glob(there) if there.0 == *at => texts[there.1 as usize],
                        Target::Fun(_) | Target::Glob(_) | Target::Outside => mark(unit.name(name)),
                    });
                    hasher.mark()
                }).collect();
            }
            let mut roots: Vec<(&Text, usize)> = (0..funs.len()).filter(|one| funs[*one].is_some()).map(|one| (&name(unit.functions[one].symbol).name, one)).collect();
            roots.sort_unstable();
            // Nobody with a name leads to these
            let rest = (0..funs.len()).filter(|one| funs[*one].is_none()).map(|one| (&name(unit.functions[one].symbol).name, one));
            roots.extend(rest);
            for (text, root) in roots {
                let (by, mut many) = (mark((6, text)), 0u32);
                funs[root].get_or_insert(mark((2, text, by)));
                let mut todo = vec![Target::Fun(Fun(*at, root as u32))];
                while let Some(one) = todo.pop() {
                    let mut see = |name: SymId| match program.target(*at, name) {
                        Target::Fun(one) if one.0 == *at && funs[one.1 as usize].is_none() => {
                            funs[one.1 as usize] = Some(mark((2, unit.name(name), by)));
                            todo.push(Target::Fun(one));
                        }
                        Target::Glob(one) if one.0 == *at && globs[one.1 as usize].is_none() => {
                            // The third one that this function mentions: what's in it may change
                            many += 1;
                            globs[one.1 as usize] = Some(if by_content(&unit.globals[one.1 as usize]) { mark((9, many, by)) } else { mark((7, texts[one.1 as usize], by)) });
                            todo.push(Target::Glob(one));
                        }
                        Target::Fun(_) | Target::Glob(_) | Target::Outside => {}
                    };
                    match one {
                        Target::Fun(one) => super::rules::names_of(function(unit, one), &mut see),
                        Target::Glob(one) => global(unit, one).parts.iter().for_each(|part| names_in(&part.1, &mut see)),
                        Target::Outside => {}
                    }
                }
            }
            (funs.into_iter().map(|one| one.expect("each of them is a root, or has a name")).collect(), globs.into_iter().zip(texts).map(|(one, text)| one.unwrap_or(mark((8, text)))).collect())
        });
        let (mut funs, mut globs): (Vec<Vec<Mark>>, Vec<Vec<Mark>>) = all.into_iter().unzip();
        let (mut fun_at, mut glob_at) = (FxHashMap::default(), FxHashMap::default());
        for (unit, all) in funs.iter_mut().enumerate() {
            all.iter_mut().zip(0..).for_each(|(id, at)| put_one(&mut fun_at, id, Fun(unit as u32, at)));
        }
        for (unit, all) in globs.iter_mut().enumerate() {
            all.iter_mut().zip(0..).for_each(|(id, at)| put_one(&mut glob_at, id, Glob(unit as u32, at)));
        }
        Ids { units, funs, globs, fun_at, glob_at, names: OnceLock::new(), used: RwLock::default() }
    }

    /// Every name that anybody mentions in the program.
    fn names(&self) -> &FxHashMap<Name, Text> {
        self.names.get_or_init(|| {
            let all = in_parallel(&self.units, |unit| unit.symbols.iter().map(|one| &one.name).collect::<FxHashSet<_>>().into_iter().map(|one| (Name::of(one), one.clone())).collect::<Vec<_>>());
            let mut names = FxHashMap::default();
            for (name, text) in all.into_iter().flatten() {
                let known = names.entry(name).or_insert_with(|| text.clone());
                assert!(*known == text, "two names have the same mark");
            }
            names
        })
    }

    pub fn has_fun(&self, id: Mark) -> Option<Fun> {
        self.fun_at.get(&id).copied()
    }

    pub fn has_glob(&self, id: Mark) -> Option<Glob> {
        self.glob_at.get(&id).copied()
    }

    /// Is it a name of this program?
    pub fn has_name(&self, name: Name) -> bool {
        self.used.read().unwrap().contains_key(&name) || self.names().contains_key(&name)
    }

    pub fn fun(&self, one: Fun) -> Mark {
        self.funs[one.0 as usize][one.1 as usize]
    }

    pub fn glob(&self, one: Glob) -> Mark {
        self.globs[one.0 as usize][one.1 as usize]
    }

    pub fn of(&self, one: Target) -> Mark {
        match one {
            Target::Fun(one) => self.fun(one),
            Target::Glob(one) => self.glob(one),
            Target::Outside => 0,
        }
    }
}

/// What's in a global, with something else in the place of its names, which have other numbers next time.
fn parts_of(one: &Global, hasher: &mut Marking, mut mean: impl FnMut(SymId) -> Mark) {
    one.parts.len().hash(hasher);
    for (at, val, kind) in &one.parts {
        (at, kind).hash(hasher);
        let mut names = vec![];
        names_in(val, &mut |name| names.push(name));
        if names.is_empty() {
            val.hash(hasher);
        } else {
            numbered(val, &mut |_| SymId::new(0)).hash(hasher);
            names.into_iter().for_each(|name| mean(name).hash(hasher));
        }
    }
}

/// The same value with other numbers for its names.
fn numbered(val: &Val, number: &mut impl FnMut(SymId) -> SymId) -> Val {
    match val {
        Val::Sym(name, plus) => Val::Sym(number(*name), *plus),
        Val::Many(all) => Val::Many(all.iter().map(|one| numbered(one, number)).collect()),
        Val::Reg(_) | Val::Num(..) | Val::Float(..) | Val::Undefined(_) | Val::Unknown(..) => val.clone(),
    }
}

/// As `needs::vals_of`, but they can be changed.
fn vals_in(what: &mut What, see: &mut impl FnMut(&mut Val)) {
    match what {
        What::Math { a, b, .. } | What::Compare { a, b, .. } | What::FloatMath { a, b, .. } | What::FloatCompare { a, b, .. } => [a, b].into_iter().for_each(see),
        What::Turn { a, .. } => see(a),
        What::Choose { when, yes, no, .. } => [when, yes, no].into_iter().for_each(see),
        What::Pick { from, .. } => see(from),
        What::Put { into, val, .. } => [into, val].into_iter().for_each(see),
        What::Room { size, .. } => see(size),
        What::Free { at } | What::Load { at, .. } => see(at),
        What::Move { from, by, .. } => [from].into_iter().chain(by.iter_mut().map(|one| &mut one.0)).for_each(see),
        What::Store { val, at, .. } => [val, at].into_iter().for_each(see),
        What::Copy { to, from, size, .. } => [to, from, size].into_iter().for_each(see),
        What::Fill { at, byte, size } => [at, byte, size].into_iter().for_each(see),
        What::Call { who, args, if_crash, .. } => {
            if let Who::Value(val) = who {
                see(val);
            }
            args.iter_mut().map(|one| &mut one.0).chain(if_crash.iter_mut().flat_map(|one| &mut one.with)).for_each(see);
        }
        What::Unknown { .. } => {}
        What::Assume { is_so } => see(is_so),
    }
}

fn vals_in_end(end: &mut End, see: &mut impl FnMut(&mut Val)) {
    match end {
        End::Goto(jump) => jump.with.iter_mut().for_each(see),
        End::If { when, yes, no } => [when].into_iter().chain(&mut yes.with).chain(&mut no.with).for_each(see),
        End::Switch { on, cases, other, .. } => [on].into_iter().chain(cases.iter_mut().flat_map(|one| &mut one.1.with)).chain(&mut other.with).for_each(see),
        End::Give(val) => val.iter_mut().for_each(see),
        End::Crash(_, Thrown::This(val)) => see(val),
        End::Crash(_, Thrown::Caught | Thrown::Plain | Thrown::Nothing) | End::Never => {}
    }
}

/// The program as one of the two ways sees it, with the marks of what's in there. Each gets made when somebody asks for it for the first time.
pub struct Gate<'a> {
    program: &'a Program,
    units: &'a [Arc<Unit>],
    constants: &'a Constants,
    pub ids: &'a Ids,
    bodies: Vec<Vec<OnceLock<Mark>>>,
    parts: Vec<Vec<OnceLock<Mark>>>,
    pub flags: Flags,
    pub is_second: bool,
    /// Where the questions get written down.
    pub store: Option<&'a Store>,
}

/// What the search gets of a function that it follows.
#[derive(Clone, Copy)]
pub struct Body<'a> {
    pub registers: u32,
    pub params: &'a [(Reg, Kind)],
    pub looks: &'a [Reg],
    pub blocks: &'a [Block],
    pub is_ours: bool,
    /// NOT IN THE MARK. Whoever does something with them asks for the types as well (`Asks::types`), and then nothing is kept.
    pub inputs: &'a Result<Vec<Input>, Text>,
}

impl<'a> Body<'a> {
    fn of(one: &'a Function) -> Self {
        let Function { symbol: _, place: _, is_ours, params, inputs, answer: _, registers, blocks, looks } = one;
        Body { registers: *registers, params, looks, blocks, is_ours: *is_ours, inputs }
    }
}

/// What everybody may know who calls a function or mentions it.
#[derive(Clone, Copy, Hash)]
pub struct Face<'a> {
    pub params: &'a [(Reg, Kind)],
    pub is_ours: bool,
    pub is_told: bool,
    /// It only runs once, before anybody sees what it sets.
    pub is_start: bool,
    pub name: &'a Text,
}

/// The same for a global. What's in it is another question.
#[derive(Clone, Copy, Hash)]
pub struct Manner {
    pub is_constant: bool,
    pub may_get_code: bool,
    /// No function in there ever gets exchanged.
    pub is_steady: bool,
}

/// What a name in a body or in a global means.
pub enum Means<'a> {
    Fun(Fun, &'a Text),
    Glob(Glob),
    Outside(&'a Text),
}

impl<'a> Gate<'a> {
    pub fn new(program: &'a Program, units: &'a [Arc<Unit>], constants: &'a Constants, ids: &'a Ids, is_second: bool, store: Option<&'a Store>) -> Self {
        let flags = Flags {
            numbers_stay_numbers: program.numbers_stay_numbers,
            others_write_any_time: program.others_write_any_time,
            deep_calls_crash: program.deep_calls_crash,
            tables_are_open: program.tables_are_open,
            has_crash_hook: program.has_crash_hook(),
            has_words: program.has_words(),
        };
        let free = |many: usize| (0..if store.is_some() { many } else { 0 }).map(|_| OnceLock::new()).collect();
        let bodies = units.iter().map(|one| free(one.functions.len())).collect();
        let parts = units.iter().map(|one| free(one.globals.len())).collect();
        Gate { program, units, constants, ids, bodies, parts, flags, is_second, store }
    }

    fn function(&self, one: Fun) -> &'a Function {
        function(&self.units[one.0 as usize], one)
    }

    fn means(&self, unit: u32, name: SymId) -> Means<'a> {
        let text = self.units[unit as usize].name(name);
        match self.program.target(unit, name) {
            Target::Outside => Means::Outside(text),
            Target::Fun(one) => Means::Fun(one, text),
            Target::Glob(one) => Means::Glob(one),
        }
    }

    /// In the mark of whatever has this name in it: all that `Means` gives away.
    fn mean(&self, unit: u32, name: SymId) -> Mark {
        match self.means(unit, name) {
            Means::Outside(text) => mark((0, text)),
            Means::Fun(one, text) => mark((1, self.ids.fun(one), text)),
            Means::Glob(one) => mark((2, self.ids.glob(one))),
        }
    }

    fn body(&self, one: Fun) -> Mark {
        *self.bodies[one.0 as usize][one.1 as usize].get_or_init(|| {
            let Body { registers, params, looks, blocks, is_ours, inputs: _ } = Body::of(self.function(one));
            let mut marking = Marking::default();
            (registers, params, looks, is_ours, blocks.len()).hash(&mut marking);
            // The unit's own numbers for its names are others next time. So each gets the number of its first turn in here, and what they mean comes at the end
            let (mut names, mut at): (Vec<SymId>, FxHashMap<SymId, SymId>) = Default::default();
            let mut number = |name: SymId| *at.entry(name).or_insert_with(|| { names.push(name); SymId::new(names.len() - 1) });
            for block in blocks {
                let Block { params, steps, end } = block;
                (params, steps.len()).hash(&mut marking);
                for step in steps {
                    // Where it stands in the source only counts for what has come out of the library
                    super::within::is_inside(step).hash(&mut marking);
                    let mut has = matches!(step.what, What::Call { who: Who::Known(_), .. });
                    super::needs::vals_of(&step.what, &mut |val| names_in(val, &mut |_| has = true));
                    if !has {
                        step.what.hash(&mut marking);
                        continue;
                    }
                    let mut what = step.what.clone();
                    if let What::Call { who: Who::Known(name), .. } = &mut what {
                        *name = number(*name);
                    }
                    vals_in(&mut what, &mut |val| *val = numbered(val, &mut number));
                    what.hash(&mut marking);
                }
                let mut end = end.clone();
                // The unit's own number for the file, which is another one as soon as the compiler deals the functions out anew. The search never looks at it
                if let End::Crash(place, _) = &mut end {
                    *place = Place::default();
                }
                vals_in_end(&mut end, &mut |val| *val = numbered(val, &mut number));
                end.hash(&mut marking);
            }
            names.iter().for_each(|name| self.mean(one.0, *name).hash(&mut marking));
            marking.mark()
        })
    }

    fn face(&self, one: Fun) -> Face<'a> {
        let unit: &'a Unit = &self.units[one.0 as usize];
        let function = self.function(one);
        Face { params: &function.params, is_ours: function.is_ours, is_told: self.program.is_told(one), is_start: self.program.starts.contains(&one), name: unit.name(function.symbol) }
    }

    fn manner(&self, one: Glob) -> Manner {
        let unit = &self.units[one.0 as usize];
        let Global { symbol, size: _, align: _, parts: _, is_constant, may_get_code, place: _ } = global(unit, one);
        Manner { is_constant: *is_constant, may_get_code: *may_get_code, is_steady: unit.steady.contains(symbol) }
    }

    fn parts(&self, one: Glob) -> Mark {
        *self.parts[one.0 as usize][one.1 as usize].get_or_init(|| {
            let mut marking = Marking::default();
            self.constants.get(&one).hash(&mut marking);
            parts_of(global(&self.units[one.0 as usize], one), &mut marking, |name| self.mean(one.0, name));
            marking.mark()
        })
    }

    fn outside(&self, name: &str) -> Mark {
        mark((self.program.outside(name), self.program.words(name), self.program.crashes_plainly(name)))
    }

    fn named(&self, name: &str) -> Mark {
        self.program.global_named(name).map_or(0, |one| self.ids.glob(one))
    }

    /// The same question as last time: what's the mark of the answer now? The second one says whether that's for good: what's found out about a function may only come later in this run.
    /// `None`: there's nobody any more whom that could be about.
    pub fn now(&self, ask: Ask, id: Mark, known: &Known, words: Option<&Known>) -> Option<(Mark, bool)> {
        let fun = || self.ids.has_fun(id);
        let text = || self.ids.names().get(&Name(id as u64));
        let answer = match ask {
            Ask::Body => self.body(fun()?),
            Ask::Face => mark(self.face(fun()?)),
            Ask::Manner => mark(self.manner(self.ids.has_glob(id)?)),
            Ask::Parts => self.parts(self.ids.has_glob(id)?),
            Ask::Outside => self.outside(text()?),
            // Nobody mentions such a name, so there's no such global
            Ask::Named => text().map_or(0, |one| self.named(one)),
            Ask::Result => known.mark(fun()?)?,
            // That way is over, so nobody comes later
            Ask::Words => words?.mark(fun()?).unwrap_or(UNSEEN),
            Ask::Told => return known.mark(fun()?).map_or(Some((NOT_TOLD, false)), |one| Some((told(one), true))),
        };
        Some((answer, true))
    }

    pub fn shown(&self, one: Fun) -> String {
        self.program.shown(self.face(one).name)
    }

    /// For whoever wants to see what was asked.
    pub fn shown_id(&self, ask: Ask, id: Mark) -> String {
        match ask {
            Ask::Body | Ask::Face | Ask::Result | Ask::Words | Ask::Told => self.ids.has_fun(id).map_or("somebody who's gone".into(), |one| self.shown(one)),
            Ask::Manner | Ask::Parts => self.ids.has_glob(id).map_or("a global that's gone".into(), |one| self.program.shown(self.units[one.0 as usize].name(global(&self.units[one.0 as usize], one).symbol))),
            Ask::Outside | Ask::Named => self.ids.names().get(&Name(id as u64)).map_or("a name that's gone".into(), |one| self.program.shown(one)),
        }
    }
}

const NOT_TOLD: Mark = 0;

/// What `Known::mark` says of one that's done: does the table count for him?
fn told(one: Mark) -> Mark {
    if one == TOLD { 1 } else { NOT_TOLD }
}

#[derive(Default)]
struct Notes {
    is_on: bool,
    seen: FxHashSet<(Ask, Mark)>,
    all: Vec<Question>,
    /// Something has been asked that can't be written down.
    is_lost: bool,
}

/// The search's way to the program, one for each thread.
pub struct Asks<'a> {
    pub gate: &'a Gate<'a>,
    pub known: &'a Known,
    pub words: Option<&'a Known>,
    pub flags: Flags,
    notes: RefCell<Notes>,
    texts: RefCell<FxHashMap<Name, Text>>,
}

impl<'a> Asks<'a> {
    pub fn new(gate: &'a Gate<'a>, known: &'a Known, words: Option<&'a Known>) -> Self {
        Asks { gate, known, words, flags: gate.flags, notes: RefCell::default(), texts: RefCell::default() }
    }

    /// From here on, everything is written down.
    pub fn begin(&self) {
        *self.notes.borrow_mut() = Notes { is_on: self.gate.store.is_some(), ..Notes::default() };
    }

    /// Everything since `begin`. `None`: something in there can't be asked again.
    pub fn end(&self) -> Option<Vec<Question>> {
        let notes = self.notes.take();
        (notes.is_on && !notes.is_lost).then_some(notes.all)
    }

    fn note(&self, ask: Ask, id: impl FnOnce() -> Mark, answer: impl FnOnce() -> Option<Mark>) {
        let mut notes = self.notes.borrow_mut();
        if !notes.is_on {
            return;
        }
        let id = id();
        if !notes.seen.insert((ask, id)) || self.gate.store.is_some_and(|one| one.forgets(ask)) {
            return;
        }
        match answer() {
            Some(answer) => notes.all.push((ask, id, answer)),
            None => {
                if super::between::says() {
                    eprintln!("CAN'T BE KEPT: {ask:?} of {}", self.gate.shown_id(ask, id));
                }
                notes.is_lost = true;
            }
        }
    }

    pub fn id(&self, fun: Fun) -> Mark {
        self.gate.ids.fun(fun)
    }

    /// With everything that the names in there mean.
    pub fn body(&self, fun: Fun) -> Body<'a> {
        self.note(Ask::Body, || self.id(fun), || Some(self.gate.body(fun)));
        Body::of(self.gate.function(fun))
    }

    pub fn face(&self, fun: Fun) -> Face<'a> {
        let face = self.gate.face(fun);
        self.note(Ask::Face, || self.id(fun), || Some(mark(face)));
        face
    }

    /// For languages where a type says that there's no address in something. Types have numbers that only count in their unit, so whoever asks for them can't be kept yet.
    pub fn types(&self, fun: Fun) -> &'a Unit {
        self.notes.borrow_mut().is_lost = true;
        &self.gate.units[fun.0 as usize]
    }

    /// The name is out of a body or a global that has been asked for, and the mark of that says what it means.
    pub fn means(&self, unit: u32, name: SymId) -> Means<'a> {
        self.gate.means(unit, name)
    }

    pub fn name(&self, text: &Text) -> Name {
        let name = Name::of(text);
        if !self.texts.borrow().contains_key(&name) {
            let known = self.gate.ids.used.write().unwrap().entry(name).or_insert_with(|| text.clone()).clone();
            assert!(known == *text, "two names have the same mark");
            self.texts.borrow_mut().insert(name, known);
        }
        name
    }

    pub fn text(&self, name: Name) -> Text {
        if let Some(known) = self.texts.borrow().get(&name) {
            return known.clone();
        }
        let used = self.gate.ids.used.read().unwrap().get(&name).cloned();
        // Whatever an earlier run has found out may lead to a name that nobody has come across in this one
        let text = used.unwrap_or_else(|| self.gate.ids.names()[&name].clone());
        self.texts.borrow_mut().insert(name, text.clone());
        text
    }

    fn asks_outside(&self, name: Name) -> Text {
        let text = self.text(name);
        self.note(Ask::Outside, || name.0.into(), || Some(self.gate.outside(&text)));
        text
    }

    /// What's said about somebody without a body, or about one in the library who counts as such.
    pub fn said(&self, name: Name) -> Option<&'a Outside> {
        let text = self.asks_outside(name);
        self.gate.program.outside(&text).or_else(|| self.gate.program.words(&text))
    }

    /// Does the language part know better than the body?
    pub fn is_outside(&self, name: Name) -> bool {
        let text = self.asks_outside(name);
        self.gate.program.outside(&text).is_some()
    }

    pub fn crashes_plainly(&self, name: Name) -> bool {
        let text = self.asks_outside(name);
        self.gate.program.crashes_plainly(&text)
    }

    pub fn manner(&self, one: Glob) -> Manner {
        let manner = self.gate.manner(one);
        self.note(Ask::Manner, || self.gate.ids.glob(one), || Some(mark(manner)));
        manner
    }

    /// What's in it. That's a question of its own: a constant that only says in which line something stands changes all the time, and the search never looks into it.
    pub fn parts(&self, one: Glob) -> (&'a [(u64, Val, Kind)], Option<&'a Table>) {
        self.note(Ask::Parts, || self.gate.ids.glob(one), || Some(self.gate.parts(one)));
        let unit: &'a Unit = &self.gate.units[one.0 as usize];
        (&global(unit, one).parts, self.gate.constants.get(&one))
    }

    /// A line of the table names it, and nobody's code does.
    pub fn global_named(&self, name: &str) -> Option<Glob> {
        self.note(Ask::Named, || Name::of(name).0.into(), || Some(self.gate.named(name)));
        self.gate.program.global_named(name)
    }

    /// What's known about somebody below, who has been followed already.
    pub fn result(&self, fun: Fun) -> Option<Arc<Effects>> {
        self.note(Ask::Result, || self.id(fun), || self.known.mark(fun));
        self.known.get(fun)
    }

    /// The same by the table's words, on the second way.
    pub fn result_by_words(&self, fun: Fun) -> Option<Arc<Effects>> {
        self.note(Ask::Words, || self.id(fun), || Some(self.words?.mark(fun).unwrap_or(UNSEEN)));
        self.words?.get(fun)
    }

    pub fn is_told_now(&self, fun: Fun) -> bool {
        self.note(Ask::Told, || self.id(fun), || Some(self.known.mark(fun).map_or(NOT_TOLD, told)));
        self.known.is_told(fun)
    }

    /// Only for whoever wants to see something.
    pub fn shown(&self, name: Name) -> String {
        self.gate.program.shown(&self.text(name))
    }

    pub fn shown_fun(&self, fun: Fun) -> String {
        self.gate.shown(fun)
    }
}
