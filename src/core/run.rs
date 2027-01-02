//! Runs a function with inputs that aren't known yet. Where the program can go on in two ways, this goes both.
//! Whatever it can't do ends the path with a reason, and then nothing is said to be fine.

use super::ask::{Checks, Seen};
use super::form::*;
use super::loops::Loops;
use super::memory::{About, Atom, Base, Choice, Memory, NEVER_SET, Obj, Object, Piece, Rest, Source, Value, Way, junk};
use super::program::{Fun, Glob, Target, lets_others_write};
use super::rules::Test;
use super::terms::{FloatOp, Op, Range, Term, Terms, mask};
use super::view::{Body, Eyes, Here, View};
use super::words::Needs;
use super::work::{self, TOO_LONG};
use super::look::{Does, Outside};
use rustc_hash::{FxHashMap, FxHashSet};
use std::rc::Rc;

#[derive(Debug)]
pub enum Stop {
    /// More than one thing is possible, and none of them has happened yet.
    Fork(Vec<Choice>),
    /// What's known by now can't all be true, so nothing ever gets here.
    Impossible,
    /// Whoever begins with something real never gets here: it takes a value of a type that has none, or an address that the function relies on is null.
    /// Or there's nothing more to find out.
    Over,
    /// The program crashes here.
    Crash,
    /// It does something that its language doesn't define, for sure.
    Undefined(Text),
    GiveUp(Text),
}

pub type Res<T> = Result<T, Stop>;

pub fn give_up<T>(why: &str) -> Res<T> {
    Err(Stop::GiveUp(why.into()))
}

/// Inputs with values that are supposed to show something.
#[derive(Default)]
pub struct Example {
    pub values: FxHashMap<u32, u128>,
    pub picked: FxHashMap<Source, u32>,
    /// For everything without a value: just try something, a different one for each number.
    pub guess: Option<u64>,
    /// Inputs of the same type that can have the same address have it, as far as they're looked at.
    pub is_same: bool,
    /// The program has only just begun, and nobody else has done anything: globals have in them what they begin with.
    pub is_first: bool,
    /// All starts were over long ago, and nobody knows what has become of what they've written. That's for when one of them can't be followed.
    pub starts_are_over: bool,
    pub same: FxHashMap<Source, Source>,
    /// What was really looked at.
    pub used: FxHashMap<(Source, u32), u128>,
    pub used_picks: FxHashMap<Source, u32>,
}

/// What to do instead of going through everything step by step.
#[derive(Clone, Default)]
pub struct Plan {
    /// Loops that go around too often. What changes in them becomes anything that fits.
    pub loops: FxHashSet<(Fun, BlockId)>,
    /// Functions that aren't looked into: their answer can be anything.
    pub skipped: FxHashSet<Fun>,
    /// Those that were skipped once, and then nobody knew any more what gets called: a closure that changes what it has with it, in a loop.
    pub needed: FxHashSet<Fun>,
    /// Functions of which only their own lines are used.
    pub by_lines: FxHashSet<Fun>,
}

/// Why it has to start again, with another plan.
#[derive(Debug, Clone, Copy)]
pub enum Again {
    Loop(Fun, BlockId),
    Skip(Fun),
    ByLines(Fun),
}

pub struct Machine<'a> {
    /// The program, and what this machine has fetched. There's no other way to it from here, see `view`.
    pub eyes: Eyes<'a>,
    pub terms: Terms,
    pub sources: Vec<About>,
    pub known_sources: FxHashMap<(Option<Source>, Way), Source>,
    /// What others may have put somewhere, and what was there before.
    pub instead_of: FxHashMap<Source, Source>,
    /// The numbers that inputs are made of. Part 0 is the number itself, 1 the length of a list, and 2 its room.
    pub leaves: FxHashMap<(Source, u32), Term>,
    /// Numbers that nobody knows: the how manieth it is on its path, how wide, and whether it was ever set.
    pub loose: FxHashMap<(u32, u8, Option<(u128, u128)>), Term>,
    /// Of those, the ones that nobody knows anything about, not even their type, and as what somebody has looked at them first.
    pub untyped: FxHashMap<Term, Option<Kind>>,
    /// What each function gives back, as far as somebody has called it.
    gives: FxHashMap<Fun, Option<Kind>>,
    /// What somebody needs who looks into these: C's `environ` has the environment in it.
    pub needing: FxHashMap<Obj, Needs>,
    /// The variables that say how long something is.
    pub lengths: Vec<Term>,
    /// And the bytes of texts.
    pub letters: Vec<Term>,
    pub globals: Vec<Object>,
    /// By the global and who has named it. That only makes a difference if it leads to functions with limits.
    pub by_global: FxHashMap<(Glob, Option<(Fun, u32)>), Obj>,
    /// Those that are the same as another one, only named elsewhere.
    pub same: FxHashMap<Obj, Obj>,
    pub bases: Vec<Base>,
    /// The variables that stand for the address of a function, for whoever calculates with that.
    pub code_bases: Vec<(u32, u32)>,
    pub codes: Vec<Code>,
    by_code: FxHashMap<(Text, Option<(Fun, u32)>), u32>,
    /// Who works with a constant right now. None: it lies in a global.
    pub naming: Option<(Fun, u32)>,
    pub loops: FxHashMap<Fun, Rc<Loops>>,
    /// Where it goes on after a crash, and whether that matters.
    pub mattering: FxHashMap<(Fun, BlockId), bool>,
    pub example: Option<Example>,
    /// See `Unit::shows_unset`.
    pub shows_unset: bool,
    /// The globals that a run from the beginning works with, and one more that it has come across.
    pub firsts: Vec<Glob>,
    pub missing: Option<Glob>,
    /// An example got into a start, and couldn't go on in there.
    pub lost_in_start: bool,
    /// The globals that a path knows until somebody changes them. All others are shared.
    pub staying: Vec<Glob>,
    pub plan: Plan,
    pub again: Option<Again>,
    pub explains: bool,
    pub steps: usize,
    /// Trying out what stays true in a loop also takes time, the more the more is known.
    pub steps_for_guesses: usize,
    pub most_steps: usize,
    /// How many steps were taken in each library function that the project calls.
    spent: FxHashMap<Fun, usize>,
    /// Somebody called an address that nobody knows.
    pub has_lost_call: bool,
    /// How often each loop has gone around on the way where it did so most, also in this try.
    pub turned: FxHashMap<(Fun, BlockId), u32>,
    /// What may be undefined: the path, what would have to be true for it, and why.
    pub undefined: Vec<(Memory, Term, Text)>,
    /// Functions in which some try has come to something that may be undefined, and what that was.
    doubtful: FxHashMap<Fun, Text>,
    pub checks: Checks,
}

/// The address of a function, as a value.
#[derive(Clone)]
pub struct Code {
    pub target: Target,
    pub name: Text,
    /// The function of the project that has named it, and in which line. Whoever does that answers for all calls that come of it.
    /// None: it comes out of a global.
    pub named: Option<(Fun, u32)>,
}

#[derive(Clone)]
pub struct Frame {
    pub fun: Fun,
    pub body: Body,
    pub registers: Rc<Vec<Value>>,
    pub block: BlockId,
    pub step: usize,
    /// The place of the step that it's at.
    pub place: Place,
    /// The value that it was called through, if its name didn't stand in the call.
    pub through: Option<u32>,
    /// Where the answer goes, and where it goes on after a crash: both in the function above.
    to: Option<Reg>,
    if_crash: Option<Jump>,
    /// They're gone when the function ends.
    pub rooms: Vec<Obj>,
    /// How often each loop has begun again.
    pub rounds: Rc<FxHashMap<BlockId, u32>>,
}

#[derive(Clone)]
pub struct Path {
    pub memory: Memory,
    pub frames: Vec<Frame>,
    /// The starts that are sure to be over here.
    started: Rc<Vec<Fun>>,
    /// It stands before a loop that has to be looked at as a whole.
    at_loop: bool,
    /// What the function gave that was called on the side.
    pub given: Option<Value>,
}

impl Path {
    pub fn new(memory: Memory) -> Self {
        Path { memory, frames: vec![], started: Rc::default(), at_loop: false, given: None }
    }

    /// About how many bytes it takes that no other path has as well, once each of them has gone on for a bit.
    fn room(&self) -> usize {
        let registers: usize = self.frames.iter().map(|one| one.registers.len()).sum();
        registers * size_of::<Value>() + self.memory.facts.size() * size_of::<(Term, Range)>() + self.memory.count() * size_of::<usize>()
    }

    /// The same place, with another memory.
    pub fn with(&self, memory: Memory) -> Self {
        Path { memory, ..self.clone() }
    }
}

/// How far to follow a path.
#[derive(Clone, Copy)]
pub enum Until<'r> {
    End,
    /// Once around this loop: how many functions deep it is, its first block, and all of its blocks. Somebody further out may still wait for `given`.
    Round { depth: usize, first: BlockId, inside: &'r FxHashSet<BlockId>, given: Option<usize> },
    /// Until the function that's so many functions deep has given its answer.
    Given(usize),
}

impl Until<'_> {
    /// How deep the function is whose answer somebody waits for, also from inside of a loop.
    pub fn given(self) -> Option<usize> {
        match self {
            Until::End => None,
            Until::Round { given, .. } => given,
            Until::Given(depth) => Some(depth),
        }
    }
}

/// Where it leads to call a function on the side.
pub enum Outcome {
    /// Its answer is in `Path::given`, and everything else is as it would be afterwards.
    Gives(Path),
    Crashes,
    /// From somewhere on nobody knows what it does. Among the others there may be one that goes on as if all were well, or none.
    Anything(Text),
}

pub enum Next {
    Goes,
    /// There's nothing more to do here.
    Ends,
}

const MOST_SAME: usize = 100;
pub const MOST_STEPS: usize = 20_000;
const MOST_FRAMES: usize = 400;
/// How many bytes all paths together may take that still wait for their turn. In a big function with a choice in each line, that's a copy of all registers for each.
const MOST_WAITING: usize = 64 << 20;

impl<'a> Machine<'a> {
    pub fn new(view: &'a View<'a>, checks: Checks) -> Self {
        Machine {
            eyes: Eyes::new(view),
            shows_unset: view.shows_unset(),
            terms: Terms::new(),
            sources: vec![],
            known_sources: FxHashMap::default(),
            instead_of: FxHashMap::default(),
            leaves: FxHashMap::default(),
            loose: FxHashMap::default(),
            untyped: FxHashMap::default(),
            needing: FxHashMap::default(),
            gives: FxHashMap::default(),
            lengths: vec![],
            letters: vec![],
            globals: vec![],
            by_global: FxHashMap::default(),
            same: FxHashMap::default(),
            bases: vec![],
            code_bases: vec![],
            codes: vec![],
            by_code: FxHashMap::default(),
            naming: None,
            loops: FxHashMap::default(),
            mattering: FxHashMap::default(),
            example: None,
            firsts: vec![],
            missing: None,
            lost_in_start: false,
            staying: vec![],
            plan: Plan::default(),
            again: None,
            explains: std::env::var_os("HOLDS_WHY").is_some(),
            steps: 0,
            steps_for_guesses: 0,
            most_steps: MOST_STEPS,
            spent: FxHashMap::default(),
            has_lost_call: false,
            turned: FxHashMap::default(),
            undefined: vec![],
            doubtful: FxHashMap::default(),
            checks,
        }
    }

