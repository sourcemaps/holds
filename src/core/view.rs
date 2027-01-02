//! What a proof sees of the program, and a list of what it has looked at.
//!
//! A proof from an earlier call still counts if everything that it has looked at is the same now. Nobody has to say what that was. A proof never gets the
//! `Program` or the `Book` into its hands, only a `View`, and that gives nothing away without noting it:
//! - **Functions and globals** can only be read if something has led there. What a function names, and whatever that names in turn, goes into the key of the
//!   proof, together with the `facts!` about each of them.
//! - **Everything else is a question** (`questions!`). It's noted when it's first asked, with its answer. An old proof only counts if all of its questions
//!   have the same answers now. So a question that's new in there is noted from the beginning, and nobody can forget that.
//!
//! Functions have other numbers in the next call. So each one gets a number of its own here, in the order in which the proof gets to know them.

use super::form::{Function, Global, Is, Place, SymId, Text, Type, TypeId, Unit};
use super::program::{Fun, Glob, Names, Program, Start, Target};
use super::rules::{Book, Owners, Rule, Rules, Site, Test, behind, behind_name, reached, sites};
use super::saved::{Marks, mark, name_of};
use super::words::Needs;
use super::look::{Listed, Outside};
use rustc_hash::{FxHashMap, FxHashSet};
use std::cell::RefCell;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Deref;
use std::sync::{Arc, OnceLock};

/// A unit without its functions and globals, which have to be asked for one by one. All that it gives away is in the mark of each of them (`saved::of_unit`).
#[derive(Clone)]
pub struct Here(Arc<Unit>);

impl Here {
    pub fn types(&self) -> &[Type] {
        &self.0.types
    }

    pub fn file(&self, place: Place) -> &Text {
        &self.0.files[place.file as usize]
    }

    pub fn name(&self, one: SymId) -> &Text {
        self.0.name(one)
    }

    pub fn size_of(&self, one: TypeId) -> u64 {
        self.0.size_of(one)
    }

    pub fn is_empty(&self, one: TypeId) -> bool {
        self.0.is_empty(one)
    }

    /// See `Unit::raw_addresses`.
    pub fn raw_addresses(&self) -> bool {
        self.0.raw_addresses
    }
}

/// A function, and what its numbers mean.
#[derive(Clone)]
pub struct Body {
    pub here: Here,
    at: u32,
}

impl Deref for Body {
    type Target = Function;

    fn deref(&self) -> &Function {
        &self.here.0.functions[self.at as usize]
    }
}

impl Body {
    pub fn name(&self) -> &Text {
        self.here.name(self.symbol)
    }
}

/// The same for a global.
#[derive(Clone)]
pub struct Content {
    pub here: Here,
    at: u32,
}

impl Deref for Content {
    type Target = Global;

    fn deref(&self) -> &Global {
        &self.here.0.globals[self.at as usize]
    }
}

impl Content {
    pub fn name(&self) -> &Text {
        self.here.name(self.symbol)
    }
}

/// Does a function keep to its own lines?
#[derive(Clone, Copy, PartialEq, Hash)]
pub enum Right {
    Is(bool),
    /// Another time it may be different, see `Proof::is_partial`.
    ThisTime(bool),
    /// It would take too long for now to find that out.
    Later,
}

/// For whoever asks about others.
pub trait Proofs {
    /// `by`: the function whose proof wants to lean on it.
    fn is_right(&self, one: usize, by: usize) -> Right;
}

/// Everything that there is to look at. It's the same for all proofs, and nobody else gets to see what's in it.
pub struct World<'a> {
    program: &'a Program,
    units: Arc<Vec<Arc<Unit>>>,
    book: &'a Book,
    listed: &'a [Listed],
    forbidden: &'a [Needs],
    graph: Graph,
    /// Every name that somebody here knows something about, by its mark.
    names: OnceLock<FxHashMap<u64, Text>>,
}

/// Where each function and each global leads to. They have one number each: those of the first unit, functions before globals, then those of the second one.
/// Empty: nobody wants to know what gets looked at.
#[derive(Default)]
struct Graph {
    /// For each unit: its first function, and its first global.
    first: Vec<(u32, u32)>,
    nodes: Vec<Node>,
    /// A number of that kind, or a place in `Look::functions` with `LISTED`, or `NOBODY`.
    next: Vec<u32>,
    /// One mark for each function of the list.
    lines: Vec<u64>,
}

struct Node {
    target: Target,
    mark: u64,
    /// In `Graph::next`: what it names, and from the second place on what the facts lead to.
    next: (u32, u32, u32),
}

const LISTED: u32 = 1 << 31;
/// Outside of the program.
const NOBODY: u32 = u32::MAX;

