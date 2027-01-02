//! Loops that go around too often to follow each time. Whatever changes in them becomes a number that can be anything, except for what stays true
//! every time around: guesses like "it's at most the length" are only kept if one time around proves them again.

use super::ask::Seen;
use super::facts::Found;
use super::form::{Access, Block, BlockId, End, Function, Reg, Type, What, Who};
use super::memory::{About, Atom, Memory, NEVER_SET, Obj, Object, Piece, Rest, Source, Value, Way};
use super::needs::vals_of;
use super::program::{Fun, names_in};
use super::run::{Again, Machine, Next, Path, Res, Stop, Until, give_up, has_own, pieces_of};
use super::terms::{Op, Range, Term, mask, signed};
use super::work::{self, TOO_LONG};
use rustc_hash::{FxHashMap, FxHashSet};
use std::rc::Rc;

const MOST_ROUNDS: u32 = 130;
const MOST_TRIES: usize = 24;
const MOST_CHANGES: usize = 24;
/// Whatever still comes up in new places after so many tries moves on through its room with each round.
const MOVES_ON: usize = 4;

/// What's known about the blocks of a function.
#[derive(Default)]
pub struct Loops {
    /// The first block of each loop, and all blocks inside.
    pub all: FxHashMap<BlockId, Rc<FxHashSet<BlockId>>>,
}

/// A place that isn't the same after going around once.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Change {
    /// A register that the first block gets anew each time.
    Register(Reg),
    /// The same, with an address that stays in its object.
    RegisterMoves(Reg),
    Number(Obj, u64, u64),
    /// An address that stays in its object.
    Moves(Obj, u64),
    /// An address of something that gets made anew each time.
    Elsewhere(Obj, u64),
    /// After some round, some of these bytes aren't set. See `Unit::shows_unset`.
    Unset(Obj, u64, u64),
    /// Nothing in there is known any more.
    All(Obj),
    /// Some round may have given it back. Whoever still wants something from it afterwards does something undefined.
    Gone(Obj),
    /// Others may have changed what they hold.
    Turns,
}

impl Change {
    /// The object that it's about, and from where to where in there. No places: all of it.
    fn room(&self) -> Option<(Obj, Option<(u64, u64)>)> {
        Some(match *self {
            Change::Number(obj, at, size) | Change::Unset(obj, at, size) => (obj, Some((at, at + size))),
            Change::Moves(obj, at) | Change::Elsewhere(obj, at) => (obj, Some((at, at + 8))),
            Change::All(obj) | Change::Gone(obj) => (obj, None),
            Change::Register(_) | Change::RegisterMoves(_) | Change::Turns => return None,
        })
    }
}

/// How many objects and unknown things there were before the loop. All others came up later, and in the next round there are others instead of them.
#[derive(Clone, Copy)]
struct Known {
    objects: usize,
    unknowns: u32,
    /// How often this loop was tried before.
    tries: usize,
}

/// What doesn't stand where it stood any more, or only since this round: some bytes of an object, or a register. The next round begins with something else there,
/// so that has to be said in another way.
#[derive(Default)]
struct Left {
    in_rooms: Vec<(Obj, Piece)>,
    in_registers: Vec<Piece>,
}

/// If something else stands in this place now, this is what nobody knows any more. An address that stays in its object still leads there, and only how far is
/// another number.
fn left_of(one: &Piece, others: &[Piece]) -> Piece {
    let is_same = |other: &Piece, obj: Obj| (other.at, other.size) == (one.at, one.size) && matches!(other.val, Atom::Ptr(to, _) if to == obj);
    match one.val {
        Atom::Ptr(obj, at) if others.iter().any(|other| is_same(other, obj)) => Piece { val: Atom::Num(at), ..*one },
        // any other: all of it is lost then
        _ => *one,
    }
}

fn bytes(from: u64, to: u64) -> Res<std::ops::Range<u64>> {
    if to - from > 32 { give_up("changes a lot in a loop") } else { Ok(from..to) }
}

/// Something else changes, too. In whichever order that comes up, what wasn't known before still isn't: so each round begins with less than the one before,
/// until there's nothing new.
fn add(changes: &mut Vec<Change>, new: Change) -> Res<()> {
    let is_near = |one: &Change| match (one.room(), new.room()) {
        (Some((a, Some(one))), Some((b, Some(new)))) => a == b && one.0 < new.1 && new.0 < one.1,
        (Some((a, _)), Some((b, _))) => a == b,
        _ => false,
    };
    let near: Vec<Change> = changes.iter().copied().filter(is_near).collect();
    if changes.contains(&new) || near.iter().any(|one| matches!(one, Change::Gone(_)) || matches!(one, Change::All(_)) && !matches!(new, Change::Gone(_))) {
        return Ok(());
    }
    let mut now = vec![new];
    if let Some((obj, Some((from, to)))) = new.room() && !near.is_empty() {
        let places = || near.iter().filter_map(|one| one.room()?.1).chain([(from, to)]);
        let (low, high) = (places().map(|one| one.0).min().unwrap_or(from), places().map(|one| one.1).max().unwrap_or(to));
        let has = |is: fn(&Change) -> bool| near.iter().chain([&new]).any(is);
        if has(|one| matches!(one, Change::Moves(..) | Change::Elsewhere(..))) {
            if (low, high) != (from, to) || has(|one| matches!(one, Change::Number(..) | Change::Unset(..))) {
                return give_up("changes an address in a loop");
            }
            now = vec![Change::Elsewhere(obj, from)];
        } else if has(|one| matches!(one, Change::Unset(..))) {
            now = vec![Change::Unset(obj, low, high - low)];
        } else if near.len() == 1 && near[0].room() == Some((obj, Some((low, high)))) {
            return Ok(()); // it's a part of that
        } else if (low, high) != (from, to) {
            now = bytes(low, high)?.map(|at| Change::Number(obj, at, 1)).collect();
        }
    }
    if now[..] != near[..] {
        changes.retain(|one| !near.contains(one));
        changes.extend(now);
    }
    Ok(())
}

/// Something that may be true each time. The numbers say which change it's about.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Guess {
    AtMost(usize, Term, bool),
    AtLeast(usize, Term, bool),
    Below(usize, Term),
    /// It's this much above the beginning, or twice that, and so on. Or below, if it says so.
    Steps(usize, Term, u128, bool),
    /// Both move together: the second one this many times as fast.
    Together(usize, usize, Term, Term, u128),
    InOrder(usize, usize),
    /// This room is set up to somewhere, and so many times as far as a number has moved from its beginning. See `Unit::shows_unset`.
    SetTo(Obj, Term, Option<(usize, Term, u128)>),
}

/// Where it can go on behind this block, also after a crash.
pub fn behind(block: &Block) -> Vec<BlockId> {
    let calls = block.steps.iter().filter_map(|one| one.what.if_crash()).map(|jump| jump.to);
    targets(&block.end).into_iter().chain(calls).collect()
}

fn targets(end: &End) -> Vec<BlockId> {
    match end {
        End::Goto(jump) => vec![jump.to],
        End::If { yes, no, .. } => vec![yes.to, no.to],
        End::Switch { cases, other, .. } => cases.iter().map(|one| one.1.to).chain([other.to]).collect(),
        End::Give(_) | End::Crash(..) | End::Never => vec![],
    }
}