    /// Before each try.
    pub fn begin_again(&mut self) {
        self.again = None;
        self.spent.clear();
        self.turned.clear();
        self.undefined.clear();
        (self.steps, self.steps_for_guesses, self.has_lost_call) = (0, 0, false);
    }

    /// The number of a function that a value can be.
    pub fn code(&mut self, target: Target, name: Text) -> u32 {
        let named = self.naming;
        let known = self.by_code.get(&(name.clone(), named)).copied();
        // Two units may have different functions with the same private name
        if let Some(at) = known.filter(|&at| self.codes[at as usize].target == target) {
            return at;
        }
        self.codes.push(Code { target, name: name.clone(), named });
        self.by_code.insert((name, named), self.codes.len() as u32 - 1);
        self.codes.len() as u32 - 1
    }

    /// The path at the beginning of a function, with inputs that can be anything.
    pub fn begin(&mut self, fun: Fun, memory: &mut Memory) -> Res<Vec<Value>> {
        let function = self.eyes.function(fun);
        let inputs = function.inputs.as_ref().map_err(|why| Stop::GiveUp(why.clone()))?;
        let mut args: Vec<Option<Value>> = vec![None; function.params.len()];
        for (at, input) in inputs.iter().enumerate() {
            let source = self.source(fun.0, input.ty, None, Way::Input(at as u32));
            let size = function.here.size_of(input.ty);
            let size_term = self.terms.number(size as u128, 64);
            let mut object = Object::new(size_term, 16, Rest::Unset);
            if size > 0 {
                object.pieces.push(Piece { at: 0, size, val: Atom::Later(source) });
            }
            let obj = memory.add(object);
            let zero = self.terms.number(0, 64);
            for part in &input.parts {
                match *part {
                    Part::Address(to) => args[to as usize] = Some(Value::One(Atom::Ptr(obj, zero))),
                    Part::Loaded(to, at) => {
                        let from = self.further(memory, Atom::Ptr(obj, zero), at)?;
                        args[to as usize] = Some(self.load(memory, from, &function.params[to as usize].1, false)?);
                    }
                }
            }
        }
        // What's left is where the answer goes
        let size = function.answer.map_or(0, |one| function.here.size_of(one));
        for (at, arg) in args.iter_mut().enumerate().filter(|one| one.1.is_none()) {
            if function.params[at].1 != Kind::Address || size == 0 {
                return give_up("gets something that its text doesn't show");
            }
            let size = self.terms.number(size as u128, 64);
            let obj = memory.add(Object::new(size, 16, Rest::Unset));
            *arg = Some(Value::One(Atom::Ptr(obj, self.terms.number(0, 64))));
        }
        Ok(args.into_iter().flatten().collect())
    }

    /// All ways that a function can begin: its inputs may split already.
    pub fn begin_all(&mut self, fun: Fun, memory: Memory) -> Result<Vec<(Memory, Vec<Value>)>, Text> {
        let mut found = vec![];
        let mut todo = vec![memory];
        while let Some(memory) = todo.pop() {
            let mut after = memory.clone();
            match self.begin(fun, &mut after) {
                Ok(args) => found.push((after, args)),
                Err(Stop::Fork(_)) if self.example.is_some() => return Err("depends on something that isn't an input".into()),
                Err(Stop::Fork(choices)) => {
                    let memory = memory.again(&after);
                    todo.extend(choices.iter().rev().filter_map(|choice| self.chosen(&memory, choice)));
                }
                Err(Stop::GiveUp(why) | Stop::Undefined(why)) => return Err(why),
                Err(Stop::Impossible | Stop::Over | Stop::Crash) => {}
            }
            if found.len() + todo.len() > 200 {
                return Err("has inputs that can be too many things".into());
            }
        }
        Ok(found)
    }

    pub fn enter(&mut self, path: &mut Path, fun: Fun, args: Vec<Value>, to: Option<Reg>, if_crash: Option<Jump>) -> Res<()> {
        let function = self.eyes.function(fun);
        if path.frames.len() >= MOST_FRAMES || args.len() != function.params.len() || function.blocks.is_empty() {
            return give_up("calls something in an odd way");
        }
        let mut registers = vec![Value::One(Atom::Junk); function.registers as usize];
        for ((reg, _), arg) in std::iter::zip(&function.params, args) {
            registers[reg.at()] = arg;
        }
        let place = function.place;
        path.frames.push(Frame { fun, body: function, registers: registers.into(), block: BlockId::new(0), step: 0, place, through: None, to, if_crash, rooms: vec![], rounds: Rc::default() });
        Ok(())
    }

    fn chosen(&mut self, memory: &Memory, choice: &Choice) -> Option<Memory> {
        let mut memory = memory.clone();
        match choice {
            Choice::Is(one) => self.know(&mut memory, *one).ok()?,
            Choice::Pick(source, case) => _ = Rc::make_mut(&mut memory.picked).insert(*source, *case),
        }
        Some(memory)
    }

    /// Goes all ways from here to their ends.
    pub fn explore(&mut self, start: Path) {
        if let Some(why) = start.memory.doubt.clone() {
            self.nothing_is_sure(&start, &why);
        }
        let mut todo = vec![start];
        while let Some(path) = todo.pop() {
            self.follow(path, &mut todo, Until::End, &mut vec![]);
            if self.again.is_some() || self.checks.is_done {
                return;
            }
        }
    }

    /// Only looks around: nothing that happens there counts. But whoever does that gets told what it was.
    pub fn quietly<T>(&mut self, look: impl FnOnce(&mut Self) -> T) -> (T, Seen) {
        let before = self.checks.quiet.replace(Seen::default());
        let found = look(self);
        (found, std::mem::replace(&mut self.checks.quiet, before).unwrap_or_default())
    }

    /// Calls a function on the side, for its answer, and tells how each of its ways ends.
    pub fn aside(&mut self, path: &Path, fun: Fun, args: Vec<Value>) -> Res<Vec<Outcome>> {
        let mut start = path.clone();
        self.enter(&mut start, fun, args, None, None)?;
        let depth = start.frames.len();
        let (arrived, seen) = self.quietly(|one| {
            let (mut arrived, mut todo) = (vec![], vec![start]);
            while let Some(path) = todo.pop() {
                one.follow(path, &mut todo, Until::Given(depth), &mut arrived);
                if one.again.is_some() {
                    break;
                }
            }
            arrived
        });
        if self.again.is_some() || work::is_out() {
            return give_up(if work::is_out() { TOO_LONG } else { "has to be tried in another way" });
        }
        if let Some(why) = seen.lost {
            return Err(Stop::GiveUp(why));
        }
        let others = seen.has_crashed.then_some(Outcome::Crashes).into_iter().chain(seen.doubt.map(Outcome::Anything));
        Ok(arrived.into_iter().map(Outcome::Gives).chain(others).collect())
    }

    /// Follows one path until it ends or splits. If it only goes up to somewhere, the paths that got there arrive in `arrived`.
    pub fn follow(&mut self, mut path: Path, todo: &mut Vec<Path>, until: Until, arrived: &mut Vec<Path>) {
        loop {
            self.steps += 1;
            work::spend(5);
            if self.steps % 16 == 0
                && let Some(fun) = self.library_function(&path)
            {
                *self.spent.entry(fun).or_insert(0) += 1;
            }
            if work::is_out() || self.steps + self.steps_for_guesses > self.most_steps {
                self.too_much(&path);
                return self.ended(&path, Some(TOO_LONG.into()));
            }
            let (before, was_sure) = (path.memory.clone(), path.memory.doubt.is_none());
            let done = if path.at_loop { self.at_loop(&mut path, todo, until, arrived) } else { self.step(&mut path, until) };
            if matches!(done, Err(Stop::Fork(_))) {
                // It all happens again, and has to find everything as it was. Otherwise, something that has a new name by now would share it with the
                // next one that gets a name, and two things that have nothing to do with each other would be the same. Only what may have gone wrong in it stays:
                // `h[at] = 0` splits into the places in `h`, and none of these ways is one past the end
                let doubt = path.memory.doubt.take();
                path.memory = before.clone().again(&path.memory);
                path.memory.doubt = path.memory.doubt.take().or(doubt);
            }
            if was_sure && let Some(why) = path.memory.doubt.clone() {
                if self.explains && !matches!(done, Err(Stop::Fork(_))) {
                    self.explain(&path, &why);
                }
                self.remember(&path, &why);
                self.nothing_is_sure(&path, &why);
            }
            if !self.undefined.is_empty() {
                self.may_be_undefined();
            }
            let done = match done {
                Err(Stop::Crash) => self.crash(&mut path, until),
                other => other,
            };
            match done {
                Ok(Next::Goes) => {
                    if until.given().is_some_and(|depth| path.frames.len() < depth) {
                        return arrived.push(path);
                    }
                    if path.frames.last().is_none_or(|one| one.step > 0) {
                        continue;
                    }
                    if !path.at_loop && is_over(&path, until) {
                        return arrived.push(path);
                    }
                    path.at_loop = !path.at_loop && self.is_head(&path);
                }
                Ok(Next::Ends) | Err(Stop::Over) => return,
                Err(Stop::Impossible) => {
                    debug_assert!(path.memory.doubt.is_some() || !self.is_possible(&before), "{:?} ends a path that's possible", self.next_step(&path));
                    return;
                }
                Err(Stop::Crash) => return self.ended(&path, None),
                Err(Stop::Undefined(why)) => {
                    self.remember(&path, &why);
                    self.is_undefined(&path, &why);
                    return self.gave_up(&path, why);
                }
                Err(Stop::GiveUp(why)) => return self.gave_up(&path, why),
                Err(Stop::Fork(_)) if self.example.is_some() => return self.ended(&path, Some("depends on something that isn't an input".into())),
                Err(Stop::Fork(choices)) => {
                    work::spend(choices.len() * (4 + 2 * path.frames.len() + path.memory.count() / 16));
                    if todo.len() * path.room() > MOST_WAITING {
                        self.too_much(&path);
                        return self.ended(&path, Some(TOO_LONG.into()));
                    }
                    let count = todo.len();
                    for choice in choices.iter().rev() {
                        if let Some(memory) = self.chosen(&path.memory, choice) {
                            todo.push(Path { memory, ..path.clone() });
                        }
                    }
                    debug_assert!(todo.len() > count || !self.is_possible(&before), "{:?} leaves no way to go", self.next_step(&path));
                    return;
                }
            }
        }
    }

    pub fn set_at_loop(&mut self, path: &mut Path) {
        path.at_loop = self.is_head(path);
    }

    pub fn not_at_loop(path: &mut Path) {
        path.at_loop = false;
    }

    fn next_step(&self, path: &Path) -> Option<What> {
        let frame = path.frames.last()?;
        frame.body.blocks[frame.block.at()].steps.get(frame.step).map(|one| one.what.clone())
    }

    fn explain(&self, path: &Path, why: &str) {
        eprintln!("  gave up: {why}");
        for frame in path.frames.iter().rev().take(12) {
            let name = self.eyes.view.explained(frame.body.name());
            let step = frame.body.blocks[frame.block.at()].steps.get(frame.step);
            eprintln!("    in {name} at {}:{}: {:?}", frame.body.here.file(frame.place), frame.place.line, step.map(|one| &one.what));
        }
    }