impl Graph {
    fn new(world: &World, marks: &[Arc<Marks>]) -> Graph {
        let mut graph = Graph { lines: world.listed.iter().map(mark).collect(), ..Graph::default() };
        let mut count = 0;
        for unit in world.units.iter() {
            graph.first.push((count, count + unit.functions.len() as u32));
            count += (unit.functions.len() + unit.globals.len()) as u32;
        }
        let all: Vec<u32> = (0..world.units.len() as u32).collect();
        let found = super::check::in_parallel(&all, |&at| {
            let (unit, marks) = (&world.units[at as usize], &marks[at as usize]);
            let (mut nodes, mut next) = (vec![], vec![]);
            let names: Vec<u32> = (0..unit.symbols.len()).map(SymId::new).map(|one| graph.number(world.program.target(at, one))).collect();
            let functions = (0..unit.functions.len() as u32).map(|one| Target::Fun(Fun(at, one)));
            let globals = (0..unit.globals.len() as u32).map(|one| Target::Glob(Glob(at, one)));
            for (target, marked) in std::iter::zip(functions.chain(globals), &marks.0) {
                let first = next.len() as u32;
                next.extend(marked.names.iter().map(|one| names[one.at()]));
                let (then, mut said) = (next.len() as u32, Said::default());
                world.say_facts(target, &mut said);
                next.extend(said.ones.iter().map(|one| match one {
                    One::Thing(one) => graph.number(*one),
                    One::Listed(one) => *one as u32 | LISTED,
                }));
                nodes.push(Node { target, mark: mark((marked.mark, said.hasher.finish())), next: (first, then, next.len() as u32) });
            }
            (nodes, next)
        });
        for (nodes, next) in found {
            let by = graph.next.len() as u32;
            graph.nodes.extend(nodes.into_iter().map(|one| Node { next: (one.next.0 + by, one.next.1 + by, one.next.2 + by), ..one }));
            graph.next.extend(next);
        }
        graph
    }

    /// `NOBODY` as well for what a machine has fetched: only its `Eyes` know that, and whoever asks a `View` about it gets nothing that can be kept.
    fn number(&self, one: Target) -> u32 {
        let first = |unit: u32| self.first.get(unit as usize);
        match one {
            Target::Outside => None,
            Target::Fun(one) => first(one.0).map(|first| first.0 + one.1),
            Target::Glob(one) => first(one.0).map(|first| first.1 + one.1),
        }
        .unwrap_or(NOBODY)
    }
}

/// Numbers for all functions and globals that a proof has got to, in the order in which it got to know them. The next call finds the same order, as long as
/// everything is the same. And a sum over all of that, and over all answers.
struct Numbers {
    /// 0: nothing has led there yet.
    of: Vec<u32>,
    things: Vec<u32>,
    /// How many of them have been looked at.
    done: usize,
    of_listed: FxHashMap<u32, u32>,
    listed: Vec<u32>,
    sum: DefaultHasher,
}

/// Something with another number in the next call.
enum One {
    Thing(Target),
    Listed(usize),
}

/// What an answer says: plain data goes right into the sum, and whatever gets a number stands beside it.
#[derive(Default)]
pub struct Said {
    hasher: DefaultHasher,
    ones: Vec<One>,
    /// Nobody can tell whether that's the same the next time.
    is_vague: bool,
    /// It would take too long to find out.
    is_late: bool,
}

/// How to say an answer.
trait Say {
    fn say(&self, to: &mut Said);
}

macro_rules! plain { ($($name:ty),*) => { $(impl Say for $name {
    fn say(&self, to: &mut Said) {
        self.hash(&mut to.hasher);
    }
})* }; }
plain!(bool, u32, u64, str, Needs, Start, Outside);

macro_rules! things { ($($name:ident),*) => { $(impl Say for $name {
    fn say(&self, to: &mut Said) {
        to.ones.push(One::Thing((*self).into()));
    }
})* }; }
things!(Fun, Glob, Target);

/// A place in `Look::functions`.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct At(usize);

impl Say for At {
    fn say(&self, to: &mut Said) {
        to.ones.push(One::Listed(self.0));
    }
}

/// See `Book::told`.
impl Say for Vec<usize> {
    fn say(&self, to: &mut Said) {
        (self.len() as u64).say(to);
        self.iter().for_each(|one| At(*one).say(to));
    }
}

impl<T: Say + ?Sized> Say for &T {
    fn say(&self, to: &mut Said) {
        (**self).say(to);
    }
}

impl<T: Say + ?Sized> Say for Arc<T> {
    fn say(&self, to: &mut Said) {
        (**self).say(to);
    }
}

impl<T: Say> Say for Option<T> {
    fn say(&self, to: &mut Said) {
        self.is_some().say(to);
        self.iter().for_each(|one| one.say(to));
    }
}

impl<T: Say> Say for [T] {
    fn say(&self, to: &mut Said) {
        (self.len() as u64).say(to);
        self.iter().for_each(|one| one.say(to));
    }
}

impl<T: Say> Say for Vec<T> {
    fn say(&self, to: &mut Said) {
        self[..].say(to);
    }
}

impl<A: Say, B: Say> Say for (A, B) {
    fn say(&self, to: &mut Said) {
        self.0.say(to);
        self.1.say(to);
    }
}

impl Say for Site {
    fn say(&self, to: &mut Said) {
        let Site { line, listed, is_call } = *self;
        ((line, is_call), At(listed)).say(to);
    }
}

impl Say for Rules {
    fn say(&self, to: &mut Said) {
        let Rules { listed, inputs, answers } = self;
        At(*listed).say(to);
        (inputs.len() as u64).say(to);
        inputs.iter().for_each(|one| (one.0 as u64, &one.1).say(to));
        answers.say(to);
    }
}

impl Say for Rule {
    fn say(&self, to: &mut Said) {
        let Rule { limit, test } = self;
        (*limit as u64).say(to);
        match test {
            Test::Ranges(ranges, signed) => (0u32, ranges, signed).hash(&mut to.hasher),
            Test::Asks(one) => (1u32, *one).say(to),
            Test::Unknown(why) => (2u32, why).say(to),
        }
    }
}