fn find(function: &Function) -> Loops {
    let blocks = &function.blocks;
    let after = |at: usize| behind(&blocks[at]);
    // The order in which a walk is done with each block, and who leads where
    let mut order = vec![];
    let mut seen = vec![false; blocks.len()];
    let mut todo = vec![(0usize, after(0))];
    seen[0] = true;
    while let Some((at, next)) = todo.last_mut() {
        match next.pop() {
            Some(one) if !std::mem::replace(&mut seen[one.at()], true) => {
                let one = one.at();
                todo.push((one, after(one)));
            }
            Some(_) => {}
            None => {
                order.push(*at);
                todo.pop();
            }
        }
    }
    let mut before: Vec<Vec<usize>> = vec![vec![]; blocks.len()];
    for &at in &order {
        after(at).into_iter().for_each(|one| before[one.at()].push(at));
    }
    let mut number = vec![usize::MAX; blocks.len()];
    order.iter().enumerate().for_each(|(at, one)| number[*one] = at);
    // For each block, the last one that every way there goes through
    let mut above = vec![usize::MAX; blocks.len()];
    above[0] = 0;
    let mut has_changed = true;
    while std::mem::take(&mut has_changed) {
        for &at in order.iter().rev().filter(|one| **one != 0) {
            let mut found = usize::MAX;
            for &one in before[at].iter().filter(|one| above[**one] != usize::MAX) {
                let (mut a, mut b) = (one, if found == usize::MAX { one } else { found });
                while a != b {
                    if number[a] < number[b] { a = above[a] } else { b = above[b] }
                }
                found = a;
            }
            if above[at] != found {
                (above[at], has_changed) = (found, true);
            }
        }
    }
    let mut all: FxHashMap<BlockId, FxHashSet<BlockId>> = FxHashMap::default();
    for &at in &order {
        for first in after(at) {
            let mut one = at;
            while one != first.at() && one != 0 {
                one = above[one];
            }
            if one != first.at() {
                continue;
            }
            let inside = all.entry(first).or_insert_with(|| FxHashSet::from_iter([first]));
            let mut todo = vec![at];
            while let Some(one) = todo.pop() {
                if inside.insert(BlockId::new(one)) {
                    todo.extend(&before[one]);
                }
            }
        }
    }
    Loops { all: all.into_iter().map(|one| (one.0, Rc::new(one.1))).collect() }
}