    /// If one of the functions on the way here isn't looked into the next time, that doesn't make it any better.
    fn remember(&mut self, path: &Path, why: &Text) {
        for frame in path.frames.iter().skip(1).filter(|_| self.example.is_none()) {
            self.doubtful.entry(frame.fun).or_insert_with(|| why.clone());
        }
    }

    /// It's in a fetched body, and `outside` has already said what that needs. What it calls itself only gives values that nobody knows.
    fn is_said(&self, path: &Path) -> bool {
        path.frames.iter().rev().take_while(|one| self.eyes.is_fetched(one.fun.into())).any(|one| self.eyes.view.outside(one.body.name()).is_some())
    }

    /// A list may say that it needs something which its own body doesn't show. Then getting here is all that there's to see of that, and it may be the end of this path.
    fn ends_by_list(&mut self, path: &Path, fun: Fun) -> bool {
        let (hidden, is_unsure) = self.eyes.hidden(fun);
        self.checks.has_unseen |= is_unsure;
        !self.is_said(path) && self.uses(path, hidden)
    }

    /// This one isn't looked into. What another try has seen in it can happen here too.
    fn is_doubtful(&self, path: &mut Path, fun: Fun) {
        if let Some(why) = self.doubtful.get(&fun).filter(|_| !self.eyes.view.is_safe()) {
            path.memory.doubt(why);
        }
    }

    /// It didn't work in here. Maybe it does if the library's function that led here isn't looked into.
    fn gave_up(&mut self, path: &Path, why: Text) {
        if self.explains {
            self.explain(path, &why);
        }
        if self.example.is_none() && self.again.is_none() {
            self.again = self.library_function(path).map(Again::Skip);
        }
        self.ended(path, Some(why));
    }

    /// The outermost function on the way here that isn't the project's own.
    fn library_function(&self, path: &Path) -> Option<Fun> {
        path.frames.iter().skip(1).find(|one| !one.body.is_ours && !self.plan.skipped.contains(&one.fun)).map(|one| one.fun)
    }

    fn too_much(&mut self, path: &Path) {
        if self.example.is_some() || self.again.is_some() {
            return;
        }
        // Most often it's a loop
        let busy = path.frames.iter().find_map(|frame| {
            let most = frame.rounds.iter().filter(|one| *one.1 > 2 && !self.plan.loops.contains(&(frame.fun, *one.0))).max_by_key(|one| (*one.1, *one.0))?;
            Some((frame.fun, *most.0))
        });
        // Maybe the other ways have done that, and this one is only the next
        let busy = busy.or_else(|| self.turned.iter().filter(|one| *one.1 > 8 && !self.plan.loops.contains(one.0)).max_by_key(|one| (*one.1, *one.0)).map(|one| *one.0));
        if let Some((fun, block)) = busy {
            self.again = Some(Again::Loop(fun, block));
            return;
        }
        if let Some((&fun, &steps)) = self.spent.iter().filter(|one| !self.plan.needed.contains(one.0)).max_by_key(|one| (*one.1, *one.0))
            && steps > self.steps / 64
        {
            self.again = Some(Again::Skip(fun));
            return;
        }
        // or a function of the project that says what it gives
        self.again = path.frames.iter().skip(1).map(|one| one.fun).find(|one| !self.plan.by_lines.contains(one)).map(Again::ByLines);
    }

    // --- one step

    fn step(&mut self, path: &mut Path, until: Until) -> Res<Next> {
        let frame = path.frames.last_mut().unwrap();
        let body = frame.body.clone();
        let block = &body.blocks[frame.block.at()];
        let Some(step) = block.steps.get(frame.step) else { return self.end_of_block(path, &block.end, until) };
        frame.place = step.place;
        if let What::Call { to, kind, who, args, if_crash } = &step.what {
            let mut values = Vec::with_capacity(args.len());
            for (val, _) in args {
                values.push(self.val(path, val)?);
            }
            return self.call(path, *to, kind, who, (values, args), if_crash.as_ref());
        }
        self.plain_step(path, &step.what)?;
        path.frames.last_mut().unwrap().step += 1;
        Ok(Next::Goes)
    }

    fn set(&mut self, path: &mut Path, to: Reg, value: Value) {
        let frame = path.frames.last_mut().unwrap();
        Rc::make_mut(&mut frame.registers)[to.at()] = value;
    }

    fn val(&mut self, path: &mut Path, val: &Val) -> Res<Value> {
        let frame = path.frames.last().unwrap();
        Ok(match val {
            Val::Reg(at) => frame.registers[at.at()].clone(),
            Val::Unknown(kind, _) => self.any_value(&mut path.memory, kind),
            Val::Many(all) => {
                let mut found = vec![];
                for one in all.iter() {
                    found.push(self.val(path, one)?);
                }
                Value::Many(found.into())
            }
            other @ (Val::Num(..) | Val::Float(..) | Val::Sym(..) | Val::Undefined(_)) => {
                let unit = frame.fun.0;
                if matches!(other, Val::Sym(..) | Val::Many(_)) {
                    self.naming = self.owned(path).map(|one| (one.fun, one.place.line));
                }
                let value = self.constant(unit, other);
                self.naming = None;
                value
            }
        })
    }

    fn atom_of(&mut self, path: &mut Path, val: &Val) -> Res<Atom> {
        match self.val(path, val)? {
            Value::One(one) => Ok(one),
            Value::Many(_) => give_up("works with several values at once"),
        }
    }

    /// As a number, if it was ever set.
    fn number(&mut self, memory: &mut Memory, one: Atom) -> Res<Option<Term>> {
        if let Some(null) = self.null(memory, one)? {
            return Ok(Some(null));
        }
        Ok(match one {
            Atom::Num(one) => Some(one),
            Atom::Ptr(obj, at) => {
                let base = self.base(memory, obj)?;
                Some(self.terms.plus(base, at))
            }
            Atom::Junk => None,
            // Where a function lies isn't what anything should depend on. But whoever has the number can still turn it back and call that, see `codes_in`
            Atom::Code(_) | Atom::Handed(_) | Atom::Later(_) => {
                let any = self.anything(memory, 64);
                match (one, self.terms.node(any).op) {
                    (Atom::Code(at), Op::Var(var)) => if !self.code_bases.contains(&(var, at)) {
                        self.code_bases.push((var, at));
                    },
                    _ => self.lose_one(memory, one)?,
                }
                let zero = self.terms.is(any, 0);
                let is_real = self.terms.not(zero);
                self.know(memory, is_real)?;
                Some(any)
            }
        })
    }

    /// The same, for something that depends on it.
    fn number_set(&mut self, memory: &mut Memory, one: Atom) -> Res<Term> {
        match self.number(memory, one)?.filter(|one| self.terms.is_set(*one)) {
            Some(one) => Ok(one),
            None => give_up(NEVER_SET),
        }
    }

    /// One bit that something depends on.
    fn bit(&mut self, path: &mut Path, val: &Val) -> Res<Term> {
        let atom = self.atom_of(path, val)?;
        let one = self.number_set(&mut path.memory, atom)?;
        Ok(self.terms.is(one, 1))
    }

    fn size(&mut self, path: &mut Path, val: &Val) -> Res<Term> {
        let atom = self.atom_of(path, val)?;
        let one = self.number_set(&mut path.memory, atom)?;
        Ok(self.terms.resize(one, 64, false))
    }