/// The mark of the bodies that somebody can fetch, if there are any (`Bodies::mark`).
#[derive(Clone, Copy)]
struct Library(Option<Option<u64>>);

impl Say for Library {
    fn say(&self, to: &mut Said) {
        to.is_vague |= self.0 == Some(None);
        self.0.hash(&mut to.hasher);
    }
}

impl Say for Right {
    fn say(&self, to: &mut Said) {
        to.is_late |= *self == Right::Later;
        to.is_vague |= matches!(self, Right::ThisTime(_));
        self.hash(&mut to.hasher);
    }
}

impl Numbers {
    fn new(graph: &Graph) -> Numbers {
        Numbers { of: vec![0; graph.nodes.len()], things: vec![], done: 0, of_listed: FxHashMap::default(), listed: vec![], sum: DefaultHasher::new() }
    }

    fn number(&mut self, graph: &Graph, one: u32) -> u32 {
        if one == NOBODY {
            return NOBODY;
        }
        if one & LISTED != 0 {
            let next = self.listed.len() as u32;
            return *self.of_listed.entry(one).or_insert_with(|| {
                self.listed.push(one & !LISTED);
                self.sum.write_u64(graph.lines[(one & !LISTED) as usize]);
                next
            }) | LISTED;
        }
        let known = &mut self.of[one as usize];
        if *known == 0 {
            self.things.push(one);
            *known = self.things.len() as u32;
        }
        *known
    }

    /// Takes an answer in, and whatever it leads to.
    fn take(&mut self, graph: &Graph, said: &Said) {
        self.sum.write_u64(said.hasher.finish());
        for one in &said.ones {
            let one = match one {
                One::Thing(one) => graph.number(*one),
                One::Listed(one) => *one as u32 | LISTED,
            };
            let number = self.number(graph, one);
            self.sum.write_u32(number);
        }
        let mut bytes: Vec<u8> = vec![];
        while let Some(one) = self.things.get(self.done) {
            let node = &graph.nodes[*one as usize];
            self.done += 1;
            bytes.clear();
            bytes.extend(node.mark.to_le_bytes());
            for one in &graph.next[node.next.0 as usize..node.next.2 as usize] {
                bytes.extend(self.number(graph, *one).to_le_bytes());
            }
            self.sum.write(&bytes);
        }
    }
}

/// What a question is about, as bytes for the next call.
trait About: Sized {
    /// `None`: nothing has led there, so nobody could find it again.
    fn write(&self, numbers: &Numbers, world: &World, to: &mut Vec<u8>) -> Option<()>;
    fn read(numbers: &Numbers, world: &World, from: &mut &[u8]) -> Option<Self>;
}

fn write_number(mut one: u64, to: &mut Vec<u8>) {
    while one >= 0x80 {
        to.push(one as u8 | 0x80);
        one >>= 7;
    }
    to.push(one as u8);
}

fn read_number(from: &mut &[u8]) -> Option<u64> {
    let (mut found, mut at) = (0, 0);
    loop {
        let one = from.split_off_first()?;
        found |= ((one & 0x7f) as u64).checked_shl(at)?;
        at += 7;
        if one & 0x80 == 0 {
            return Some(found);
        }
    }
}

impl About for Target {
    fn write(&self, numbers: &Numbers, world: &World, to: &mut Vec<u8>) -> Option<()> {
        let number = if *self == Target::Outside { 0 } else { *numbers.of.get(world.graph.number(*self) as usize).filter(|one| **one != 0)? };
        write_number(number as u64, to);
        Some(())
    }

    fn read(numbers: &Numbers, world: &World, from: &mut &[u8]) -> Option<Target> {
        let number = read_number(from)? as usize;
        if number == 0 { Some(Target::Outside) } else { Some(world.graph.nodes[*numbers.things.get(number - 1)? as usize].target) }
    }
}

macro_rules! about_things { ($($name:ident),*) => { $(impl About for $name {
    fn write(&self, numbers: &Numbers, world: &World, to: &mut Vec<u8>) -> Option<()> {
        Target::from(*self).write(numbers, world, to)
    }

    fn read(numbers: &Numbers, world: &World, from: &mut &[u8]) -> Option<$name> {
        $name::of(Target::read(numbers, world, from)?)
    }
})* }; }
about_things!(Fun, Glob);

impl About for At {
    fn write(&self, numbers: &Numbers, _: &World, to: &mut Vec<u8>) -> Option<()> {
        write_number(*numbers.of_listed.get(&(self.0 as u32 | LISTED))? as u64, to);
        Some(())
    }

    fn read(numbers: &Numbers, _: &World, from: &mut &[u8]) -> Option<At> {
        Some(At(*numbers.listed.get(read_number(from)? as usize)? as usize))
    }
}

impl About for Vec<Fun> {
    fn write(&self, numbers: &Numbers, world: &World, to: &mut Vec<u8>) -> Option<()> {
        write_number(self.len() as u64, to);
        self.iter().try_for_each(|one| one.write(numbers, world, to))
    }

    fn read(numbers: &Numbers, world: &World, from: &mut &[u8]) -> Option<Vec<Fun>> {
        (0..read_number(from)?).map(|_| Fun::read(numbers, world, from)).collect()
    }
}

impl About for u32 {
    fn write(&self, _: &Numbers, _: &World, to: &mut Vec<u8>) -> Option<()> {
        write_number(*self as u64, to);
        Some(())
    }