impl Machine<'_> {
    pub fn loops_of(&mut self, fun: Fun) -> Rc<Loops> {
        if let Some(known) = self.loops.get(&fun) {
            return known.clone();
        }
        let function = self.eyes.function(fun);
        let found = Rc::new(find(&function));
        work::spend(4 * function.blocks.len());
        self.loops.insert(fun, found.clone());
        found
    }

    /// After a crash, this function goes on at this block. Does that matter to anybody? It does if there's an answer in the end, or if something on
    /// the way out counts: many write down what has happened, and then they crash as well.
    pub fn matters(&mut self, fun: Fun, to: BlockId) -> bool {
        if let Some(&known) = self.mattering.get(&(fun, to)) {
            return known;
        }
        let function = self.eyes.function(fun);
        let blocks = &function.blocks;
        let (mut seen, mut todo, mut names, mut matters) = (FxHashSet::from_iter([to]), vec![to], FxHashSet::default(), false);
        while let Some(one) = todo.pop().filter(|_| !matters) {
            let block = &blocks[one.at()];
            matters |= matches!(block.end, End::Give(_));
            let mut next = targets(&block.end);
            for step in &block.steps {
                match &step.what {
                    What::Call { who, if_crash, .. } => {
                        matters |= self.checks.forbids_something() || matches!(who, Who::Value(_));
                        names.extend(if let Who::Known(name) = who { Some(*name) } else { None });
                        next.extend(if_crash.iter().map(|one| one.to));
                    }
                    What::Unknown { is_harmless: false, .. } => matters = true,
                    What::Math { .. } | What::Compare { .. } | What::FloatMath { .. } | What::FloatCompare { .. } | What::Turn { .. } | What::Choose { .. } | What::Pick { .. } | What::Put { .. } | What::Room { .. } | What::Free { .. } | What::Move { .. } | What::Load { .. } | What::Store { .. } | What::Copy { .. } | What::Fill { .. } | What::Unknown { .. } | What::Assume { .. } => {}
                }
                vals_of(&step.what, &mut |val| names_in(val, &mut |name| _ = names.insert(name)));
            }
            todo.extend(next.into_iter().filter(|one| seen.insert(*one)));
        }
        matters = matters || names.into_iter().any(|name| self.counts(fun.0, name));
        self.mattering.insert((fun, to), matters);
        matters
    }

    pub fn is_head(&mut self, path: &Path) -> bool {
        let frame = path.frames.last().unwrap();
        self.loops_of(frame.fun).all.contains_key(&frame.block)
    }

    /// The path has come to the first block of a loop.
    pub fn at_loop(&mut self, path: &mut Path, todo: &mut Vec<Path>, until: Until, arrived: &mut Vec<Path>) -> Res<Next> {
        let frame = path.frames.last().unwrap();
        let (first, fun) = (frame.block, frame.fun);
        let inside = self.loops_of(fun).all[&first].clone();
        if self.example.is_some() {
            return Ok(Next::Goes);
        }
        let rounds = Rc::make_mut(&mut path.frames.last_mut().unwrap().rounds);
        // Loops inside of this one begin anew
        rounds.retain(|one, _| *one == first || !inside.contains(one));
        let count = rounds.get(&first).copied().unwrap_or(0);
        if self.plan.loops.contains(&(fun, first)) {
            self.as_a_whole(path, first, &inside, todo, until, arrived)?;
            return Ok(Next::Ends);
        }
        if count > MOST_ROUNDS {
            self.again = Some(Again::Loop(fun, first));
            return give_up("goes around very often");
        }
        rounds.insert(first, count + 1);
        let most = self.turned.entry((fun, first)).or_insert(0);
        *most = count.max(*most);
        Ok(Next::Goes)
    }

    fn as_a_whole(&mut self, path: &mut Path, first: BlockId, inside: &FxHashSet<BlockId>, todo: &mut Vec<Path>, outer: Until, arrived: &mut Vec<Path>) -> Res<()> {
        let depth = path.frames.len();
        let round = Until::Round { depth, first, inside, given: outer.given() };
        let mut changes: Vec<Change> = vec![];
        let mut guesses: Vec<Guess> = vec![];
        let mut numbers: Vec<Guess> = vec![];
        let mut first_values: Vec<Option<Term>> = vec![];
        let (mut has_guessed, mut has_rooms) = (false, false);
        let known = (self.sources.len() as u32, self.terms.count_vars());
        let is_back = |end: &Path| end.frames.len() == depth && end.frames.last().unwrap().block == first;
        for tries in 0..MOST_TRIES {
            let before_it = Known { objects: path.memory.count(), unknowns: path.memory.unknowns, tries };
            let (start, values) = match self.blurred(path, &changes, &guesses, has_rooms) {
                Err(Stop::Impossible) => {
                    debug_assert!(!self.is_possible(&path.memory), "guesses that can't be true: {guesses:?}");
                    return give_up("has a loop that never settles");
                }
                other => other?,
            };
            // Only the last round counts. It comes again, with all doubt that there is about it
            let (ends, Seen { lost, .. }) = self.quietly(|one| one.once(start.clone(), round));
            if self.again.is_some() {
                return give_up("has a loop inside of a loop");
            }
            if work::is_out() {
                return give_up(TOO_LONG);
            }
            if let Some(why) = lost {
                return Err(Stop::GiveUp(why));
            }
            let back: Vec<Path> = ends.into_iter().filter(is_back).collect();
            // Inputs that were only looked at inside have to be known before, or changes to them get lost
            if self.look_before(path, &back, known, before_it)? || self.take_apart(path, &back)? {
                continue;
            }
            let before = changes.clone();
            let mut has_new = false;
            for end in &back {
                let mut left = Left::default();
                self.compare_paths(&start, end, first, &mut changes, &mut left)?;
                has_new |= self.remember_left(path, (&start, end), before_it, left, &changes)?;
            }
            if changes.len() > MOST_CHANGES {
                return give_up("changes a lot in a loop");
            }
            if changes != before || has_new {
                guesses.clear();
                (has_guessed, has_rooms) = (false, false);
                continue;
            }
            if !has_guessed {
                has_guessed = true;
                // On the path itself: what it finds there has to be the same for whoever looks later
                first_values = self.values(path, &changes)?;
                guesses = self.guesses(path, &changes, &back, &first_values, &values)?;
                // Many plain numbers fit at first, and one after the other would turn out wrong. So each has to stay true by itself
                (numbers, guesses) = guesses.into_iter().partition(|one| self.is_number(one));
                if !guesses.is_empty() {
                    continue;
                }
            }
            // What isn't true again after going around once was a bad guess
            let count = guesses.len();
            // Only the first one about a room was relied on. The next one gets its turn if that was wrong
            let is_later = |at: usize| matches!(guesses[at], Guess::SetTo(room, ..) if guesses[..at].iter().any(|one| matches!(one, Guess::SetTo(other, ..) if *other == room)));
            let later: Vec<Guess> = (0..count).filter(|at| is_later(*at)).map(|at| guesses[at]).collect();
            let mut ends = vec![];
            for mut end in back {
                let values = self.values(&mut end, &changes)?;
                let mut kept = vec![];
                for guess in guesses {
                    if later.contains(&guess) || self.is_still_so(&end.memory, &guess, &values) {
                        kept.push(guess);
                    }
                }
                guesses = kept;
                ends.push((end, values));
            }
            if guesses.len() < count {
                continue;
            }
            for guess in std::mem::take(&mut numbers) {
                if self.stays_true(&guess, &ends, &values)? {
                    guesses.push(guess);
                }
            }
            // Until here, every room was taken for one that's set
            if self.shows_unset && !std::mem::replace(&mut has_rooms, true) {
                guesses.extend(self.set_rooms(path, &changes, &ends, &first_values, &values));
            }
            if guesses.len() > count {
                continue;
            }
            for mut end in self.once(start, round).into_iter().filter(|one| !is_back(one)) {
                if super::run::is_over(&end, outer) {
                    arrived.push(end);
                } else {
                    self.set_at_loop(&mut end);
                    todo.push(end);
                }
            }
            return Ok(());
        }
        give_up("has a loop that never settles")
    }

    /// All ways from here once around, or out.
    fn once(&mut self, mut start: Path, round: Until) -> Vec<Path> {
        Self::not_at_loop(&mut start);
        let (mut arrived, mut todo) = (vec![], vec![start]);
        while let Some(path) = todo.pop() {
            self.follow(path, &mut todo, round, &mut arrived);
            if self.again.is_some() || work::is_out() {
                break;
            }
        }
        arrived
    }

    fn is_number(&self, guess: &Guess) -> bool {
        matches!(*guess, Guess::AtMost(_, limit, _) | Guess::AtLeast(_, limit, _) if self.terms.value(limit).is_some())
    }

    /// If it's true before, is it true after going around once?
    fn stays_true(&mut self, guess: &Guess, ends: &[(Path, Vec<Option<Term>>)], begun: &[Option<Term>]) -> Res<bool> {
        let before = self.guessed(guess, begun);
        for (end, values) in ends {
            work::spend(80 + end.memory.count());
            if work::is_out() {
                return Ok(false);
            }
            let after = self.guessed(guess, values);
            let mut memory = end.memory.clone();
            if self.know(&mut memory, before).is_ok() && !self.holds(&memory, after) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub fn holds(&mut self, memory: &Memory, one: Term) -> bool {
        self.steps_for_guesses += memory.facts.count() / 8;
        if let Some(said) = memory.facts.decide(&mut self.terms, one) {
            return said;
        }
        let not = self.terms.not(one);
        matches!(memory.facts.can_be(&mut self.terms, not, true), Found::No)
    }

    /// Opens on the path before the loop what was only opened inside, if something was written there. True if there was something. `known`: how many things from outside
    /// and how many numbers had a name before.
    fn look_before(&mut self, path: &mut Path, back: &[Path], known: (u32, u32), before: Known) -> Res<bool> {
        let mut found = false;
        let is_own = |one: Source| matches!(self.eyes.here(self.about(one).unit).types()[self.about(one).ty.at()], Type::Address { access: Access::Alone, .. } | Type::List { access: Access::Alone, .. });
        let changed: Vec<Source> = back.iter().flat_map(|one| one.memory.changed_behind(is_own)).collect();
        for source in changed {
            let (mut first, mut list) = (source, None);
            loop {
                let About { way, from, .. } = *self.about(first);
                if matches!(way, Way::At(place) if !self.is_known_before(&path.memory, place, known.1)) {
                    list = from;
                }
                let Some(above) = from else { break };
                first = above;
            }
            if matches!(self.about(first).way, Way::Unknown(..)) && first.0 >= known.0 {
                continue;
            }
            let Some(list) = list else {
                if !path.memory.is_open(source) {
                    self.open_above(&mut path.memory, source)?;
                    found = true;
                }
                continue;
            };
            // In each round it's another element, and nobody can name all of them. So what's behind any of them may be something else from the beginning on ..
            if !path.memory.mixed_up.contains(&list) {
                Rc::make_mut(&mut path.memory.mixed_up).insert(list);
                found = true;
            }
            // .. and whatever was put there is out of sight
            for end in back {
                for piece in end.memory.found_in(source).cloned().iter().flat_map(|one| one.iter()) {
                    let all = self.from_before(&path.memory, &end.memory, before, *piece);
                    found |= self.lose_all(path, &all)?;
                }
            }
        }
        Ok(found)
    }

    /// Does this number say the same in each round? Not if it's about something that only comes up inside of the loop, such as how far it has got.
    fn is_known_before(&self, before: &Memory, one: Term, vars: u32) -> bool {
        self.terms.vars_of(&[one]).iter().all(|&var| {
            work::spend(1);
            let is_it = |one: &Term| matches!(self.terms.node(*one).op, Op::Var(other) if other == var);
            if let Some(((source, _), _)) = self.leaves.iter().find(|one| is_it(one.1)) {
                let mut next = Some(*source);
                while let Some(one) = next {
                    let About { way, from, .. } = *self.about(one);
                    if matches!(way, Way::Unknown(number, _) if number > before.unknowns) || matches!(way, Way::At(place) if !self.is_known_before(before, place, vars)) {
                        return false;
                    }
                    next = from;
                }
                return true;
            }
            self.loose.iter().find(|one| is_it(one.1)).map_or(var < vars, |one| one.0.0 <= before.unknowns)
        })
    }

    /// If only a part of something from outside gets written in a round, the other parts stay what they are. So the path before the loop has the parts as well,
    /// which says the same. True if there was something.
    fn take_apart(&mut self, path: &mut Path, back: &[Path]) -> Res<bool> {
        let mut found = vec![];
        for obj in path.memory.all() {
            let Some(old) = path.memory.peek(obj) else { continue };
            for end in back {
                let Some(new) = end.memory.peek(obj).filter(|one| !Rc::ptr_eq(one, old) && one.is_like(old)) else { continue };
                work::spend(old.pieces.len() / 4);
                let is_cut = |one: &Piece| new.pieces.iter().any(|part| one.at <= part.at && part.end() <= one.end() && part.size < one.size);
                found.extend(old.pieces.iter().filter(|one| matches!(one.val, Atom::Later(_)) && is_cut(one)).map(|one| (obj, *one)));
            }
        }
        let mut is_any = false;
        for (obj, piece) in found {
            let Atom::Later(source) = piece.val else { continue };
            let (here, ty) = (self.eyes.here(self.about(source).unit), self.about(source).ty);
            // Nobody knows which of several it is, so that would be one path for each
            if matches!(here.types()[ty.at()], Type::Choice { .. }) && !has_own(&here, ty) {
                continue;
            }
            let parts = self.open(&mut path.memory, source)?;
            let object = path.memory.change(obj).unwrap();
            if let Some(at) = object.pieces.iter().position(|one| *one == piece) {
                object.pieces.splice(at..=at, parts.iter().map(|one| Piece { at: one.at + piece.at, ..*one }));
                is_any = true;
            }
        }
        Ok(is_any)
    }

    fn open_above(&mut self, memory: &mut Memory, source: Source) -> Res<()> {
        if let Some(above) = self.about(source).from.filter(|one| !memory.is_open(*one)) {
            self.open_above(memory, above)?;
        }
        self.open(memory, source).map(|_| ())
    }

    fn register(path: &Path, at: Reg) -> Atom {
        match path.frames.last().unwrap().registers[at.at()] {
            Value::One(one) => one,
            Value::Many(_) => Atom::Junk,
        }
    }

    fn set_register(path: &mut Path, at: Reg, atom: Atom) {
        Rc::make_mut(&mut path.frames.last_mut().unwrap().registers)[at.at()] = Value::One(atom);
    }

    /// The path before the loop, with everything that changes in it as something unknown, for which the guesses are true.
    fn blurred(&mut self, path: &Path, changes: &[Change], guesses: &[Guess], has_rooms: bool) -> Res<(Path, Vec<Option<Term>>)> {
        let mut path = path.clone();
        let mut values = vec![];
        for change in changes {
            let value = match *change {
                Change::Register(reg) => {
                    let Atom::Num(old) = Self::register(&path, reg) else { return give_up("changes an address in a loop") };
                    let var = self.number_in(self.terms.width(old), guesses, &values);
                    Self::set_register(&mut path, reg, Atom::Num(var));
                    Some(var)
                }
                Change::RegisterMoves(reg) => {
                    let Atom::Ptr(to, _) = Self::register(&path, reg) else { return give_up("changes an address in a loop") };
                    let var = self.number_in(64, guesses, &values);
                    Self::set_register(&mut path, reg, Atom::Ptr(to, var));
                    Some(var)
                }
                Change::Number(obj, at, size) => {
                    let var = self.number_in(size as u8 * 8, guesses, &values);
                    self.put(&mut path.memory, obj, Piece { at, size, val: Atom::Num(var) });
                    Some(var)
                }
                Change::Moves(obj, at) => {
                    let Some(Atom::Ptr(to, _)) = path.memory.peek(obj).and_then(|one| one.pieces.iter().find(|one| one.at == at).map(|one| one.val)) else {
                        return give_up("changes an address in a loop");
                    };
                    let var = self.number_in(64, guesses, &values);
                    self.put(&mut path.memory, obj, Piece { at, size: 8, val: Atom::Ptr(to, var) });
                    Some(var)
                }
                Change::Elsewhere(obj, at) => {
                    let size = self.terms.var(64, Range::all(64));
                    let new = path.memory.add(Object::elsewhere(size));
                    let zero = self.terms.number(0, 64);
                    self.put(&mut path.memory, obj, Piece { at, size: 8, val: Atom::Ptr(new, zero) });
                    None
                }
                Change::Unset(obj, at, size) => {
                    self.put(&mut path.memory, obj, Piece { at, size, val: Atom::Junk });
                    None
                }
                Change::All(obj) => {
                    if path.memory.peek(obj).is_none() {
                        return give_up("gives memory back in a loop");
                    }
                    self.blur(&mut path.memory, obj);
                    None
                }
                Change::Gone(obj) => {
                    path.memory.free(obj);
                    None
                }
                Change::Turns => {
                    path.memory.turns += 1;
                    None
                }
            };
            values.push(value);
        }
        for change in changes {
            let Change::All(obj) = *change else { continue };
            if !has_rooms {
                self.counts_as_set(&mut path.memory, obj);
                continue;
            }
            let told = guesses.iter().find_map(|one| if let Guess::SetTo(room, to, by) = *one { (room == obj).then_some((to, by)) } else { None });
            let set = told.and_then(|(to, by)| self.set_by_now(&path.memory, to, by, &values)).unwrap_or(self.terms.number(0, 64));
            self.set_up_to(&mut path.memory, obj, set);
        }
        for guess in guesses.iter().filter(|one| !matches!(one, Guess::Steps(..) | Guess::SetTo(..))) {
            let is_so = self.guessed(guess, &values);
            self.know(&mut path.memory, is_so)?;
        }
        Ok((path, values))
    }

    fn set_by_now(&mut self, memory: &Memory, to: Term, by: Option<(usize, Term, u128)>, values: &[Option<Term>]) -> Option<Term> {
        let Some((at, from, times)) = by else { return Some(to) };
        let ((now, more), (from, less)) = (self.widened(memory, values[at]?), self.widened(memory, from));
        let factor = self.terms.number(times, 64);
        let [now, from] = [now, from].map(|one| self.terms.make(Op::Mul, 64, &[one, factor]));
        let far = self.terms.make(Op::Sub, 64, &[now, from]);
        let far = self.terms.plus(to, far);
        Some(self.terms.plus_number(far, more.wrapping_sub(less).wrapping_mul(times) & mask(64)))
    }

    /// With 64 bits and its sign, and what's added to that. The solver has a hard time with `i + 1` in fewer bits, so the 1 stands alone if nothing
    /// gets too big by it.
    fn widened(&mut self, memory: &Memory, one: Term) -> (Term, u128) {
        let node = *self.terms.node(one);
        if node.op == Op::Add && let Some(more) = self.terms.value(node.args[1]) {
            let (range, more) = (memory.facts.range(&mut self.terms, node.args[0]), signed(more, node.width));
            let most = mask(node.width - 1) as i128;
            if node.width == 64 || node.width < 64 && range.low_s + more >= -most && range.high_s + more <= most {
                return (self.terms.resize(node.args[0], 64, true), more as u128);
            }
        }
        (self.terms.resize(one, 64, true), 0)
    }

    /// How far may the rooms be set that a loop fills? The last guess about each is that it adds nothing.
    fn set_rooms(&mut self, path: &Path, changes: &[Change], ends: &[(Path, Vec<Option<Term>>)], first: &[Option<Term>], begun: &[Option<Term>]) -> Vec<Guess> {
        let mut found = vec![];
        for change in changes {
            let Change::All(obj) = *change else { continue };
            let Some(object) = path.memory.peek(obj).cloned() else { continue };
            let to = self.set_to(&object);
            let written: Vec<Term> = ends.iter().filter_map(|one| one.0.memory.peek(obj)?.last_place()).take(1).collect();
            for at in 0..if to == object.size { 0 } else { changes.len() } {
                let (Some(from), Some(now)) = (first[at], begun[at]) else { continue };
                // The place where it has written says how fast it goes. If a loop inside of this one has done that, any number may
                let times = if written.is_empty() { self.terms.times_of(now) } else { written.iter().filter_map(|one| self.terms.times_in(*one, now)).collect() };
                found.extend(times.into_iter().take(4).map(|times| Guess::SetTo(obj, to, Some((at, from, times)))));
            }
            found.push(Guess::SetTo(obj, to, None));
        }
        found
    }

    /// Any number. If it moves in steps, then the number of steps is what isn't known. If it moves together with an earlier one, then that says it.
    fn number_in(&mut self, width: u8, guesses: &[Guess], values: &[Option<Term>]) -> Term {
        let number = values.len();
        let together = guesses.iter().find_map(|one| if let Guess::Together(at, other, from, other_from, times) = *one { (other == number && at < number).then_some((at, from, other_from, times)) } else { None });
        if let Some((at, from, other_from, times)) = together && let Some(one) = values[at] {
            return self.with(one, from, other_from, times);
        }
        let steps = guesses.iter().find_map(|one| if let Guess::Steps(at, from, by, down) = *one { (at == number).then_some((from, by, down)) } else { None });
        let Some((from, by, down)) = steps else { return self.terms.var(width, Range::all(width)) };
        let count = self.terms.var(width, Range::from_to(0, mask(width) / by, width));
        let by = self.terms.number(by, width);
        let far = self.terms.make(Op::Mul, width, &[count, by]);
        self.terms.make(if down { Op::Sub } else { Op::Add }, width, &[from, far])
    }

    fn with(&mut self, one: Term, from: Term, other_from: Term, times: u128) -> Term {
        let width = self.terms.width(one);
        let (far, times) = (self.terms.make(Op::Sub, width, &[one, from]), self.terms.number(times, width));
        let scaled = self.terms.make(Op::Mul, width, &[far, times]);
        self.terms.plus(other_from, scaled)
    }

    /// Is this a multiple, without having wrapped on the way?
    fn is_multiple(&mut self, memory: &Memory, one: Term, by: u128) -> bool {
        if self.terms.divided(one, by).is_some() || by.is_power_of_two() && self.step_of(one) as u128 % by == 0 {
            return true;
        }
        let node = *self.terms.node(one);
        if node.op != Op::Add {
            return false;
        }
        let Some(more) = self.terms.value(node.args[1]).filter(|more| more % by == 0) else { return false };
        let fits = memory.facts.range(&mut self.terms, node.args[0]).high.checked_add(more).is_some_and(|most| most <= mask(node.width));
        fits && self.is_multiple(memory, node.args[0], by)
    }

    fn is_still_so(&mut self, memory: &Memory, guess: &Guess, values: &[Option<Term>]) -> bool {
        if let Guess::SetTo(obj, to, by) = *guess {
            let (Some(object), Some(far)) = (memory.peek(obj).cloned(), self.set_by_now(memory, to, by, values)) else { return false };
            let set = self.set_to(&object);
            let is_so = self.terms.at_most(far, set, false);
            return set == object.size || self.is_sure(memory, is_so);
        }
        if let Guess::Steps(at, from, by, down) = *guess {
            let Some(value) = values[at] else { return false };
            let (high, low) = if down { (from, value) } else { (value, from) };
            let far = self.terms.make(Op::Sub, self.terms.width(value), &[high, low]);
            return self.is_multiple(memory, far, by);
        }
        let is_so = self.guessed(guess, values);
        self.holds(memory, is_so)
    }

    fn put(&mut self, memory: &mut Memory, obj: Obj, piece: Piece) {
        if let Some(object) = memory.change(obj) {
            object.pieces.retain(|one| one.at + one.size <= piece.at || one.at >= piece.at + piece.size);
            object.pieces.push(piece);
            object.pieces.sort_by_key(|one| one.at);
            object.gets_written();
        }
    }

    /// What's in the changing places now, as terms. It isn't the program that looks there, so that can't be wrong.
    fn values(&mut self, path: &mut Path, changes: &[Change]) -> Res<Vec<Option<Term>>> {
        let doubt = path.memory.doubt.clone();
        let mut values = vec![];
        for change in changes {
            let atom = match *change {
                Change::Register(reg) | Change::RegisterMoves(reg) => Self::register(path, reg),
                Change::Number(obj, at, size) => {
                    let pieces = self.read(&mut path.memory, obj, at, size)?;
                    self.atom(&mut path.memory, pieces, size)?
                }
                Change::Moves(obj, at) => {
                    let pieces = self.read(&mut path.memory, obj, at, 8)?;
                    self.atom(&mut path.memory, pieces, 8)?
                }
                // any other: nobody knows then what's there
                _ => Atom::Junk,
            };
            values.push(match (atom, change) {
                (Atom::Num(one), Change::Register(_) | Change::Number(..)) => Some(one),
                (Atom::Ptr(_, at), Change::RegisterMoves(_) | Change::Moves(..)) => Some(at),
                _ => None,
            });
        }
        path.memory.doubt = doubt;
        Ok(values)
    }

    /// What's different after going around once? The arms here say what the next round knows instead. What it doesn't know any more isn't up to them: everything
    /// that isn't the same before and after is in `left`.
    fn compare_paths(&mut self, start: &Path, end: &Path, first: BlockId, changes: &mut Vec<Change>, left: &mut Left) -> Res<()> {
        let mut add = |change: Change| add(changes, change);
        work::spend(20 + 4 * start.memory.count());
        let frame = start.frames.last().unwrap();
        for (reg, _) in &frame.body.blocks[first.at()].params {
            let (old, new) = (&frame.registers[reg.at()], &end.frames.last().unwrap().registers[reg.at()]);
            if old == new {
                continue;
            }
            let (old_parts, new_parts) = (pieces_of(std::slice::from_ref(old)), pieces_of(std::slice::from_ref(new)));
            left.in_registers.extend(old_parts.iter().map(|one| left_of(one, &new_parts)));
            left.in_registers.extend(new_parts.iter().map(|one| left_of(one, &old_parts)));
            match (old, new) {
                (Value::One(Atom::Junk), _) => {}
                (Value::One(Atom::Num(_)), Value::One(new)) if self.shows_unset && !matches!(new, Atom::Num(bits) if self.terms.is_set(*bits)) => return give_up(NEVER_SET),
                (Value::One(Atom::Num(_)), Value::One(Atom::Num(_) | Atom::Junk)) => add(Change::Register(*reg))?,
                (Value::One(Atom::Ptr(one, _)), Value::One(Atom::Ptr(other, _))) if one == other => add(Change::RegisterMoves(*reg))?,
                _ => return give_up("changes an address in a loop"),
            }
        }
        let locals: FxHashSet<Obj> = start.frames.iter().flat_map(|one| one.rooms.iter().copied()).collect();
        for obj in start.memory.all() {
            let Some(old) = start.memory.peek(obj) else { continue };
            let Some(new) = end.memory.peek(obj) else {
                if locals.contains(&obj) {
                    return give_up("ends a function in a loop");
                }
                add(Change::Gone(obj))?;
                continue;
            };
            if Rc::ptr_eq(old, new) || old.access == Access::Shared {
                continue; // nobody relies on what others can change
            }
            work::spend((new.pieces.len() + old.pieces.len()) / 4);
            self.left_in(obj, old, new, left);
            if old.access != new.access {
                // Somebody else has got it. So others have it from the beginning on, and then this gets compared again
                left.in_registers.push(Piece { at: 0, size: 8, val: Atom::Ptr(obj, self.terms.number(0, 64)) });
                continue;
            }
            if !new.is_like(old) {
                add(Change::All(obj))?;
                continue;
            }
            for piece in new.pieces.iter().filter(|one| !old.pieces.contains(one)) {
                let overlaps: Vec<&Piece> = old.pieces.iter().filter(|one| one.at < piece.at + piece.size && piece.at < one.at + one.size).collect();
                let is_plain = |one: &Atom| matches!(one, Atom::Num(_) | Atom::Later(_) | Atom::Junk);
                let is_inside = |one: &&Piece| one.at >= piece.at && one.at + one.size <= piece.at + piece.size;
                match (piece.val, &overlaps[..]) {
                    (Atom::Ptr(to, _), [Piece { val: Atom::Ptr(from, _), at, size: 8 }]) if *at == piece.at => {
                        if to == *from {
                            add(Change::Moves(obj, piece.at))?;
                            continue;
                        }
                        // It may lead back to either of them later, and change them there
                        add(Change::Elsewhere(obj, piece.at))?;
                        for one in [to, *from] {
                            if start.memory.peek(one).is_some_and(|one| one.access != Access::Fixed) {
                                left.in_registers.push(Piece { at: 0, size: 8, val: Atom::Ptr(one, self.terms.number(0, 64)) });
                                add(Change::All(one))?;
                            }
                        }
                    }
                    // Set for the first time. Whoever reads it before that in another round gets told that it isn't set, and that's never fine
                    (_, []) if old.rest == Rest::Unset => {}
                    (Atom::Num(_), []) if matches!(old.rest, Rest::Unclear(_)) && !self.is_junk(piece) => {}
                    // The same goes for what isn't set at the beginning of each round
                    (_, [Piece { val: Atom::Junk, at, size }]) if self.shows_unset && *at <= piece.at && piece.at + piece.size <= at + size => {}
                    (Atom::Num(_) | Atom::Junk, _) if self.shows_unset && overlaps.iter().all(|one| is_plain(&one.val) && is_inside(one)) && (self.is_junk(piece) || overlaps.iter().any(|one| self.is_junk(one))) => {
                        add(Change::Unset(obj, piece.at, piece.size))?;
                    }
                    // Where there were several numbers, there still are. Single bytes may be left from something that was cut apart
                    (Atom::Num(_) | Atom::Junk, [_, _, ..]) if overlaps.iter().map(|one| one.size).sum::<u64>() == piece.size && overlaps.iter().all(|one| matches!(one.val, Atom::Num(_)) && one.size > 1 && is_inside(one)) => {
                        for one in overlaps {
                            add(Change::Number(obj, one.at, one.size))?;
                        }
                    }
                    (Atom::Num(_) | Atom::Junk, _) if piece.size.is_power_of_two() && overlaps.iter().all(|one| is_plain(&one.val) && is_inside(one)) => add(Change::Number(obj, piece.at, piece.size))?,
                    (val, _) if is_plain(&val) && overlaps.iter().all(|one| is_plain(&one.val)) => {
                        // cut into other parts
                        let from = overlaps.iter().map(|one| one.at).chain([piece.at]).min().unwrap();
                        let to = overlaps.iter().map(|one| one.at + one.size).chain([piece.at + piece.size]).max().unwrap();
                        for at in bytes(from, to)? {
                            add(Change::Number(obj, at, 1))?;
                        }
                    }
                    _ => return give_up("changes an address in a loop"),
                }
            }
            for piece in old.pieces.iter().filter(|one| !new.pieces.iter().any(|new| new.at < one.at + one.size && one.at < new.at + new.size)) {
                match piece.val {
                    Atom::Num(_) if self.shows_unset => add(Change::Unset(obj, piece.at, piece.size))?,
                    Atom::Num(_) => add(Change::Number(obj, piece.at, piece.size))?,
                    Atom::Junk => {}
                    // any other: ends as unknown
                    _ => return give_up("changes an address in a loop"),
                }
            }
        }
        if end.memory.turns > start.memory.turns {
            add(Change::Turns)?;
        }
        Ok(())
    }

    /// What stands in this object before or after the round, and not both times.
    fn left_in(&mut self, obj: Obj, old: &Object, new: &Object, left: &mut Left) {
        // Others have all that's in there already, and whoever puts something into it gives it to them
        if old.access != Access::Alone {
            return;
        }
        let has_changed: Vec<Piece> = new.pieces.iter().filter(|one| !old.pieces.contains(one)).copied().collect();
        left.in_rooms.extend(old.pieces.iter().filter(|one| !new.pieces.contains(one)).map(|one| (obj, left_of(one, &new.pieces))));
        if let Rest::Every(stride, elements) = old.rest {
            // Where there was no piece, an element stood
            for part in has_changed.iter().filter(|part| !old.pieces.iter().any(|one| one.at <= part.at && part.end() <= one.end())) {
                let numbers = part.at / stride..part.end().div_ceil(stride);
                left.in_rooms.extend(numbers.map(|number| (obj, Piece { at: number * stride, size: stride, val: Atom::Later(self.element_at(elements, number * stride)) })));
            }
        }
        left.in_rooms.extend(has_changed.iter().map(|one| (obj, left_of(one, &old.pieces))));
        left.in_rooms.extend(new.maybe.iter().filter(|one| !old.maybe.contains(one)).map(|one| (obj, *one)));
    }

    /// Writes down on the path before the loop what may be there in some round, although the next one begins with something else in that place. An object that
    /// only this path has has room for that, also if nothing else is known about what's in there. A register has none: then it's out of sight, and others may have it
    /// from the beginning on. True if nobody knew that before.
    fn remember_left(&mut self, path: &mut Path, (start, end): (&Path, &Path), known: Known, left: Left, changes: &[Change]) -> Res<bool> {
        let mut is_new = false;
        for (obj, piece) in left.in_rooms {
            is_new |= self.may_be_there(path, (start, end), known, obj, piece)?;
        }
        for piece in left.in_registers {
            let all = self.from_before(&start.memory, &end.memory, known, piece);
            is_new |= self.lose_all(path, &all)?;
        }
        // What's given back is gone. But where nothing is known any more, everything may still stand
        for change in changes {
            let Change::All(obj) = *change else { continue };
            for piece in path.memory.peek(obj).map_or(vec![], |one| path.memory.content(one)) {
                let all = self.from_before(&path.memory, &path.memory, known, piece);
                is_new |= self.may_be_in(path, known, obj, piece, all)?;
            }
        }
        Ok(is_new)
    }

    fn may_be_there(&mut self, path: &mut Path, (start, end): (&Path, &Path), known: Known, obj: Obj, piece: Piece) -> Res<bool> {
        let all = self.from_before(&start.memory, &end.memory, known, piece);
        self.may_be_in(path, known, obj, piece, all)
    }

    fn may_be_in(&mut self, path: &mut Path, known: Known, obj: Obj, piece: Piece, all: Vec<Atom>) -> Res<bool> {
        if path.memory.peek(obj).is_none_or(|one| one.access != Access::Alone) {
            return self.lose_all(path, &all);
        }
        let object = path.memory.change(obj).unwrap();
        let mut may_have = |one: Piece| if known.tries < MOVES_ON { object.may_have(one) } else { object.may_have_on(one) };
        Ok(all.into_iter().fold(false, |is_new, val| may_have(Piece { val, ..piece }) || is_new))
    }

    /// Others may have these from now on. True if they didn't before.
    fn lose_all(&mut self, path: &mut Path, all: &[Atom]) -> Res<bool> {
        let mut is_new = false;
        for &one in all {
            is_new |= match one {
                Atom::Ptr(obj, _) => path.memory.peek(obj).is_some_and(|one| one.access == Access::Alone),
                Atom::Later(source) => !path.memory.is_open(source),
                Atom::Num(_) | Atom::Code(_) | Atom::Handed(_) | Atom::Junk => false,
            };
            self.lose_one(&mut path.memory, one)?;
        }
        Ok(is_new)
    }

    /// What a value leads to, as far as it was there before the loop. What has only come up since has no place in the next round, so that's about what lies
    /// behind it. Nothing others have already is in there: nobody can lose that.
    fn from_before(&mut self, start: &Memory, now: &Memory, known: Known, piece: Piece) -> Vec<Atom> {
        let (mut found, mut todo) = (vec![], vec![piece.val]);
        let (mut seen, mut seen_sources) = (FxHashSet::default(), FxHashSet::default());
        let zero = self.terms.number(0, 64);
        while let Some(one) = todo.pop() {
            work::spend(1);
            match one {
                Atom::Ptr(..) | Atom::Num(_) => {
                    found.extend(self.codes_in(one).map(Atom::Code));
                    for obj in self.objects_in(one).into_iter().filter(|one| seen.insert(*one)) {
                        match start.peek(obj).filter(|_| obj.at() < known.objects) {
                            // Something constant, such as a table with functions in it
                            _ if obj.is_global() => found.push(Atom::Ptr(obj, zero)),
                            Some(object) if object.access != Access::Alone => {}
                            Some(_) => found.push(Atom::Ptr(obj, zero)),
                            None => todo.extend(now.peek(obj).into_iter().flat_map(|one| now.content(one)).map(|one| one.val)),
                        }
                    }
                }
                Atom::Code(_) => found.push(one),
                Atom::Later(source) if seen_sources.insert(source) => {
                    if let Some(parts) = start.found_in(source).or(now.found_in(source)) {
                        todo.extend(parts.iter().map(|one| one.val));
                    }
                    if !start.is_open(source) && has_own(&self.eyes.here(self.about(source).unit), self.about(source).ty) {
                        match self.known_from(source, known.unknowns) {
                            Some((known, true)) => found.push(Atom::Later(known)),
                            // One of several, and nobody knows which. So it may be any of them
                            Some((known, false)) => todo.push(Atom::Later(known)),
                            None => {}
                        }
                    }
                }
                // Whoever has handed in a function answers for it
                Atom::Later(_) | Atom::Handed(_) | Atom::Junk => {}
            }
        }
        found
    }

    /// Where something from outside comes from, as far up as it was there when there were only so many unknown things. The second answer: is that the thing itself?
    /// None: it has come up since.
    fn known_from(&self, source: Source, unknowns: u32) -> Option<(Source, bool)> {
        let (mut known, mut one) = (source, source);
        loop {
            work::spend(1);
            let about = self.about(one);
            match about.way {
                Way::Unknown(number, _) if number > unknowns => return None,
                Way::At(place) if self.terms.value(place).is_none() => {
                    // For an element of a list, that's the list
                    let above = about.from?;
                    known = if matches!(self.about(above).way, Way::Behind | Way::Unknown(..)) { self.about(above).from? } else { above };
                }
                Way::Input(_) | Way::Unknown(..) | Way::Field(..) | Way::At(_) | Way::Behind => {}
            }
            let Some(above) = about.from else { return Some((known, known == source)) };
            one = above;
        }
    }

    fn guessed(&mut self, guess: &Guess, values: &[Option<Term>]) -> Term {
        let of = |at: usize| values.get(at).copied().flatten();
        if let Guess::Together(at, other, from, other_from, times) = *guess && let (Some(one), Some(other)) = (of(at), of(other)) {
            let should = self.with(one, from, other_from, times);
            return match self.terms.difference(&[other], &[should]) {
                Some(0) => self.terms.yes(),
                Some(_) => self.terms.no(),
                None => self.terms.equal(other, should),
            };
        }
        let terms = &mut self.terms;
        let result = match *guess {
            Guess::AtMost(at, most, with_sign) => of(at).map(|one| terms.at_most(one, most, with_sign)),
            Guess::AtLeast(at, least, with_sign) => of(at).map(|one| terms.at_most(least, one, with_sign)),
            Guess::Below(at, limit) => of(at).map(|one| terms.less(one, limit, false)),
            Guess::Steps(at, from, ..) => of(at).map(|one| terms.equal(one, from)), // that's how it begins
            Guess::Together(..) => None,
            Guess::InOrder(at, other) => of(at).zip(of(other)).map(|(one, other)| terms.at_most(one, other, false)),
            Guess::SetTo(..) => None, // see `is_still_so`
        };
        // A guess about something that isn't a number any more is wrong
        result.unwrap_or(self.terms.no())
    }

    /// Everything that could be true each time and is true before.
    fn guesses(&mut self, path: &Path, changes: &[Change], back: &[Path], first: &[Option<Term>], begun: &[Option<Term>]) -> Res<Vec<Guess>> {
        let mut found = vec![];
        let numbers: Vec<(u8, u128)> = self.terms.numbers();
        // Numbers that stay the same meanwhile: lengths, limits
        let mut limits: Vec<Term> = vec![];
        for obj in path.memory.all() {
            let Some(object) = path.memory.peek(obj) else { continue };
            limits.push(object.size);
            limits.extend(object.pieces.iter().filter_map(|one| if let Atom::Num(bits) | Atom::Ptr(_, bits) = one.val { Some(bits) } else { None }));
        }
        limits.extend(path.frames.last().unwrap().registers.iter().filter_map(|one| if let Value::One(Atom::Num(bits) | Atom::Ptr(_, bits)) = one { Some(*bits) } else { None }));
        limits.retain(|&one| self.terms.value(one).is_none());
        limits.sort();
        limits.dedup();
        limits.truncate(40);
        for (at, value) in first.iter().enumerate() {
            let Some(value) = *value else { continue };
            let width = self.terms.width(value);
            let range = path.memory.facts.range(&mut self.terms, value);
            let (low, high) = (self.terms.number(range.low, width), self.terms.number(range.high, width));
            let (low_s, high_s) = (self.terms.number(range.low_s as u128, width), self.terms.number(range.high_s as u128, width));
            found.extend([Guess::AtLeast(at, low, false), Guess::AtMost(at, high, false), Guess::AtLeast(at, low_s, true), Guess::AtMost(at, high_s, true)]);
            if let Some(size) = self.moves_in(path, &changes[at]) {
                found.extend([Guess::AtMost(at, size, false), Guess::Below(at, size)]);
            }
            for &(of, number) in numbers.iter().filter(|one| one.0 <= width) {
                for number in [number, number.wrapping_add(1), number.wrapping_sub(1)] {
                    if of < width && number > mask(of) {
                        continue;
                    }
                    let number = self.terms.number(number, width);
                    found.extend([Guess::AtMost(at, number, false), Guess::AtMost(at, number, true), Guess::AtLeast(at, number, false), Guess::AtLeast(at, number, true)]);
                }
            }
            for &limit in limits.iter().filter(|&&one| self.terms.width(one) == width) {
                found.extend([Guess::AtMost(at, limit, false), Guess::Below(at, limit), Guess::AtLeast(at, limit, false)]);
            }
            for (other, more) in first.iter().enumerate().filter(|one| one.0 != at) {
                if more.is_some_and(|one| self.terms.width(one) == width) {
                    found.push(Guess::InOrder(at, other));
                }
            }
        }
        // How far do they move at once?
        if let Some(end) = back.first() {
            let after = self.values(&mut end.clone(), changes)?;
            // `after` is written in terms of the unknown values that it started with, so the difference is often a plain number
            let far: Vec<Option<u128>> = std::iter::zip(&after, begun).map(|(after, before)| self.terms.difference(&[(*after)?], &[(*before)?])).collect();
            for (at, step) in far.iter().enumerate() {
                let (Some(step), Some(from)) = (*step, first[at]) else { continue };
                let width = self.terms.width(from);
                let size = if step > mask(width) / 2 { step.wrapping_neg() & mask(width) } else { step };
                if size > 1 {
                    found.push(Guess::Steps(at, from, size, step != size));
                }
                for (other, other_step) in far.iter().enumerate().filter(|one| one.0 != at) {
                    let (Some(other_step), Some(other_from)) = (*other_step, first[other]) else { continue };
                    if step != 0 && self.terms.width(other_from) == width && (other_step % step == 0 || step == mask(width)) {
                        let times = if step == mask(width) { other_step.wrapping_neg() & step } else { other_step / step };
                        found.push(Guess::Together(at, other, from, other_from, times));
                    }
                }
            }
        }
        let mut seen = vec![];
        for guess in found {
            if seen.contains(&guess) {
                continue;
            }
            let is_so = self.guessed(&guess, first);
            if path.memory.facts.decide(&mut self.terms, is_so) == Some(true) {
                seen.push(guess);
            }
        }
        Ok(seen)
    }

    /// The size of the object that an address moves in.
    fn moves_in(&self, path: &Path, change: &Change) -> Option<Term> {
        let atom = match change {
            Change::Moves(obj, at) => path.memory.peek(*obj)?.pieces.iter().find(|one| one.at == *at)?.val,
            Change::RegisterMoves(reg) => Self::register(path, *reg),
            // any other: then there's no guess about it
            _ => return None,
        };
        let Atom::Ptr(to, _) = atom else { return None };
        self.object(&path.memory, to).ok().map(|one| one.size)
    }
}

#[cfg(test)]
mod tests {
    use super::{Change, Obj, Reg, add};

    /// Whatever was found to change is still unknown in the end, in whichever order that came up.
    #[test]
    fn no_change_gets_lost() {
        let all: Vec<Change> = [1, 2, 4, 8].into_iter().flat_map(|size| (0..=16 - size).map(move |at| Change::Number(Obj::own(0), at, size))).chain([
            Change::Unset(Obj::own(0), 4, 4), Change::Unset(Obj::own(0), 5, 1), Change::Moves(Obj::own(1), 0), Change::Elsewhere(Obj::own(1), 0), Change::Moves(Obj::own(1), 8), Change::All(Obj::own(0)), Change::All(Obj::own(1)), Change::Gone(Obj::own(0)), Change::Turns, Change::Register(Reg::new(3)),
        ]).collect();
        // What does it say about each byte? The more, the less is known
        let known = |changes: &[Change], obj: usize, at: u64| {
            let is_here = |one: &&Change| one.room().is_some_and(|room| room.0 == Obj::own(obj) && room.1.is_none_or(|one| (one.0..one.1).contains(&at)));
            changes.iter().filter(is_here).map(|one| match one {
                Change::Gone(_) => 4,
                Change::All(_) => 3,
                Change::Unset(..) | Change::Elsewhere(..) => 2,
                Change::Register(_) | Change::RegisterMoves(_) | Change::Number(..) | Change::Moves(..) | Change::Turns => 1,
            }).max().unwrap_or(0)
        };
        let mut random = 1u64;
        for _ in 0..20_000 {
            let mut changes = vec![];
            let mut news = vec![];
            for _ in 0..4 {
                random = random.wrapping_mul(0x5851_F42D_4C95_7F2D).wrapping_add(0x1405_7B7E_F767_814F);
                let new = all[(random >> 33) as usize % all.len()];
                add(&mut changes, new).unwrap();
                news.push(new);
                for (obj, at) in (0..2).flat_map(|obj| (0..16).map(move |at| (obj, at))) {
                    assert!(known(&changes, obj, at) >= known(&news, obj, at), "{news:?} gives {changes:?}");
                }
                assert!(new.room().is_some() || changes.contains(&new));
            }
        }
    }
}