    fn plain_step(&mut self, path: &mut Path, what: &What) -> Res<()> {
        match what {
            What::Math { to, op, bits, a, b, big } => {
                let (a, b) = (self.atom_of(path, a)?, self.atom_of(path, b)?);
                let result = self.math(&mut path.memory, *op, *bits, a, b, *big)?;
                self.set(path, *to, Value::One(result));
            }
            What::Compare { to, op, bits, a, b } => {
                let is_same = matches!((a, b), (Val::Reg(a), Val::Reg(b)) if a == b);
                let (a, b) = (self.atom_of(path, a)?, self.atom_of(path, b)?);
                if path.frames.len() == 1 {
                    self.asks(&mut path.memory, a, b);
                }
                let result = match (op, a) {
                    // The same function can have two addresses, but not one and the same value
                    (Compare::Equal | Compare::Differs, Atom::Code(_)) if is_same => Atom::Num(self.terms.boolean(*op == Compare::Equal)),
                    _ => self.compare(&mut path.memory, *op, *bits, a, b)?,
                };
                self.set(path, *to, Value::One(result));
            }
            What::FloatMath { to, op, bits, a, b } => {
                let (a, b) = (self.atom_of(path, a)?, self.atom_of(path, b)?);
                let (Some(a), Some(b)) = (self.number(&mut path.memory, a)?, self.number(&mut path.memory, b)?) else {
                    self.set(path, *to, Value::One(Atom::Junk));
                    return Ok(());
                };
                let sign = self.terms.number(1 << (bits - 1), *bits);
                let mut two = |op| self.terms.float(op, *bits, &[a, b]);
                let result = match op {
                    FloatMath::Add => two(FloatOp::Add),
                    FloatMath::Sub => two(FloatOp::Sub),
                    FloatMath::Mul => two(FloatOp::Mul),
                    FloatMath::Div => two(FloatOp::Div),
                    FloatMath::Rem => two(FloatOp::Rem),
                    FloatMath::Negate => self.terms.make(Op::Xor, *bits, &[a, sign]),
                    FloatMath::Absolute => {
                        let rest = self.terms.number(mask(bits - 1), *bits);
                        self.terms.make(Op::And, *bits, &[a, rest])
                    }
                    FloatMath::Sqrt => self.terms.float(FloatOp::Sqrt, *bits, &[a]),
                    FloatMath::Floor => self.terms.float(FloatOp::Floor, *bits, &[a]),
                    FloatMath::Ceil => self.terms.float(FloatOp::Ceil, *bits, &[a]),
                    FloatMath::Trunc => self.terms.float(FloatOp::Trunc, *bits, &[a]),
                    FloatMath::Round => self.terms.float(FloatOp::Round, *bits, &[a]),
                    FloatMath::RoundEven => self.terms.float(FloatOp::RoundEven, *bits, &[a]),
                };
                self.set(path, *to, Value::One(Atom::Num(result)));
            }
            What::FloatCompare { to, op, a, b, or_nan, .. } => {
                let (a, b) = (self.atom_of(path, a)?, self.atom_of(path, b)?);
                let (Some(a), Some(b)) = (self.number(&mut path.memory, a)?, self.number(&mut path.memory, b)?) else {
                    self.set(path, *to, Value::One(Atom::Junk));
                    return Ok(());
                };
                let mut two = |op, a, b| self.terms.make(Op::Float(op), 1, &[a, b]);
                let mut result = match op {
                    FloatCompare::Equal => two(FloatOp::Eq, a, b),
                    FloatCompare::Less => two(FloatOp::Less, a, b),
                    FloatCompare::AtMost => two(FloatOp::LessOrEq, a, b),
                    FloatCompare::Ordered => self.ordered(a, b),
                };
                if *or_nan {
                    let ordered = self.ordered(a, b);
                    let has_nan = self.terms.not(ordered);
                    result = self.terms.or(result, has_nan);
                }
                self.set(path, *to, Value::One(Atom::Num(result)));
            }
            What::Turn { to, how, from, into, a } => {
                if *how == Turn::Same && from.size() != into.size() {
                    return give_up("takes something for a value of another size");
                }
                if matches!(how, Turn::GetsOut | Turn::GetsRead) {
                    let value = self.val(path, a)?;
                    let mut pieces: Vec<Piece> = pieces_of(std::slice::from_ref(&value));
                    if *how == Turn::GetsOut {
                        self.hold(&mut path.memory, &pieces)?;
                    } else {
                        // Somebody only reads there, but anywhere. So it's about what stands there, and not about the address
                        if let &[Piece { val: Atom::Later(source), .. }] = &pieces[..] {
                            pieces = self.open(&mut path.memory, source)?.to_vec();
                        }
                        for obj in pieces.iter().flat_map(|one| self.objects_in(one.val)).collect::<Vec<_>>() {
                            self.takes_any(&mut path.memory, obj, (0, u64::MAX), false)?;
                        }
                    }
                    self.set(path, *to, value);
                    return Ok(());
                }
                let a = self.atom_of(path, a)?;
                let result = self.turn(&mut path.memory, *how, into, a)?;
                self.set(path, *to, Value::One(result));
            }
            What::Choose { to, when, yes, no, .. } => {
                let (yes, no) = (self.val(path, yes)?, self.val(path, no)?);
                let value = if yes == no {
                    yes
                } else {
                    let when = self.bit(path, when)?;
                    match path.memory.facts.decide(&mut self.terms, when) {
                        Some(said) => if said { yes } else { no },
                        None => match self.mixed(when, &yes, &no) {
                            Some(mixed) => mixed,
                            None => if self.ask(&path.memory, when)? { yes } else { no },
                        },
                    }
                };
                self.set(path, *to, value);
            }
            What::Pick { to, from, at } => {
                let mut value = self.val(path, from)?;
                for &at in at {
                    value = match &value {
                        Value::Many(all) if (at as usize) < all.len() => all[at as usize].clone(),
                        // any other: ends as unknown
                        _ => return give_up("takes a part of something odd"),
                    };
                }
                self.set(path, *to, value);
            }
            What::Put { to, into, at, val } => {
                let (into, val) = (self.val(path, into)?, self.val(path, val)?);
                let Some(value) = with(&into, at, val) else { return give_up("changes a part of something odd") };
                self.set(path, *to, value);
            }
            What::Room { to, size, align, is_local, is_zero } => {
                let size = self.size(path, size)?;
                let rest = if *is_zero { Rest::Zero } else { Rest::Unset };
                let obj = path.memory.add(if *is_local { Object::new(size, *align, rest) } else { Object::asked(size, *align, rest) });
                if *is_local {
                    path.frames.last_mut().unwrap().rooms.push(obj);
                }
                let at = self.terms.number(0, 64);
                self.set(path, *to, Value::One(Atom::Ptr(obj, at)));
            }
            What::Free { at } => {
                let at = self.atom_of(path, at)?;
                self.free(&mut path.memory, at)?;
            }
            What::Move { to, from, plus, by, within: _ } => {
                let from = self.atom_of(path, from)?;
                let mut far = self.terms.number(*plus as u128, 64);
                for (number, scale) in by {
                    let atom = self.atom_of(path, number)?;
                    let Some(number) = self.number(&mut path.memory, atom)? else {
                        self.lose_one(&mut path.memory, from)?;
                        self.set(path, *to, Value::One(Atom::Junk));
                        return Ok(());
                    };
                    let scale = self.terms.number(*scale as u128, 64);
                    let more = self.terms.make(Op::Mul, 64, &[number, scale]);
                    far = self.terms.plus(more, far);
                }
                let at = self.further_by(&mut path.memory, from, far)?;
                self.set(path, *to, Value::One(at));
            }
            What::Load { to, kind, at, null_crashes, is_head: _ } => {
                let at = self.atom_of(path, at)?;
                self.looks_into(path, at)?;
                let value = self.load(&mut path.memory, at, kind, *null_crashes)?;
                self.set(path, *to, value);
            }
            What::Store { kind, val, at, null_crashes, is_head: _ } => {
                let (at, value) = (self.atom_of(path, at)?, self.val(path, val)?);
                self.looks_into(path, at)?;
                self.store(&mut path.memory, at, kind, &value, *null_crashes)?;
            }
            What::Copy { to, from, size, is_apart } => {
                let (to, from, size) = (self.atom_of(path, to)?, self.atom_of(path, from)?, self.size(path, size)?);
                self.looks_into(path, to)?;
                self.looks_into(path, from)?;
                self.copy(&mut path.memory, to, from, size, *is_apart)?;
            }
            What::Fill { at, byte, size } => {
                let (at, byte, size) = (self.atom_of(path, at)?, self.atom_of(path, byte)?, self.size(path, size)?);
                self.fill(&mut path.memory, at, byte, size)?;
            }
            What::Unknown { to, kind, why, is_harmless } => {
                if !is_harmless {
                    return Err(Stop::GiveUp(why.clone()));
                }
                // In an example, the others may as well do nothing. That's a real run, too
                if self.example.is_none() || to.is_some() {
                    self.others_change(&mut path.memory, None)?;
                }
                let value = self.any_value(&mut path.memory, kind);
                if let Some(to) = to {
                    self.set(path, *to, value);
                }
            }
            What::Assume { is_so: Val::Unknown(_, why) } => path.memory.doubt(why),
            What::Assume { is_so } => {
                let is_so = self.bit(path, is_so)?;
                self.need(&mut path.memory, is_so, "is told something that may not be true")?;
            }
            What::Call { .. } => {}
        }
        Ok(())
    }

    fn ordered(&mut self, a: Term, b: Term) -> Term {
        let (a, b) = (self.terms.make(Op::Float(FloatOp::Eq), 1, &[a, a]), self.terms.make(Op::Float(FloatOp::Eq), 1, &[b, b]));
        self.terms.and(a, b)
    }

    /// One value for both ways, if they're numbers.
    fn mixed(&mut self, when: Term, yes: &Value, no: &Value) -> Option<Value> {
        match (yes, no) {
            (Value::One(Atom::Num(yes)), Value::One(Atom::Num(no))) if self.terms.width(*yes) == self.terms.width(*no) && self.terms.is_set(*yes) == self.terms.is_set(*no) => {
                Some(Value::One(Atom::Num(self.terms.make(Op::If, self.terms.width(*yes), &[when, *yes, *no]))))
            }
            (Value::Many(yes), Value::Many(no)) if yes.len() == no.len() => {
                std::iter::zip(yes.iter(), no.iter()).map(|(yes, no)| if yes == no { Some(yes.clone()) } else { self.mixed(when, yes, no) }).collect::<Option<Vec<_>>>().map(|one| Value::Many(one.into()))
            }
            _ => None,
        }
    }

    pub fn free(&mut self, memory: &mut Memory, at: Atom) -> Res<()> {
        if let Some(obj) = self.given_back(memory, at)? {
            memory.free(obj);
        }
        Ok(())
    }

    fn math(&mut self, memory: &mut Memory, op: Math, bits: u8, a: Atom, b: Atom, big: Big) -> Res<Atom> {
        // With addresses, what stays in the same object stays known
        match (op, a, b) {
            // The first of some fields that share a number gets set, and the bits beside it stay unset
            (Math::And, Atom::Junk, Atom::Num(one)) | (Math::And, Atom::Num(one), Atom::Junk) if self.terms.value(one).is_some_and(|one| one > 0) => {
                let unset = self.never_set(memory, bits);
                return Ok(Atom::Num(self.terms.make(Op::And, bits, &[unset, one])));
            }
            (_, Atom::Junk, _) | (_, _, Atom::Junk) => {
                // It could be 0, or too big
                if matches!(op, Math::DivU | Math::DivS | Math::RemU | Math::RemS) || big != Big::Wraps {
                    memory.doubt(NEVER_SET);
                }
                for one in [a, b] {
                    self.lose_one(memory, one)?;
                }
                return Ok(Atom::Junk);
            }
            (Math::Sub, Atom::Ptr(one, at), Atom::Ptr(other, other_at)) if one == other => {
                if big.counts_unsigned() {
                    let is_big = self.is_before(memory, one, at, other_at, false, false)?;
                    self.is_too_big(memory, is_big, big == Big::CrashesU, big != Big::CrashesU)?;
                }
                return Ok(Atom::Num(self.terms.make(Op::Sub, 64, &[at, other_at])));
            }
            (Math::Add, Atom::Ptr(obj, at), Atom::Num(more)) | (Math::Add, Atom::Num(more), Atom::Ptr(obj, at)) => {
                let new = self.terms.plus(at, more);
                self.steps_too_far(memory, obj, (at, new), (new, at), big)?;
                return Ok(Atom::Ptr(obj, new));
            }
            (Math::Sub, Atom::Ptr(obj, at), Atom::Num(less)) => {
                let new = self.terms.make(Op::Sub, 64, &[at, less]);
                self.steps_too_far(memory, obj, (at, new), (at, new), big)?;
                return Ok(Atom::Ptr(obj, new));
            }
            (Math::And, Atom::Ptr(obj, at), Atom::Num(low)) if self.terms.value(low).is_some_and(|one| one < self.align(memory, obj) as u128) => {
                return Ok(Atom::Num(self.terms.make(Op::And, 64, &[at, low])));
            }
            _ => {}
        }
        let (Some(a), Some(b)) = (self.number(memory, a)?, self.number(memory, b)?) else { return Ok(Atom::Junk) };
        let terms = &mut self.terms;
        let term_op = match op {
            Math::Add => Op::Add,
            Math::Sub => Op::Sub,
            Math::Mul => Op::Mul,
            Math::DivU => Op::DivU,
            Math::DivS => Op::DivS,
            Math::RemU => Op::RemU,
            Math::RemS => Op::RemS,
            Math::And => Op::And,
            Math::Or => Op::Or,
            Math::Xor => Op::Xor,
            Math::Shl => Op::Shl,
            Math::ShrU => Op::ShrU,
            Math::ShrS => Op::ShrS,
            Math::Ones => return Ok(Atom::Num(terms.make(Op::Ones, bits, &[a]))),
            Math::Leading => return Ok(Atom::Num(terms.make(Op::Leading, bits, &[a]))),
            Math::Reversed => return Ok(Atom::Num(terms.make(Op::Reversed, bits, &[a]))),
        };
        let (crashes, undefined) = (big.crashes(), big.is_undefined());
        match op {
            Math::DivU | Math::DivS | Math::RemU | Math::RemS => {
                let is_zero = terms.is(b, 0);
                let fine = terms.not(is_zero);
                if undefined {
                    self.need(memory, fine, "may divide by 0")?;
                } else if !self.ask(memory, fine)? {
                    return Err(Stop::Crash);
                }
                if matches!(op, Math::DivS | Math::RemS) {
                    let (is_least, is_minus) = (self.terms.is(a, 1 << (bits - 1)), self.terms.is(b, mask(bits)));
                    let is_big = self.terms.and(is_least, is_minus);
                    self.is_too_big(memory, is_big, crashes, undefined)?;
                }
            }
            Math::Shl | Math::ShrU | Math::ShrS if undefined => {
                let width = self.terms.number(bits as u128, bits);
                // so few bits that the width itself doesn't fit: then no shift is too far
                if self.terms.value(width) == Some(bits as u128) {
                    let fine = self.terms.less(b, width, false);
                    self.need(memory, fine, "may shift by too many bits")?;
                }
            }
            Math::Add | Math::Sub | Math::Mul | Math::And | Math::Or | Math::Xor | Math::Shl | Math::ShrU | Math::ShrS | Math::Ones | Math::Leading | Math::Reversed => {}
        }
        let result = self.terms.make(term_op, bits, &[a, b]);
        if matches!(op, Math::Add | Math::Sub | Math::Mul) {
            for (signed, counts) in [(true, big.counts_signed()), (false, big.counts_unsigned())] {
                if counts {
                    let is_big = self.wraps(op, bits, a, b, result, signed)?;
                    self.is_too_big(memory, is_big, crashes, undefined)?;
                }
            }
        }
        Ok(Atom::Num(result))
    }