    fn read(_: &Numbers, _: &World, from: &mut &[u8]) -> Option<u32> {
        read_number(from)?.try_into().ok()
    }
}

/// Only the mark of a name gets kept. `None`: here, nobody has ever heard of the one with that mark.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Name(Option<Text>);

impl About for Name {
    fn write(&self, _: &Numbers, _: &World, to: &mut Vec<u8>) -> Option<()> {
        to.extend(mark(self.0.as_deref()?).to_le_bytes());
        Some(())
    }

    fn read(_: &Numbers, world: &World, from: &mut &[u8]) -> Option<Name> {
        let (found, rest) = from.split_first_chunk()?;
        *from = rest;
        let names = world.names.get_or_init(|| world.program.known_names().map(|one| (mark(&*one), one)).collect());
        Some(Name(names.get(&u64::from_le_bytes(*found)).cloned()))
    }
}

/// Where the answers come from.
#[derive(Clone, Copy)]
struct Source<'a> {
    world: &'a World<'a>,
    proofs: Option<&'a dyn Proofs>,
}

/// What a circle of functions that get proven together has seen so far.
pub struct View<'a> {
    from: Source<'a>,
    /// `None`: nobody wants to know.
    notes: Option<RefCell<Notes>>,
}

struct Notes {
    numbers: Numbers,
    /// One sum for everything that's known before the first question.
    key: u64,
    seen: FxHashSet<Question>,
    text: Vec<u8>,
    is_vague: bool,
}

/// Is what's known from before still true?
pub enum Still {
    Same,
    Differs,
    /// It would take too long for now to find that out.
    Later,
}

/// What's known about each function (`Fun`) or global (`Glob`) for itself. This goes into the key of every proof that something leads there, whether it asks for it
/// or not. So these are for what proofs ask all the time, and what hardly ever changes while the function stays as it is.
macro_rules! facts { ($($(#[$about:meta])* $see:vis $name:ident($of:ident) -> $answer:ty = $find:expr;)*) => {
    impl<'a> View<'a> {
        $($(#[$about])* $see fn $name(&self, one: $of) -> $answer {
            self.is_known(one.into());
            let find: fn(&'a World<'a>, $of) -> $answer = $find;
            find(self.from.world, one)
        })*
    }

    impl World<'_> {
        fn say_facts(&self, one: Target, to: &mut Said) {
            $(if let Some(one) = <$of>::of(one) {
                fn find<'a>(world: &'a World<'a>, one: $of) -> $answer {
                    let find: fn(&'a World<'a>, $of) -> $answer = $find;
                    find(world, one)
                }
                find(self, one).say(to);
            })*
        }
    }
}; }