    /// From one place to the next, as a calculation with numbers. It wraps if the second pair stands the wrong way round.
    fn steps_too_far(&mut self, memory: &mut Memory, obj: Obj, (from, to): (Term, Term), wrong: (Term, Term), big: Big) -> Res<()> {
        let (crashes, undefined) = (big.crashes(), big.is_undefined());
        if big.counts_unsigned() {
            let is_big = self.is_before(memory, obj, wrong.0, wrong.1, false, false)?;
            self.is_too_big(memory, is_big, crashes, undefined)?;
        }
        if big.counts_signed() {
            // Two addresses in the same thing are less than half of all numbers apart
            let is_in = self.is_in(memory, obj, to)?;
            if memory.facts.decide(&mut self.terms, is_in) != Some(true) {
                let base = self.base(memory, obj)?;
                let (a, more, result) = (self.terms.plus(base, from), self.terms.make(Op::Sub, 64, &[to, from]), self.terms.plus(base, to));
                let wraps = self.wraps(Math::Add, 64, a, more, result, true)?;
                self.is_too_big(memory, wraps, crashes, undefined)?;
            }
        }
        Ok(())
    }

    fn is_too_big(&mut self, memory: &mut Memory, is_big: Term, crashes: bool, undefined: bool) -> Res<()> {
        if undefined {
            let fine = self.terms.not(is_big);
            self.need(memory, fine, "may get a number that's too big")?;
        } else if crashes && self.ask(memory, is_big)? {
            return Err(Stop::Crash);
        }
        Ok(())
    }

    fn wraps(&mut self, op: Math, bits: u8, a: Term, b: Term, result: Term, signed: bool) -> Res<Term> {
        let terms = &mut self.terms;
        Ok(match (op, signed) {
            (Math::Add, false) => terms.less(result, a, false),
            (Math::Sub, false) => terms.less(a, b, false),
            (Math::Mul, _) => {
                if bits > 64 {
                    return give_up("multiplies very big numbers");
                }
                let (wide_a, wide_b, wide) = (terms.resize(a, bits * 2, signed), terms.resize(b, bits * 2, signed), terms.resize(result, bits * 2, signed));
                let exact = terms.make(Op::Mul, bits * 2, &[wide_a, wide_b]);
                let same = terms.equal(exact, wide);
                terms.not(same)
            }
            (Math::Add | Math::Sub, true) => {
                let zero = terms.number(0, bits);
                let b_below = terms.less(b, zero, true);
                let (smaller, bigger) = (terms.less(result, a, true), terms.less(a, result, true));
                let (if_below, if_not) = if op == Math::Add { (bigger, smaller) } else { (smaller, bigger) };
                terms.make(Op::If, 1, &[b_below, if_below, if_not])
            }
            _ => return give_up("does something that can be too big in a way of its own"),
        })
    }

    pub fn compare(&mut self, memory: &mut Memory, op: Compare, bits: u8, a: Atom, b: Atom) -> Res<Atom> {
        let (mut a, mut b) = (self.first_of(a), self.first_of(b));
        if a != b && matches!(op, Compare::Equal | Compare::Differs) && !matches!((a, b), (Atom::Junk, _) | (_, Atom::Junk) | (Atom::Ptr(..), Atom::Ptr(..))) {
            a = self.null(memory, a)?.map_or(a, Atom::Num);
            b = self.null(memory, b)?.map_or(b, Atom::Num);
            // Something like C's `SIG_IGN`, which is 1 and no function at all
            if let (Atom::Handed(source), Atom::Num(one)) | (Atom::Num(one), Atom::Handed(source)) = (a, b)
                && self.eyes.here(self.about(source).unit).raw_addresses() && self.terms.value(one) != Some(0) {
                return Ok(Atom::Num(self.anything(memory, 1)));
            }
        }
        let is_small = |machine: &Self, one: Atom| matches!(one, Atom::Num(one) if machine.terms.value(one).is_some_and(|one| one < 4096));
        let (a, b) = match (a, b) {
            (Atom::Junk, _) | (_, Atom::Junk) => return Ok(Atom::Junk),
            // What's gone has left its address behind. That isn't null, but something else can lie there by now
            (Atom::Ptr(obj, at), other) | (other, Atom::Ptr(obj, at))
                if self.is_gone(memory, obj) && !matches!((op, other), (Compare::Equal | Compare::Differs, Atom::Ptr(same, _)) if same == obj) =>
            {
                let is_null = matches!(other, Atom::Num(one) if self.terms.value(one) == Some(0)) && self.terms.value(at) == Some(0);
                let is_known = is_null && matches!(op, Compare::Equal | Compare::Differs);
                return Ok(Atom::Num(if is_known { self.terms.boolean(op == Compare::Differs) } else { self.anything(memory, 1) }));
            }
            (Atom::Ptr(one, at), Atom::Ptr(other, other_at)) if one == other => {
                let result = match op {
                    Compare::Equal | Compare::Differs => {
                        let same = self.terms.equal(at, other_at);
                        if op == Compare::Equal { same } else { self.terms.not(same) }
                    }
                    Compare::LessU | Compare::AtMostU => self.is_before(memory, one, at, other_at, op == Compare::AtMostU, false)?,
                    Compare::LessS | Compare::AtMostS => self.is_before(memory, one, at, other_at, op == Compare::AtMostS, true)?,
                };
                return Ok(Atom::Num(result));
            }
            (Atom::Ptr(obj, at), Atom::Num(small)) | (Atom::Num(small), Atom::Ptr(obj, at))
                if matches!(op, Compare::Equal | Compare::Differs) && is_small(self, Atom::Num(small)) && (self.terms.value(small) == Some(0) || self.has_size(memory, obj)?) =>
            {
                // Nothing lies at such a small address, but whoever goes far enough away from something can get there
                let is_in = self.is_in(memory, obj, at)?;
                let same = if memory.facts.decide(&mut self.terms, is_in) == Some(true) {
                    self.terms.boolean(false)
                } else {
                    let base = self.base(memory, obj)?;
                    let number = self.terms.plus(base, at);
                    let (same, is_out) = (self.terms.equal(number, small), self.terms.not(is_in));
                    self.terms.and(is_out, same)
                };
                return Ok(Atom::Num(if op == Compare::Equal { same } else { self.terms.not(same) }));
            }
            (one, other) if matches!(op, Compare::Equal | Compare::Differs) && (is_small(self, one) && !matches!(other, Atom::Num(_) | Atom::Ptr(..)) || is_small(self, other) && !matches!(one, Atom::Num(_) | Atom::Ptr(..))) => {
                return Ok(Atom::Num(self.terms.boolean(op == Compare::Differs)));
            }
            (Atom::Ptr(one, at), Atom::Ptr(other, other_at)) if matches!(op, Compare::Equal | Compare::Differs) => {
                // Two things that are there at the same time lie in different places, except for constants and what has no size
                let mut is_apart = self.are_apart(memory, one, other)?;
                for (obj, at) in [(one, at), (other, other_at)] {
                    let size = self.object(memory, obj)?.size;
                    let is_in = self.terms.less(at, size, false);
                    is_apart &= memory.facts.decide(&mut self.terms, is_in) == Some(true);
                }
                let result = if is_apart { self.terms.boolean(op == Compare::Differs) } else { self.anything(memory, 1) };
                return Ok(Atom::Num(result));
            }
            (Atom::Handed(one), Atom::Handed(other)) if one == other && matches!(op, Compare::Equal | Compare::Differs) => {
                return Ok(Atom::Num(self.terms.boolean(op == Compare::Equal)));
            }
            (Atom::Code(_) | Atom::Handed(_), _) | (_, Atom::Code(_) | Atom::Handed(_)) => return Ok(Atom::Num(self.anything(memory, 1))),
            _ => {
                let (Some(a), Some(b)) = (self.number(memory, a)?, self.number(memory, b)?) else { return Ok(Atom::Junk) };
                (a, b)
            }
        };
        let terms = &mut self.terms;
        if terms.width(a) != bits || terms.width(b) != bits {
            return give_up("compares numbers of different sizes");
        }
        Ok(Atom::Num(match op {
            Compare::Equal => terms.equal(a, b),
            Compare::Differs => {
                let same = terms.equal(a, b);
                terms.not(same)
            }
            Compare::LessU => terms.less(a, b, false),
            Compare::LessS => terms.less(a, b, true),
            Compare::AtMostU => terms.at_most(a, b, false),
            Compare::AtMostS => terms.at_most(a, b, true),
        }))
    }

    fn turn(&mut self, memory: &mut Memory, how: Turn, into: &Kind, a: Atom) -> Res<Atom> {
        if how == Turn::Same {
            return Ok(a);
        }
        let Some(a) = self.number(memory, a)? else { return Ok(Atom::Junk) };
        let bits = match *into {
            Kind::Num(bits) | Kind::Float(bits) => bits,
            Kind::Address => 64,
            Kind::Nothing | Kind::Many(..) => return give_up("turns something into something odd"),
        };
        let op = match how {
            Turn::Cut | Turn::WiderU | Turn::WiderS => return Ok(Atom::Num(self.terms.resize(a, bits, how == Turn::WiderS))),
            Turn::ToNumU => FloatOp::ToU,
            Turn::ToNumS => FloatOp::ToS,
            Turn::FromNumU => FloatOp::FromU,
            Turn::FromNumS => FloatOp::FromS,
            Turn::ToFloat if self.terms.width(a) != bits => FloatOp::ToFloat,
            Turn::ToFloat | Turn::Same | Turn::GetsOut | Turn::GetsRead => return Ok(Atom::Num(a)),
        };
        Ok(Atom::Num(if op == FloatOp::ToFloat { self.terms.float(op, bits, &[a]) } else { self.terms.make(Op::Float(op), bits, &[a]) }))
    }

    // --- where it goes on

    fn end_of_block(&mut self, path: &mut Path, end: &End, until: Until) -> Res<Next> {
        match end {
            End::Goto(jump) => self.jump(path, jump)?,
            End::If { when, yes, no } => {
                let when = self.bit(path, when)?;
                let jump = if self.ask(&path.memory, when)? { yes } else { no };
                self.jump(path, jump)?;
            }
            End::Switch { on, bits, cases, other } => {
                let atom = self.atom_of(path, on)?;
                let on = self.number_set(&mut path.memory, atom)?;
                debug_assert_eq!(self.terms.width(on), *bits);
                if let Some(value) = self.terms.value(on) {
                    let jump = cases.iter().find(|one| one.0 == value).map_or(other, |one| &one.1);
                    self.jump(path, jump)?;
                    return Ok(Next::Goes);
                }
                // All numbers that lead to the same place are one way to go
                let mut ways: Vec<(&Jump, Term)> = vec![];
                let mut is_none = self.terms.yes();
                for (value, jump) in cases {
                    let is_this = self.terms.is(on, *value);
                    let is_not = self.terms.not(is_this);
                    is_none = self.terms.and(is_none, is_not);
                    match ways.iter_mut().find(|one| one.0.to == jump.to && one.0.with == jump.with) {
                        Some(way) => way.1 = self.terms.or(way.1, is_this),
                        None => ways.push((jump, is_this)),
                    }
                }
                ways.push((other, is_none));
                let mut open = vec![];
                for (jump, when) in ways {
                    match path.memory.facts.decide(&mut self.terms, when) {
                        Some(true) => {
                            self.jump(path, jump)?;
                            return Ok(Next::Goes);
                        }
                        Some(false) => {}
                        None => open.push(Choice::Is(when)),
                    }
                }
                return Err(Stop::Fork(open));
            }
            End::Give(val) => {
                let value = match val {
                    Some(val) => self.val(path, val)?,
                    None => Value::One(Atom::Junk),
                };
                return self.give(path, value, until);
            }
            End::Crash(..) => return Err(Stop::Crash),
            End::Never => return Err(Stop::Undefined("may get to a place that it's never supposed to reach".into())),
        }
        Ok(Next::Goes)
    }

    fn jump(&mut self, path: &mut Path, jump: &Jump) -> Res<()> {
        let mut values = Vec::with_capacity(jump.with.len());
        for one in &jump.with {
            values.push(self.val(path, one)?);
        }
        let frame = path.frames.last_mut().unwrap();
        let body = frame.body.clone();
        (frame.block, frame.step) = (jump.to, 0);
        for ((reg, _), value) in std::iter::zip(&body.blocks[jump.to.at()].params, values) {
            self.set(path, *reg, value);
        }
        Ok(())
    }

    fn give(&mut self, path: &mut Path, value: Value, until: Until) -> Res<Next> {
        if path.frames.len() == 1 && until.given() != Some(1) {
            self.gave(path, &value)?;
            return Ok(Next::Ends);
        }
        let frame = path.frames.pop().unwrap();
        frame.rooms.iter().for_each(|one| path.memory.free(*one));
        if until.given() == Some(path.frames.len() + 1) {
            path.given = Some(value);
        } else if let Some(to) = frame.to {
            self.set(path, to, value);
        }
        Ok(Next::Goes)
    }

    /// The function crashes, and so does whoever called it, up to somebody who has something to do then.
    fn crash(&mut self, path: &mut Path, until: Until) -> Res<Next> {
        loop {
            if path.frames.len() == 1 || until.given() == Some(path.frames.len()) {
                self.checks.crashes = true;
                self.ended(path, None);
                return Ok(Next::Ends);
            }
            let frame = path.frames.pop().unwrap();
            if path.started.contains(&frame.fun) {
                Rc::make_mut(&mut path.started).retain(|one| *one != frame.fun); // that wasn't a start
            }
            frame.rooms.iter().for_each(|one| path.memory.free(*one));
            if let Some(jump) = &frame.if_crash {
                self.jump(path, jump)?;
                return Ok(Next::Goes);
            }
        }
    }

    // --- calls

    #[allow(clippy::too_many_arguments)]
    fn call(&mut self, path: &mut Path, to: Option<Reg>, kind: &Kind, who: &Who, (args, kinds): (Vec<Value>, &[(Val, Kind)]), if_crash: Option<&Jump>) -> Res<Next> {
        let unit = path.frames.last().unwrap().fun.0;
        let (target, name, code) = match who {
            Who::Known(name) => (self.eyes.target(unit, *name), self.eyes.here(unit).name(*name).clone(), None),
            Who::Value(val) => match self.atom_of(path, val)? {
                Atom::Code(at) => (self.codes[at as usize].target, self.codes[at as usize].name.clone(), Some(at)),
                Atom::Junk => return give_up("calls something that was never set"),
                Atom::Handed(source) => {
                    self.is_called(&mut path.memory, source)?;
                    self.checks.has_unseen = true;
                    return self.unseen(path, None, to, kind, &args, if_crash);
                }
                // any other: ends as unknown
                _ => {
                    self.has_lost_call = true;
                    return give_up("calls an address that nobody knows");
                }
            },
        };
        let mut target = target;
        if let Target::Fun(fun) = target {
            let is_ours = self.eyes.function(fun).is_ours;
            if self.eyes.rules(fun).is_some() {
                self.called(path, fun, code, &args)?;
            }
            if is_ours && self.plan.by_lines.contains(&fun) {
                self.fits_call(fun, kind, kinds)?;
                let rules = self.lines_say(path, fun, &args)?;
                if rules.is_none() {
                    self.is_doubtful(path, fun);
                }
                let step = path.frames.last().unwrap().step;
                let next = self.unseen(path, Some(fun), to, kind, &args, if_crash)?;
                let has_crashed = path.frames.last().unwrap().step != step + 1;
                if !has_crashed && let Some(Value::One(Atom::Num(number))) = to.map(|to| path.frames.last().unwrap().registers[to.at()].clone()) {
                    for rule in rules.unwrap_or_default() {
                        let Test::Ranges(ranges, signed) = &rule.test else { continue };
                        let fits = self.fits(number, ranges, *signed);
                        self.know(&mut path.memory, fits)?;
                    }
                }
                return Ok(next);
            }
        }
        if let Target::Fun(fun) = target
            && self.eyes.is_start(fun)
        {
            if path.started.contains(&fun) || path.frames.iter().any(|one| one.fun == fun) {
                // It's over, or it has led here
                self.pass_by(path, None, Value::One(Atom::Junk));
                return Ok(Next::Goes);
            }
            if self.example.is_none() || self.starts_are_over() || self.eyes.view.is_done(fun) {
                return self.begins(path, fun, if_crash);
            }
            // In an example, it's the first time that somebody needs it
            Rc::make_mut(&mut path.started).push(fun);
        }
        // A function of the project may have the name of one in the library, and then it's still itself
        let is_ours = matches!(target, Target::Fun(fun) if !self.eyes.is_fetched(target) && self.eyes.function(fun).is_ours);
        let known = self.eyes.view.outside(&name).filter(|_| !is_ours).cloned();
        if let Some(known) = known.as_ref().filter(|one| one.does != Does::Crashes && !self.is_said(path))
            && self.uses(path, known.needs)
        {
            return Ok(Next::Ends);
        }
        if let Target::Fun(fun) = target
            && !is_ours
            && self.ends_by_list(path, fun)
        {
            return Ok(Next::Ends);
        }
        let is_known = known.is_some();
        if *name == *MORE_INPUTS && self.leads_nowhere(&pieces_of(&args)) {
            self.pass_by(path, to, junk(kind));
            return Ok(Next::Goes);
        }
        match known {
            Some(Outside { does: Does::Anything, .. }) | None => {}
            Some(known) => {
                // It may change nothing itself, but it can still call what it's handed
                let is_all_it_does = matches!(known.does, Does::Room { .. } | Does::Frees(_) | Does::Resizes { .. } | Does::ComparesBytes);
                if known.calls_handed() || !is_all_it_does {
                    self.handed_away(path, None, &args);
                }
                // In an example, the others may as well do nothing. That's a real run, too
                if lets_others_write(&name, &known) && self.example.is_none() {
                    self.others_change(&mut path.memory, None)?;
                }
                return self.does(path, &known.does, to, kind, args, if_crash);
            }
        }
        if target == Target::Outside && self.eyes.view.is_followed(&name) && let Some(found) = self.eyes.fetch(&name) {
            target = found;
            if let Target::Fun(fun) = target
                && self.ends_by_list(path, fun)
            {
                return Ok(Next::Ends);
            }
        }
        self.checks.has_unseen |= !is_known && target == Target::Outside;
        let Target::Fun(fun) = target else { return self.unseen(path, None, to, kind, &args, if_crash) };
        self.fits_call(fun, kind, kinds)?;
        if self.plan.skipped.contains(&fun) {
            self.is_doubtful(path, fun);
            return self.unseen(path, Some(fun), to, kind, &args, if_crash);
        }
        if self.example.is_none() && path.frames.iter().filter(|one| one.fun == fun).count() > MOST_SAME {
            let is_ours = self.eyes.function(fun).is_ours;
            self.again = Some(if is_ours { Again::ByLines(fun) } else { Again::Skip(fun) });
            return give_up("calls itself again and again");
        }
        self.enter(path, fun, args, to, if_crash.cloned())?;
        path.frames.last_mut().unwrap().through = code;
        let above = path.frames.len() - 2;
        path.frames[above].step += 1;
        Ok(Next::Goes)
    }

    /// Whoever takes a function for one of another type looks for its inputs or its answer where they aren't.
    fn fits_call(&mut self, fun: Fun, answer: &Kind, args: &[(Val, Kind)]) -> Res<()> {
        let function = self.eyes.function(fun);
        let gives = self.gives.entry(fun).or_insert_with(|| function.gives());
        let fits = function.params.len() == args.len() && std::iter::zip(&function.params, args).all(|((_, one), (_, other))| one.is_like(other));
        match gives {
            Some(gives) if !fits || !gives.is_like(answer) || *gives == Kind::Nothing && *answer != Kind::Nothing => Err(Stop::Undefined("calls something in another way than it's written".into())),
            // Nearly every machine gets along with that
            Some(gives) if function.here.raw_addresses() && *gives != Kind::Nothing && *answer == Kind::Nothing => give_up("calls something as if it gave nothing"),
            None if !fits => Err(Stop::Undefined("calls something in another way than it's written".into())),
            _ => Ok(()),
        }
    }

    /// If that needs something that's forbidden, there may be nothing more to find out on this path.
    fn looks_into(&mut self, path: &Path, at: Atom) -> Res<()> {
        match at {
            Atom::Ptr(obj, _) if let Some(&needs) = self.needing.get(&obj) && self.uses(path, needs) => Err(Stop::Over),
            Atom::Num(_) | Atom::Ptr(..) | Atom::Code(_) | Atom::Handed(_) | Atom::Later(_) | Atom::Junk => Ok(()),
        }
    }

    /// Something needs this start to be over. Maybe it was long ago, and others have changed since then what it has written. Or it runs now. Nobody
    /// looks into it here: only what's so in both cases is known afterwards.
    fn begins(&mut self, path: &mut Path, fun: Fun, if_crash: Option<&Jump>) -> Res<Next> {
        let start = self.eyes.view.start(fun);
        self.checks.has_unseen |= start.is_open || !start.is_seen && self.checks.forbids(start.needs);
        if !self.starts_are_over() && self.uses(path, start.needs) {
            return Ok(Next::Ends);
        }
        let is_crash = start.may_crash && self.may_crash(path, if_crash)?;
        if start.changes_others {
            self.others_change(&mut path.memory, None)?;
        }
        if is_crash {
            return self.crash_here(path, if_crash);
        }
        Rc::make_mut(&mut path.started).push(fun);
        self.pass_by(path, None, Value::One(Atom::Junk));
        Ok(Next::Goes)
    }