/// Everything else that a proof can ask. Whatever stands here gets noted with its answer.
macro_rules! questions { ($($(#[$about:meta])* $see:vis $name:ident $is:ident($($arg:ident: $ty:ty),*) -> $answer:ty = $find:expr;)*) => {
    #[derive(Clone, PartialEq, Eq, Hash)]
    enum Question { $($is($($ty),*)),* }

    impl<'a> View<'a> {
        $($(#[$about])* $see fn $name(&self, $($arg: $ty),*) -> $answer {
            let find: fn(Source<'a>, $($ty),*) -> $answer = $find;
            let found = find(self.from, $($arg.clone()),*);
            self.note(|| Question::$is($($arg),*), &found);
            found
        })*
    }

    impl Question {
        fn write(&self, numbers: &Numbers, world: &World, to: &mut Vec<u8>) -> Option<()> {
            let mut kind = 0u8;
            $(
                if let Question::$is($($arg),*) = self {
                    to.push(kind);
                    $($arg.write(numbers, world, to)?;)*
                    return Some(());
                }
                kind += 1;
            )*
            let _ = kind;
            None
        }

        fn read(numbers: &Numbers, world: &World, from: &mut &[u8]) -> Option<Question> {
            let mut kind = *from.split_off_first()?;
            $(
                if kind == 0 {
                    return Some(Question::$is($(<$ty as About>::read(numbers, world, from)?),*));
                }
                kind = kind.wrapping_sub(1);
            )*
            let _ = kind;
            None
        }

        /// Asks it again.
        fn say<'a>(&self, from: Source<'a>, to: &mut Said) {
            match self {
                $(Question::$is($($arg),*) => {
                    let find: fn(Source<'a>, $($ty),*) -> $answer = $find;
                    find(from, $($arg.clone()),*).say(to);
                })*
            }
        }
    }
}; }

facts! {
    /// See `Program::starts`.
    pub is_start(Fun) -> bool = |world, one| world.program.starts.contains(&one);
    pub is_done(Fun) -> bool = |world, one| world.program.is_done(one);
    pub start(Fun) -> Start = |world, one| world.program.start(one);
    pub written_by(Fun) -> &'a [Glob] = |world, one| world.program.written_by(one);
    /// See `Program::hidden`.
    pub hidden(Fun) -> (Needs, bool) = |world, one| world.program.hidden(one);
    pub is_owned(Fun) -> bool = |world, one| world.book.is_owned(one);
    pub rules(Fun) -> Option<&'a Arc<Rules>> = |world, one| world.book.rules.get(&one);
    /// See `Book::told`.
    pub told(Fun) -> Option<&'a Vec<usize>> = |world, one| world.book.told.get(&one);
    pub is_outer(Glob) -> bool = |world, one| world.program.is_outer(one);
    pub is_kept(Glob) -> bool = |world, one| world.program.is_kept(one);
    pub before(Glob) -> Option<Glob> = |world, one| world.program.before(one);
}

questions! {
    bodies_at Bodies(at: At) -> &'a [Fun] = |from, at| &from.world.book.bodies[at.0];
    inner_at Inner(at: At) -> &'a [Fun] = |from, at| &from.world.book.inner[at.0];
    lying_at Lying(at: At) -> &'a [Fun] = |from, at| &from.world.book.lying[at.0];
    not_all_at NotAll(at: At) -> &'a Option<Text> = |from, at| &from.world.book.not_all[at.0];
    names_some_at NamesSome(at: At) -> bool = |from, at| from.world.book.names_some(at.0);
    forbidden_at Forbidden(at: At) -> Needs = |from, at| from.world.forbidden[at.0];
    is_right_at IsRight(one: At, by: At) -> Right = |from, one, by| from.proofs.map_or(Right::ThisTime(false), |proofs| proofs.is_right(one.0, by.0));
    /// See the functions of the same names in `rules`.
    pub sites Sites(one: Fun) -> Vec<Site> = |from, one| from.world.book.sites(from.world.program, one);
    pub reached Reached(one: Target) -> Arc<Vec<Fun>> = |from, one| from.world.book.reached(from.world.program, one);
    pub behind Behind(one: Target) -> Arc<(bool, Vec<Fun>)> = |from, one| from.world.book.behind(from.world.program, one);
    is_only_told_at IsOnlyTold(caller: Fun, called: At) -> bool = |from, caller, called| from.world.book.is_only_told(caller, called.0);
    told_closures_of ToldClosures(called: At) -> Vec<Fun> = |from, called| sorted(from.world.book.told_closures(called.0));
    /// Is it the body of a function of the list?
    pub is_body IsBody(one: Fun) -> bool = |from, one| from.world.book.bodies.iter().any(|all| all.contains(&one));
    near_of Near(at: At) -> Vec<Fun> = |from, at| sorted(from.world.book.near(from.world.program, at.0));
    led_to_from LedTo(at: At, all: Vec<Fun>) -> Vec<Fun> = |from, at, all| sorted(from.world.book.led_to(from.world.program, at.0, all));
    is_handed_at IsHanded(at: At, all: Vec<Fun>, closure: Fun) -> bool = |from, at, all, closure| from.world.book.is_handed(from.world.program, at.0, all.into_iter(), closure);
    /// Does it stand in a function that leads to it?
    pub is_near_somebody IsNear(closure: Fun) -> bool = |from, closure| from.world.book.owners(closure).any(|one| from.world.book.near(from.world.program, one).contains(&closure));
    pub is_mentioned IsMentioned(one: Fun) -> bool = |from, one| from.world.book.is_mentioned(from.world.program, one);
    pub calls_itself CallsItself(one: Fun) -> bool = |from, one| from.world.book.calls_itself(from.world.program, one);
    /// See `Program::set_up`.
    pub is_set_up IsSetUp(one: Glob) -> bool = |from, one| from.world.program.set_up.contains(&one);
    pub staying Staying(one: Fun, most: u32) -> Vec<Glob> = |from, one, most| from.world.program.staying(one, most as usize);
    pub is_safe IsSafe() -> bool = |from| from.world.program.is_safe;
    pub numbers_stay_numbers NumbersStay() -> bool = |from| from.world.program.numbers_stay_numbers;
    /// Is there a unit with `Unit::shows_unset`?
    pub shows_unset ShowsUnset() -> bool = |from| from.world.units.iter().any(|one| one.shows_unset);
    library Library() -> Library = |from| Library(from.world.program.library());
    /// See `Program::library_of`. For a name that nobody here has, nothing is different.
    library_of LibraryOf(name: Name) -> u64 = |from, name| name.0.and_then(|one| from.world.program.library_of(&one)).unwrap_or(0);
    outside_by Outside(name: Name) -> Option<&'a Outside> = |from, name| from.world.program.outside(&name.0?);
    /// See `Program::hidden_by`.
    hidden_by HiddenBy(name: Name) -> (Needs, bool) = |from, name| name.0.map_or((Needs::NOTHING, false), |one| from.world.program.hidden_by(&one));
    is_followed_by IsFollowed(name: Name) -> bool = |from, name| name.0.is_none_or(|one| from.world.program.is_followed(&one));
    named_by Named(name: Name) -> Target = |from, name| name.0.map_or(Target::Outside, |one| from.world.program.named(&one));
}

/// In the order in which they stand in the units, which is the same for the same units.
fn sorted(all: impl IntoIterator<Item = Fun>) -> Vec<Fun> {
    let mut all: Vec<Fun> = all.into_iter().collect();
    all.sort_unstable();
    all
}

impl<'a> World<'a> {
    pub fn new(program: &'a Program, book: &'a Book, listed: &'a [Listed], forbidden: &'a [Needs], marks: &[Arc<Marks>]) -> Self {
        let mut world = World { listed, forbidden, ..World::unnoted(program, book) };
        world.graph = Graph::new(&world, marks);
        world
    }

    /// Without the list of functions, and nobody will know what somebody has looked at.
    pub fn unnoted(program: &'a Program, book: &'a Book) -> Self {
        World { program, units: program.units(), book, listed: &[], forbidden: &[], graph: Graph::default(), names: OnceLock::new() }
    }

}

impl<'a> View<'a> {
    /// For proofs of these functions. What they lead to is known from the beginning, and one sum over all of that is their key.
    pub fn new(world: &'a World<'a>, proofs: &'a dyn Proofs, circle: &[usize]) -> Self {
        let from = Source { world, proofs: Some(proofs) };
        let mut notes = Notes { numbers: Numbers::new(&world.graph), key: 0, seen: FxHashSet::default(), text: vec![], is_vague: false };
        for at in circle.iter().copied().map(At) {
            let mut said = Said::default();
            at.say(&mut said);
            for one in [Question::Bodies(at), Question::Inner(at), Question::Lying(at), Question::NotAll(at), Question::NamesSome(at), Question::Forbidden(at)] {
                one.say(from, &mut said);
                notes.seen.insert(one);
            }
            notes.numbers.take(&world.graph, &said);
        }
        notes.key = notes.numbers.sum.finish();
        View { from, notes: Some(RefCell::new(notes)) }
    }

    /// For somebody whose result nobody keeps.
    pub fn unnoted(world: &'a World<'a>) -> Self {
        View { from: Source { world, proofs: None }, notes: None }
    }

    pub fn key(&self) -> u64 {
        self.notes.as_ref().map_or(0, |one| one.borrow().key)
    }

    /// Who is it, for a process that comes after this one? If it has changed since, it's another one.
    pub fn mark(&self, at: usize) -> u64 {
        mark((self.key(), name_of(&self.from.world.listed[at]))).max(1)
    }

    /// All questions, and a sum over their answers. `None`: some of that could be something else the next time, and nobody would notice.
    pub fn noted(&self) -> Option<(Vec<u8>, u64)> {
        let notes = self.notes.as_ref()?.borrow();
        (!notes.is_vague).then(|| (notes.text.clone(), notes.numbers.sum.finish()))
    }

    /// Asks all of these questions again.
    pub fn is_still(&self, mut text: &[u8], sum: u64) -> Still {
        let Some(notes) = &self.notes else { return Still::Differs };
        let graph = &self.from.world.graph;
        while !text.is_empty() {
            let Some(question) = Question::read(&notes.borrow().numbers, self.from.world, &mut text) else { return Still::Differs };
            let mut said = Said::default();
            question.say(self.from, &mut said);
            if said.is_late {
                return Still::Later;
            }
            notes.borrow_mut().numbers.take(graph, &said);
        }
        if notes.borrow().numbers.sum.finish() == sum { Still::Same } else { Still::Differs }
    }

    /// The number of a function of the list that this proof knows, for the next call, and the other way round.
    pub fn number_of(&self, at: usize) -> Option<u32> {
        self.notes.as_ref()?.borrow().numbers.of_listed.get(&(at as u32 | LISTED)).copied()
    }

    pub fn listed_by(&self, number: u32) -> Option<usize> {
        self.notes.as_ref()?.borrow().numbers.listed.get(number as usize).map(|one| *one as usize)
    }

    fn note(&self, question: impl FnOnce() -> Question, answer: &dyn Say) {
        let Some(notes) = &self.notes else { return };
        let (notes, question) = (&mut *notes.borrow_mut(), question());
        if notes.seen.contains(&question) {
            return;
        }
        let graph = &self.from.world.graph;
        if question.write(&notes.numbers, self.from.world, &mut notes.text).is_none() {
            return notes.is_strange();
        }
        let mut said = Said::default();
        answer.say(&mut said);
        notes.is_vague |= said.is_vague || said.is_late;
        notes.numbers.take(graph, &said);
        notes.seen.insert(question);
    }

    /// Something has led there. Otherwise the proof can't be kept, because nobody would notice if this changed.
    fn is_known(&self, one: Target) {
        let Some(notes) = &self.notes else { return };
        let number = self.from.world.graph.number(one);
        let is_known = notes.borrow().numbers.of.get(number as usize).is_some_and(|one| *one != 0);
        if !is_known {
            notes.borrow_mut().is_strange();
        }
    }

    /// Whoever gets a body from somewhere else than out of the program itself has nothing in there that anybody can keep.
    pub fn is_vague(&self) {
        let _ = self.notes.as_ref().map(|one| one.borrow_mut().is_vague = true);
    }

    pub fn function(&self, one: Fun) -> Body {
        self.is_known(one.into());
        Body { here: Here(self.from.world.units[one.0 as usize].clone()), at: one.1 }
    }

    pub fn global(&self, one: Glob) -> Content {
        self.is_known(one.into());
        Content { here: Here(self.from.world.units[one.0 as usize].clone()), at: one.1 }
    }

    /// What this name means in this unit. It stands in something that's known, so this is known as well.
    pub fn target(&self, unit: u32, name: SymId) -> Target {
        let found = self.from.world.program.target(unit, name);
        if found != Target::Outside {
            self.is_known(found);
        }
        found
    }

    /// See `Program::outside`.
    pub fn outside(&self, name: &Text) -> Option<&'a Outside> {
        self.outside_by(Name(Some(name.clone())))
    }

    /// See `Program::is_followed`.
    pub fn is_followed(&self, name: &Text) -> bool {
        self.is_followed_by(Name(Some(name.clone())))
    }

    pub fn listed(&self, at: usize) -> &'a Listed {
        if let Some(notes) = &self.notes
            && !notes.borrow().numbers.of_listed.contains_key(&(at as u32 | LISTED))
        {
            notes.borrow_mut().is_strange();
        }
        &self.from.world.listed[at]
    }

    pub fn bodies(&self, at: usize) -> &'a [Fun] {
        self.bodies_at(At(at))
    }

    pub fn inner(&self, at: usize) -> &'a [Fun] {
        self.inner_at(At(at))
    }

    pub fn lying(&self, at: usize) -> &'a [Fun] {
        self.lying_at(At(at))
    }

    /// Everything that says something about this one.
    pub fn all_of(&self, at: usize) -> impl Iterator<Item = Fun> + use<'a> {
        [self.bodies(at), self.inner(at), self.lying(at)].into_iter().flatten().copied()
    }

    pub fn not_all(&self, at: usize) -> &'a Option<Text> {
        self.not_all_at(At(at))
    }

    pub fn names_some(&self, at: usize) -> bool {
        self.names_some_at(At(at))
    }

    pub fn forbidden(&self, at: usize) -> Needs {
        self.forbidden_at(At(at))
    }

    /// See `Proofs::is_right`.
    pub fn is_right(&self, one: usize, by: usize) -> Right {
        self.is_right_at(At(one), At(by))
    }

    pub fn is_only_told(&self, caller: Fun, called: usize) -> bool {
        self.is_only_told_at(caller, At(called))
    }

    pub fn told_closures(&self, called: usize) -> Vec<Fun> {
        self.told_closures_of(At(called))
    }

    /// See `Book::near`.
    pub fn near(&self, at: usize) -> Vec<Fun> {
        self.near_of(At(at))
    }

    pub fn led_to(&self, at: usize, from: Vec<Fun>) -> Vec<Fun> {
        self.led_to_from(At(at), from)
    }

    pub fn is_handed(&self, at: usize, from: impl Iterator<Item = Fun>, closure: Fun) -> bool {
        self.is_handed_at(At(at), sorted(from), closure)
    }

    /// As people write it. Only for `HOLDS_WHY`: no answer may depend on it.
    pub fn explained(&self, name: &str) -> String {
        self.from.world.program.shown(name)
    }
}

impl Notes {
    /// Somebody has got at something that nothing here has led to. That's no danger, because nobody keeps this proof now. But it takes its time again and again.
    fn is_strange(&mut self) {
        self.is_vague = true;
        debug_assert!(false, "a proof looks at something that nothing has led to");
    }
}

/// What one machine sees: a view, and the bodies that this machine has fetched. No other one gets to know those, or its answer would depend on who comes first.
pub struct Eyes<'a> {
    pub view: &'a View<'a>,
    /// Their numbers go on behind those of the program.
    units: Vec<Arc<Unit>>,
    names: FxHashMap<Text, Target>,
    /// If it follows a start: the globals that nobody has written yet when that begins.
    pub unwritten: Vec<Glob>,
}

impl<'a> Eyes<'a> {
    pub fn new(view: &'a View<'a>) -> Self {
        Eyes { view, units: vec![], names: FxHashMap::default(), unwritten: vec![] }
    }

    /// The unit, if it's one that has been fetched. What's in there goes with `View::library`.
    fn fetched(&self, unit: u32) -> Option<&Arc<Unit>> {
        self.units.get((unit as usize).checked_sub(self.view.from.world.units.len())?)
    }

    pub fn is_fetched(&self, one: Target) -> bool {
        matches!(one, Target::Fun(Fun(unit, _)) | Target::Glob(Glob(unit, _)) if self.fetched(unit).is_some())
    }