    fn starts_are_over(&self) -> bool {
        self.example.as_ref().is_some_and(|one| one.starts_are_over)
    }

    /// Goes on behind the call, with this answer.
    fn pass_by(&mut self, path: &mut Path, to: Option<Reg>, value: Value) {
        if let Some(to) = to {
            self.set(path, to, value);
        }
        path.frames.last_mut().unwrap().step += 1;
    }

    /// A crash in something that was only called from here.
    fn crash_here(&mut self, path: &mut Path, if_crash: Option<&Jump>) -> Res<Next> {
        match if_crash {
            Some(jump) => self.jump(path, jump).map(|()| Next::Goes),
            None => Err(Stop::Crash),
        }
    }

    /// Nobody knows which, so the path splits.
    fn either(&mut self, memory: &mut Memory) -> Res<bool> {
        let bit = self.anything(memory, 1);
        self.ask(memory, bit)
    }

    #[allow(clippy::too_many_arguments)]
    fn does(&mut self, path: &mut Path, does: &Does, to: Option<Reg>, kind: &Kind, args: Vec<Value>, if_crash: Option<&Jump>) -> Res<Next> {
        let arg = |at: usize| match args.get(at) {
            Some(Value::One(one)) => Ok(*one),
            _ => give_up("calls something in an odd way"),
        };
        let null = Value::One(Atom::Num(self.terms.number(0, 64)));
        let value = match *does {
            Does::Anything => return self.unseen(path, None, to, kind, &args, if_crash),
            Does::Crashes => {
                let pieces: Vec<Piece> = pieces_of(&args);
                self.let_go(&mut path.memory, &pieces)?;
                return self.crash_here(path, if_crash);
            }
            Does::Ends => {
                self.ended(path, None);
                return Ok(Next::Ends);
            }
            Does::Answers if self.may_crash(path, if_crash)? => return self.crash_here(path, if_crash),
            Does::Answers => {
                // An address that comes out can lead to what went in
                if !matches!(kind, Kind::Nothing | Kind::Num(_) | Kind::Float(_)) {
                    self.hold(&mut path.memory, &pieces_of(&args))?;
                }
                self.any_value(&mut path.memory, kind)
            }
            Does::Nothing => junk(kind),
            Does::Undefined => return Err(Stop::Undefined("calls something that nobody may ever call".into())),
            Does::Room { may_fail: true, .. } | Does::Resizes { may_fail: true, .. } if self.example.is_none() && self.either(&mut path.memory)? => null,
            Does::Room { size, is_zero, .. } => {
                let atom = arg(size)?;
                let Some(size) = self.number(&mut path.memory, atom)? else { return Err(Stop::Undefined("asks for room, but not how much".into())) };
                if !self.terms.is_set(size) {
                    return give_up(NEVER_SET);
                }
                let obj = path.memory.add(Object::asked(size, 16, if is_zero { Rest::Zero } else { Rest::Unset }));
                Value::One(Atom::Ptr(obj, self.terms.number(0, 64)))
            }
            Does::Frees(at) => {
                let at = arg(at)?;
                let at = self.null(&mut path.memory, at)?.map_or(at, Atom::Num);
                if !matches!(at, Atom::Num(one) if self.terms.value(one) == Some(0)) {
                    self.free(&mut path.memory, at)?;
                }
                junk(kind)
            }
            Does::Resizes { at, size, .. } => {
                let (at, size) = (arg(at)?, arg(size)?);
                let (Some(old), Some(size)) = (self.given_back(&mut path.memory, at)?, self.number(&mut path.memory, size)?) else { return give_up("moves something odd") };
                if !self.terms.is_set(size) {
                    return give_up("moves something odd");
                }
                let obj = self.resized(&mut path.memory, old, size)?;
                Value::One(Atom::Ptr(obj, self.terms.number(0, 64)))
            }
            Does::ComparesBytes => {
                let (a, b, size) = (arg(0)?, arg(1)?, arg(2)?);
                let Some(size) = self.number(&mut path.memory, size)?.filter(|one| self.terms.is_set(*one)) else { return give_up("compares something that was never set") };
                Value::One(self.compare_bytes(&mut path.memory, a, b, size, kind)?)
            }
        };
        self.pass_by(path, to, value);
        Ok(Next::Goes)
    }

    fn compare_bytes(&mut self, memory: &mut Memory, a: Atom, b: Atom, size: Term, kind: &Kind) -> Res<Atom> {
        let Kind::Num(bits) = *kind else { return give_up("compares something odd") };
        let Some(sizes) = self.places(memory, size, 32).filter(|all| all.iter().all(|one| *one <= 64)) else {
            for one in [a, b] {
                if let Some((obj, at)) = self.place(memory, one, size, false)? {
                    let object = self.object(memory, obj)?.clone();
                    self.has_room(memory, at, size, object.size)?;
                    let (set, zero) = (self.set_to(&object), self.terms.number(0, 64));
                    let left = self.terms.make(Op::Sub, 64, &[set, at]);
                    let (is_in, is_set, is_nothing) = (self.terms.at_most(at, set, false), self.terms.at_most(size, left, false), self.terms.equal(size, zero));
                    let is_set = self.terms.and(is_in, is_set);
                    let is_set = self.terms.or(is_set, is_nothing);
                    if self.shows_unset && !self.is_sure(memory, is_set) {
                        return give_up("compares something that was never set");
                    }
                }
            }
            return Ok(Atom::Num(self.anything(memory, bits)));
        };
        let [size] = sizes[..] else { return Err(Stop::Fork(sizes.iter().map(|&one| Choice::Is(self.terms.is(size, one as u128))).collect())) };
        // Only the sign says anything
        let half = 1 << (bits - 1);
        let (below, above) = (self.anything_in(memory, bits, Range::from_to(half, mask(bits), bits)), self.anything_in(memory, bits, Range::from_to(1, half - 1, bits)));
        let mut result = self.terms.number(0, bits);
        for at in (0..size).rev() {
            let mut both = [self.terms.no(); 2];
            for (to, from) in std::iter::zip(&mut both, [a, b]) {
                let from = self.further(memory, from, at)?;
                let Value::One(byte) = self.load(memory, from, &Kind::Num(8), false)? else { return give_up("compares something odd") };
                let Some(byte) = self.number(memory, byte)? else { return give_up("compares something that was never set") };
                *to = byte;
            }
            let (less, same) = (self.terms.less(both[0], both[1], false), self.terms.equal(both[0], both[1]));
            let differs = self.terms.make(Op::If, bits, &[less, below, above]);
            result = self.terms.make(Op::If, bits, &[same, result, differs]);
        }
        Ok(Atom::Num(result))
    }

    /// Something that nobody looks into. It can give anything that fits its type, and change everything that it's handed.
    fn unseen(&mut self, path: &mut Path, fun: Option<Fun>, to: Option<Reg>, kind: &Kind, args: &[Value], if_crash: Option<&Jump>) -> Res<Next> {
        self.checks.has_unseen |= fun.is_some();
        let known = fun.map(|one| self.eyes.function(one));
        let does_crash = self.may_crash(path, if_crash)?;
        // What it can't change stays as it is
        let mut is_kept = vec![false; args.len()];
        let mut answer_at = None;
        if let Some(function) = &known && let Ok(inputs) = &function.inputs {
            let mut is_input = vec![false; args.len()];
            for input in inputs {
                let is_plain = is_plain(&function.here, input.ty, false, &mut vec![]);
                for part in &input.parts {
                    let (Part::Loaded(at, _) | Part::Address(at)) = *part;
                    (is_input[at as usize], is_kept[at as usize]) = (true, is_plain && !self.leads_by_number(&path.memory, &function.here, input.ty, part, &args[at as usize]));
                }
            }
            if function.answer.is_some() {
                answer_at = is_input.iter().position(|one| !one);
            }
        }
        let gone = |has_answer: bool| args.iter().enumerate().filter(|one| !is_kept[one.0] && (has_answer || Some(one.0) != answer_at)).map(|one| one.1.clone()).collect::<Vec<Value>>();
        self.handed_away(path, fun, &gone(true));
        if does_crash {
            self.let_go(&mut path.memory, &pieces_of(&gone(true)))?;
            self.others_change(&mut path.memory, None)?;
            return self.crash_here(path, if_crash);
        }
        let gone = gone(false);
        let held = self.let_go(&mut path.memory, &pieces_of(&gone))?;
        self.others_change(&mut path.memory, None)?;
        if fun.is_none() {
            held.into_iter().for_each(|one| self.counts_as_set(&mut path.memory, one));
        }
        let mut value = None;
        if let (Some(fun), Some(function)) = (fun, &known) && let Some(ty) = function.answer {
            // Its type says what it can be
            let source = self.unknown(&mut path.memory, fun.0, ty);
            let size = function.here.size_of(ty);
            if let Some(Value::One(Atom::Ptr(obj, at))) = answer_at.map(|at| &args[at]) {
                self.within(&mut path.memory, *obj, *at, size)?;
                self.write(&mut path.memory, *obj, *at, size, vec![Piece { at: 0, size, val: Atom::Later(source) }])?;
            } else if size > 0 && *kind != Kind::Nothing {
                let size_term = self.terms.number(size as u128, 64);
                let mut object = Object::new(size_term, 16, Rest::Unset);
                object.pieces.push(Piece { at: 0, size, val: Atom::Later(source) });
                let obj = path.memory.add(object);
                let zero = self.terms.number(0, 64);
                value = Some(self.load(&mut path.memory, Atom::Ptr(obj, zero), kind, false)?);
            }
        } else if let Some(at) = answer_at {
            self.let_go(&mut path.memory, &pieces_of(&args[at..=at]))?;
        }
        let value = value.unwrap_or_else(|| self.any_value(&mut path.memory, kind));
        self.pass_by(path, to, value);
        Ok(Next::Goes)
    }

    /// Is there an address in there where the type says that there's a number? Then the type says nothing about what it leads to.
    fn leads_by_number(&self, memory: &Memory, here: &Here, ty: TypeId, part: &Part, arg: &Value) -> bool {
        self.any_behind(memory, here, ty, part, arg, &mut |one, leaf| {
            let leads = match one.val {
                Atom::Later(source) => matches!(self.eyes.here(self.about(source).unit).types()[self.about(source).ty.at()], Type::Address { .. } | Type::List { .. } | Type::Code),
                other @ (Atom::Num(_) | Atom::Ptr(..) | Atom::Code(_) | Atom::Handed(_) | Atom::Junk) => self.leads_on(other),
            };
            leads && match leaf {
                Leaf::Number { .. } => true,
                // Calculated, so nobody knows what stands where that leads
                Leaf::Address => matches!(one.val, Atom::Num(_)),
                Leaf::Code => false,
            }
        })
    }

    /// Is there something in there that was never set, where the type says that it's one of a few? Whoever takes the type's word for it is wrong then.
    pub fn has_unset(&self, memory: &Memory, here: &Here, ty: TypeId, part: &Part, arg: &Value) -> bool {
        self.any_behind(memory, here, ty, part, arg, &mut |one, leaf| self.is_junk(one) && matches!(leaf, Leaf::Number { is_any: false, is_sure: true } | Leaf::Address))
    }