    /// Something in this unit has to be known already.
    pub fn here(&self, unit: u32) -> Here {
        Here(self.fetched(unit).unwrap_or_else(|| &self.view.from.world.units[unit as usize]).clone())
    }

    pub fn function(&self, one: Fun) -> Body {
        self.fetched(one.0).map_or_else(|| self.view.function(one), |unit| Body { here: Here(unit.clone()), at: one.1 })
    }

    pub fn global(&self, one: Glob) -> Content {
        self.fetched(one.0).map_or_else(|| self.view.global(one), |unit| Content { here: Here(unit.clone()), at: one.1 })
    }

    pub fn is_start(&self, one: Fun) -> bool {
        self.fetched(one.0).is_none() && self.view.is_start(one)
    }

    /// What a list says about this function of the library and its body doesn't show, and whether nobody knows that yet.
    pub fn hidden(&self, one: Fun) -> (Needs, bool) {
        match self.fetched(one.0) {
            None => self.view.hidden(one),
            Some(_) => self.view.hidden_by(Name(Some(self.function(one).name().clone()))),
        }
    }

    pub fn is_owned(&self, one: Fun) -> bool {
        self.fetched(one.0).is_none() && self.view.is_owned(one)
    }

    pub fn rules(&self, one: Fun) -> Option<&'a Arc<Rules>> {
        if self.fetched(one.0).is_some() { None } else { self.view.rules(one) }
    }

    /// Does this lead to a function with something to say about its inputs?
    pub fn leads_to_limits(&self, one: Glob) -> bool {
        self.reached(one.into()).iter().any(|one| self.rules(*one).is_some_and(|one| !one.inputs.is_empty()))
    }

    pub fn is_outer(&self, one: Glob) -> bool {
        self.fetched(one.0).is_none() && self.view.is_outer(one)
    }

    pub fn is_kept(&self, one: Glob) -> bool {
        self.fetched(one.0).is_none() && self.view.is_kept(one)
    }

    pub fn is_set_up(&self, one: Glob) -> bool {
        self.fetched(one.0).is_none() && self.view.is_set_up(one)
    }

    /// What this name means in this unit, at the moment when the function runs that this began with.
    pub fn target(&self, unit: u32, name: SymId) -> Target {
        let found = match self.fetched(unit) {
            Some(here) => match here.symbols[name.at()].is {
                Is::Function(at) => return Target::Fun(Fun(unit, at)),
                Is::Global(at) => return Target::Glob(Glob(unit, at)),
                Is::Elsewhere => self.view.named_by(Name(Some(here.name(name).clone()))),
            },
            None => self.view.target(unit, name),
        };
        match found {
            // Constants stand for these now, but not yet for whoever writes them
            Target::Glob(one) if !self.unwritten.is_empty() => Target::Glob(self.view.before(one).filter(|one| self.unwritten.contains(one)).unwrap_or(one)),
            other @ (Target::Fun(_) | Target::Glob(_) | Target::Outside) => other,
        }
    }

    /// For a name without a body: maybe somebody can fetch one.
    pub fn fetch(&mut self, name: &Text) -> Option<Target> {
        self.asks_for(name);
        if !self.names.contains_key(name) {
            let new = self.view.from.world.program.fetch(name);
            // Not before that: only then it knows whether it could read its library
            self.view.library();
            if self.view.from.world.program.library() == Some(None) {
                self.view.is_vague();
            }
            let new = new?;
            if new.unread.is_some() {
                self.view.is_vague(); // the next time, somebody may be able to read it
            }
            super::program::add_names(&mut self.names, (self.view.from.world.units.len() + self.units.len()) as u32, &new);
            self.units.push(new);
        }
        self.names.get(name).copied()
    }

    /// Whatever it gets by this name, also if that came along with another one.
    fn asks_for(&self, name: &Text) {
        if self.view.from.world.program.library_of(name).is_some() {
            self.view.library_of(Name(Some(name.clone())));
        }
    }

    pub fn is_fetched_as(&self, name: &Text, one: Target) -> bool {
        self.asks_for(name);
        self.names.get(name) == Some(&one)
    }

    /// See the functions of the same names in `rules`.
    pub fn reached(&self, from: Target) -> Arc<Vec<Fun>> {
        if self.is_fetched(from) { Arc::new(reached(self, from)) } else { self.view.reached(from) }
    }

    pub fn sites(&self, one: Fun) -> Vec<Site> {
        if self.is_fetched(one.into()) { sites(self, one) } else { self.view.sites(one) }
    }

    /// The same for what this name leads to.
    pub fn behind(&self, unit: u32, name: SymId) -> Arc<(bool, Vec<Fun>)> {
        let (here, is_fetched) = (self.here(unit), self.fetched(unit).is_some());
        let (is_called, below) = if is_fetched { behind_name(self, unit, name, here.name(name)) } else { behind_name(self.view, unit, name, here.name(name)) };
        match below {
            None => Arc::new((is_called, vec![])),
            Some(below) if is_fetched => Arc::new(behind(self, below)),
            Some(below) => self.view.behind(below),
        }
    }
}