    /// Goes through all that somebody gets with this input, and looks at each piece with what the type says about that place.
    fn any_behind(&self, memory: &Memory, here: &Here, ty: TypeId, part: &Part, arg: &Value, is_it: &mut impl FnMut(&Piece, Leaf) -> bool) -> bool {
        let mut todo: Vec<(TypeId, bool, Vec<Piece>)> = vec![];
        let mut seen = FxHashSet::default();
        // What lies there, counted from the beginning of this value, or of each one if there are many
        let mut lies_at = |todo: &mut Vec<(TypeId, bool, Vec<Piece>)>, one: Atom, ty: TypeId, is_many: bool| {
            let Atom::Ptr(obj, at) = one else { return };
            let Ok(object) = self.object(memory, obj) else { return };
            if !seen.insert((obj, ty)) {
                return;
            }
            let start = self.terms.value(at).unwrap_or(0) as u64;
            let mut all: Vec<Piece> = memory.may_stand(object, start, u64::MAX).into_iter().map(|one| Piece { at: one.at.max(start) - start, size: one.end() - one.at.max(start), val: one.val }).collect();
            if object.rest == Rest::Unset {
                let end = self.terms.value(object.size).map_or(0, |one| one as u64).saturating_sub(start);
                let mut next = 0;
                for (at, last) in object.pieces.iter().filter(|one| one.end() > start).map(|one| (one.at.max(start) - start, one.end() - start)).chain([(end, end)]).collect::<Vec<_>>() {
                    all.extend((next < at).then_some(Piece { at: next, size: at - next, val: Atom::Junk }));
                    next = next.max(last);
                }
            }
            todo.push((ty, is_many, all));
        };
        match *part {
            Part::Address(_) => pieces_of(std::slice::from_ref(arg)).iter().for_each(|one| lies_at(&mut todo, one.val, ty, false)),
            Part::Loaded(_, from) => todo.push((ty, false, pieces_of(std::slice::from_ref(arg)).into_iter().map(|one| Piece { at: one.at + from, ..one }).collect())),
        }
        while let Some((ty, is_many, pieces)) = todo.pop() {
            let stride = here.size_of(ty);
            for one in pieces {
                let (from, to) = if !is_many || stride == 0 { (one.at, one.end()) } else if one.size >= stride { (0, stride) } else { (one.at % stride, one.at % stride + one.size) };
                let mut is_found = false;
                leaves(here, ty, (from, to), true, &mut |leaf, inner| {
                    is_found |= is_it(&one, leaf);
                    if let Some((ty, is_many)) = inner {
                        lies_at(&mut todo, one.val, ty, is_many);
                    }
                });
                if is_found {
                    return true;
                }
            }
        }
        false
    }

    /// Nobody knows whether it crashes. That only matters if somebody notices: this function, or one that has called it with somewhere to go then.
    fn may_crash(&mut self, path: &mut Path, if_crash: Option<&Jump>) -> Res<bool> {
        if self.example.is_some() {
            return Ok(false);
        }
        let below = path.frames.iter().skip(1).map(|one| one.if_crash.as_ref()).chain([if_crash]);
        let is_watched = std::iter::zip(&path.frames, below).any(|(one, jump)| jump.is_some_and(|jump| self.matters(one.fun, jump.to)));
        self.checks.crashes |= !is_watched;
        Ok(is_watched && self.either(&mut path.memory)?)
    }

    /// Nobody follows this value any longer.
    pub fn lose(&mut self, memory: &Memory, pieces: &[Piece]) {
        if self.example.is_some() {
            return;
        }
        for one in self.all_behind(memory, pieces) {
            match one {
                Atom::Code(at) => self.checks.gone.push(at),
                // Whoever has handed that in answers for it
                Atom::Handed(_) => {}
                Atom::Num(_) | Atom::Ptr(..) | Atom::Later(_) | Atom::Junk => {}
            }
        }
    }

    /// A step can't go on with this one: what comes out is a number that nobody knows, or nothing at all. So it's as if somebody else had got it, and every
    /// step that makes something else out of a function or an address has to come by here. Only what becomes a number doesn't, because the number still says
    /// where that was, see `objects_in` and `codes_in`.
    pub fn lose_one(&mut self, memory: &mut Memory, one: Atom) -> Res<()> {
        self.hold(memory, &[Piece { at: 0, size: 8, val: one }]).map(|_| ())
    }

    /// The functions and objects that somebody can get to who has these values, and what nobody has looked into yet.
    pub fn all_behind(&self, memory: &Memory, pieces: &[Piece]) -> Vec<Atom> {
        let (mut found, mut seen, mut todo) = (vec![], FxHashSet::default(), memory.in_these(pieces));
        while let Some(one) = todo.pop() {
            work::spend(1);
            match one.val {
                Atom::Num(_) | Atom::Ptr(..) => {
                    found.extend(self.codes_in(one.val).map(Atom::Code));
                    for obj in self.objects_in(one.val) {
                        if seen.insert(obj) {
                            found.push(Atom::Ptr(obj, self.terms.yes()));
                            todo.extend(self.object(memory, obj).into_iter().flat_map(|one| memory.content(one)));
                        }
                    }
                }
                Atom::Code(_) | Atom::Handed(_) | Atom::Later(_) => found.push(one.val),
                Atom::Junk => {}
            }
        }
        found
    }
}

pub fn is_over(path: &Path, until: Until) -> bool {
    if until.given().is_some_and(|depth| path.frames.len() < depth) {
        return true;
    }
    let Until::Round { depth, first, inside, .. } = until else { return false };
    let block = path.frames.last().unwrap().block;
    path.frames.len() < depth || path.frames.len() == depth && (block == first || !inside.contains(&block))
}

/// The same value with another one in this place.
fn with(into: &Value, at: &[u32], val: Value) -> Option<Value> {
    let Some((&first, rest)) = at.split_first() else { return Some(val) };
    let Value::Many(all) = into else { return None };
    let mut all = all.to_vec();
    let old = all.get(first as usize)?;
    all[first as usize] = with(old, rest, val)?;
    Some(Value::Many(all.into()))
}

pub fn pieces_of(values: &[Value]) -> Vec<Piece> {
    let mut found = vec![];
    for one in values {
        match one {
            Value::One(val) => found.push(Piece { at: 0, size: 8, val: *val }),
            Value::Many(all) => found.extend(pieces_of(all)),
        }
    }
    found
}

/// What a type says about a place.
#[derive(Clone, Copy, PartialEq)]
pub enum Leaf {
    /// `is_any`: all numbers with so many bits are fine. `is_sure`: it's always there, and not only in one of several cases.
    Number { is_any: bool, is_sure: bool },
    Address,
    Code,
}

/// Everything that the type has between these two places. With an address, also what it leads to, and whether there are many of them.
pub fn leaves(here: &Here, ty: TypeId, (from, to): (u64, u64), is_sure: bool, see: &mut dyn FnMut(Leaf, Option<(TypeId, bool)>)) {
    work::spend(1);
    if from >= to || from >= here.size_of(ty) {
        return;
    }
    let inside = |at: u64| (from.saturating_sub(at), to.saturating_sub(at));
    match &here.types()[ty.at()] {
        Type::Num { only, .. } => see(Leaf::Number { is_any: only.is_none(), is_sure }, None),
        Type::Float { .. } | Type::Unknown { .. } => see(Leaf::Number { is_any: true, is_sure }, None),
        Type::Address { to, .. } => see(Leaf::Address, Some((*to, false))),
        Type::List { address_at, item, .. } => {
            let is_there = from < address_at + 8 && *address_at < to;
            see(if is_there { Leaf::Address } else { Leaf::Number { is_any: true, is_sure } }, is_there.then_some((*item, true)));
        }
        Type::Array { item, .. } => {
            let stride = here.size_of(*item);
            if stride > 0 {
                let (first, last) = (from % stride, from % stride + (to - from));
                leaves(here, *item, if last > stride { (0, stride) } else { (first, last) }, is_sure, see);
            }
        }
        Type::Struct { fields, .. } => fields.iter().filter(|one| one.at < to).for_each(|one| leaves(here, one.ty, inside(one.at), is_sure, see)),
        Type::Choice { tag_at, tag_bits, cases, .. } => {
            if from < tag_at + *tag_bits as u64 / 8 && *tag_at < to && cases.iter().all(|one| one.tag.is_some()) {
                see(Leaf::Number { is_any: false, is_sure }, None);
            }
            cases.iter().flat_map(|one| &one.fields).filter(|one| one.at < to).for_each(|one| leaves(here, one.ty, inside(one.at), false, see));
        }
        Type::Code => see(Leaf::Code, None),
    }
}

/// Is there an address in there that belongs to whoever has the value, and to nobody else? All others are known to others already, by their type.
pub fn has_own(here: &Here, ty: TypeId) -> bool {
    let (mut seen, mut todo) = (FxHashSet::from_iter([ty]), vec![ty]);
    while let Some(one) = todo.pop() {
        work::spend(1);
        let mut more = |one: TypeId| if seen.insert(one) { todo.push(one) };
        match &here.types()[one.at()] {
            Type::Address { access, .. } | Type::List { access, .. } if *access == Access::Alone => return true,
            Type::Num { .. } | Type::Float { .. } | Type::Address { .. } | Type::List { .. } | Type::Code | Type::Unknown { .. } => {}
            Type::Array { item, .. } => more(*item),
            Type::Struct { fields, .. } => fields.iter().for_each(|one| more(one.ty)),
            Type::Choice { cases, .. } => cases.iter().flat_map(|one| &one.fields).for_each(|one| more(one.ty)),
        }
    }
    false
}

/// Nothing in it can be changed by who gets it, or leads to something that can. `is_fixed`: it belongs to something that never changes.
pub fn is_plain(here: &Here, ty: TypeId, is_fixed: bool, seen: &mut Vec<(TypeId, bool)>) -> bool {
    if seen.contains(&(ty, is_fixed)) {
        return true;
    }
    seen.push((ty, is_fixed));
    let is_fixed_there = |access: Access| access == Access::Fixed || is_fixed && access == Access::Alone;
    match &here.types()[ty.at()] {
        // Each field by its name, since a new one could say that somebody else may change something
        Type::Num { bits: _, signed: _, only: _, shown: _ } | Type::Float { bits: _ } => true,
        Type::Address { to, access, may_be_null: _ } => is_fixed_there(*access) && is_plain(here, *to, true, seen),
        Type::List { item, access, size: _, address_at: _, count_at: _, room_at: _, is_text: _ } => is_fixed_there(*access) && is_plain(here, *item, true, seen),
        Type::Array { item, count: _ } => is_plain(here, *item, is_fixed, seen),
        Type::Struct { fields, name: _, size: _ } => fields.iter().all(|one| is_plain(here, one.ty, is_fixed, seen)),
        Type::Choice { cases, name: _, size: _, tag_at: _, tag_bits: _ } => cases.iter().flat_map(|one| &one.fields).all(|one| is_plain(here, one.ty, is_fixed, seen)),
        Type::Code => false,
        Type::Unknown { size, .. } => *size == 0,
    }
}