impl Names for View<'_> {
    fn function(&self, one: Fun) -> Body {
        self.function(one)
    }

    fn global(&self, one: Glob) -> Content {
        self.global(one)
    }

    fn target(&self, unit: u32, name: SymId) -> Target {
        self.target(unit, name)
    }

    fn outside(&self, name: &Text) -> Option<&Outside> {
        self.outside(name)
    }
}

/// For what has been fetched, and for what that leads to.
impl Names for Eyes<'_> {
    fn function(&self, one: Fun) -> Body {
        self.function(one)
    }

    fn global(&self, one: Glob) -> Content {
        self.global(one)
    }

    fn target(&self, unit: u32, name: SymId) -> Target {
        match self.target(unit, name) {
            Target::Outside => self.names.get(self.here(unit).name(name)).copied().unwrap_or(Target::Outside),
            known @ (Target::Fun(_) | Target::Glob(_)) => known,
        }
    }

    fn outside(&self, name: &Text) -> Option<&Outside> {
        self.view.outside(name)
    }
}

impl Owners for Eyes<'_> {
    fn is_owned(&self, one: Fun) -> bool {
        self.is_owned(one)
    }

    fn rules(&self, one: Fun) -> Option<&Arc<Rules>> {
        self.rules(one)
    }

    fn told(&self, one: Fun) -> Option<&Vec<usize>> {
        if self.fetched(one.0).is_some() { None } else { self.view.told(one) }
    }

    fn reached(&self, one: Target) -> Arc<Vec<Fun>> {
        Arc::new(reached(self, one))
    }
}

/// The program as it lies there, for whoever proves nothing.
impl Names for Program {
    fn function(&self, one: Fun) -> Body {
        Body { here: Here(self.unit(one.0)), at: one.1 }
    }

    fn global(&self, one: Glob) -> Content {
        Content { here: Here(self.unit(one.0)), at: one.1 }
    }

    fn target(&self, unit: u32, name: SymId) -> Target {
        self.target(unit, name)
    }

    fn outside(&self, name: &Text) -> Option<&Outside> {
        self.outside(name)
    }
}
