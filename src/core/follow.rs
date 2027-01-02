//! Follows the values through one function, for the search for needs: what may each register hold, what lies in the rooms, who has them, and what gets called? NOTES.md says
//! what that rests on. `calls.rs` has the calls.
//!
//! It goes through the blocks in the order in which the program does, and again as long as something comes up that somebody has already looked for. What a step does that
//! isn't written down here can't happen: each `match` names everything there is, so that something new doesn't compile.

use super::calls::{Heap, Memory};
use super::effects::{Arg, Args, By, Call, Effects, Held, MOST_QUESTIONS, Question, Telling, Turns, mark};
use super::form::{Big, BlockId, CAUGHT, Compare, End, Jump, Kind, Math, OWN_ERROR, Part, Reg, Thrown, Turn, Type, TypeId, Unit, Val, What, Who};
use super::gate::{Asks, Body};
use super::program::Fun;
use super::rooms::{ANYBODY, How, Lies, Now, Piece, Room, Rooms, number};
use super::values::{ANY_SIZE, Atom, COUNTED, GIVEN, MADE, NEW, Off, PLAIN, SMALL, STEADY, STRANGE, Set, Sets, ZERO, gcd, up_to_limit};
use rustc_hash::{FxHashMap, FxHashSet};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Why a function may call something that nobody here knows.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Verdict {
    /// It comes from a place that others may change.
    pub is_strange: bool,
    /// It hands a function to somebody in the library, and nobody has said what becomes of it. See `Outside::code_is_open`.
    pub is_unsaid: bool,
    /// Out of a constant table of a function of the project, that another one has got.
    pub is_table: bool,
    /// It has to do with something that it was handed. Whoever calls it knows more.
    pub is_handed: bool,
    /// Nobody could follow it to the end.
    pub is_much: bool,
}

impl Verdict {
    pub fn bits(self) -> u8 {
        let Verdict { is_strange, is_unsaid, is_table, is_handed, is_much } = self;
        [is_strange, is_unsaid, is_table, is_handed, is_much].iter().rev().fold(0, |all, one| all << 1 | *one as u8)
    }

    pub fn of_bits(bits: u8) -> Verdict {
        let at = |bit: u8| bits >> bit & 1 != 0;
        Verdict { is_strange: at(0), is_unsaid: at(1), is_table: at(2), is_handed: at(3), is_much: at(4) }
    }
}

impl std::fmt::Debug for Verdict {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let all = [(self.is_strange, " STRANGE"), (self.is_unsaid, " UNSAID"), (self.is_table, " TABLE"), (self.is_handed, " HANDED"), (self.is_much, " MUCH")];
        all.iter().filter(|one| one.0).try_for_each(|one| f.write_str(one.1))
    }
}

/// How often somebody goes through one function, before it's too much.
const MOST_PASSES: u32 = 40;
/// So much work for one function, see `Sets::work`: first with everything kept apart that can be, and then with less of that. It's about 100 for each microsecond.
const MOST_WORK: [u64; 2] = [10_000_000, 40_000_000];
/// The limit gets looked at between two steps. But a single one can go through thousands of rooms again and again: one of `serde_json` was still at it after 13 minutes, and the whole project waited for that. So with this many times as much, it's over in
/// the middle of a step. Nobody else gets another answer by that: a function with that much is open anyway.
const AT_MOST: u64 = 4;

/// The way to a call of a call, and so on.
pub struct Way {
    pub above: u32,
    pub mark: u64,
    pub target: u64,
    /// The same number for the same way each time.
    pub key: u64,
}

/// The numbers of ways that aren't a step of this function begin here.
pub const FURTHER: u32 = 1 << 31;

pub struct Follow<'a> {
    pub rooms: Rooms<'a>,
    pub asks: &'a Asks<'a>,
    /// What's known if the table's words count for every function of the library that has some. `None`: then that's what gets found out right now.
    pub has_words_of: bool,
    /// Do those words count here? Otherwise it's the library's own code. So it is for whatever somebody without a body calls, and in everything that's called from there.
    pub by_words: bool,
    /// The step that it's at has come out of the library, see `within.rs`.
    pub is_inside: bool,
    /// What's known so far about those in the same circle.
    pub circle: FxHashMap<Fun, Vec<Arc<Effects>>>,
    /// They have been looked at often enough. Somebody who calls himself with `p + 1` gets further each time, so from now on that's any number of steps at once.
    pub goes_far: bool,
    /// They take too much work with everything kept apart, see `Rooms::is_coarse`.
    pub is_coarse: bool,
    /// How much work has it been so far, for all of them?
    pub spent: u64,
    pub fun: Fun,
    pub function: Body<'a>,
    held: Vec<Held>,
    /// Numbers that are always the same.
    exact: Vec<Option<u64>>,
    starts: Vec<Option<Now>>,
    /// The blocks as the program goes through them, and where each one is in there.
    order: Vec<BlockId>,
    places: Vec<u32>,
    first: Vec<u32>,
    at: u32,
    again: bool,
    pub ways: Vec<Way>,
    pub ways_at: FxHashMap<(u32, u64, u64), u32>,
    /// Those that get called right now, with the way that they're on, and what's known about each of them from before.
    pub active: Vec<(u32, u64)>,
    pub memory: FxHashMap<(u32, u64), Memory>,
    /// The function that gets called directly is one of the project's.
    pub to_ours: bool,
    pub calls: Vec<(u32, Call)>,
    /// By their way: where they stand in `calls`.
    pub noted: FxHashMap<u32, usize>,
    /// What others may have got and done at any point of this function. Whatever runs at some time later on may find it like that.
    pub ever: Now,
    pub uses_ever: bool,
    /// The bits of a function have got known in here. So an address that somebody has made of a number (`MADE`) may be that of a function.
    pub knows_code: bool,
    /// See `Effects::is_twice`.
    pub is_twice: bool,
    /// What gets called right now runs at any time from now on.
    pub is_later: bool,
    /// It gets looked at like that, now or right afterwards.
    pub goes_on: bool,
    /// Somebody turned up who starts something that goes on. Whoever called him has to look at that.
    pub starts_more: bool,
    /// Those without a body who call whatever they can get at right now, one in the other.
    pub heaps: Vec<Heap>,
    back: Option<Now>,
    crash: Option<Now>,
    gives: Held,
    throws: Set,
    pub shown: Set,
    pub indexes: (Set, Set),
    /// See `compares`. By the step that asks, or by the call in which somebody asks.
    questions: BTreeMap<(u32, u32), Question>,
    /// See `Function::looks`, and which address each of them was made of.
    looks: FxHashMap<Reg, Set>,
    /// Of these numbers, somebody asks for the lowest bits (`n & 1`).
    asked_low: FxHashSet<Reg>,
    /// Those of them that have been made of an address, and of which address. So far nobody has asked for anything but bits that are always the same there, and that says nothing about where it lies. Any other use, and
    /// the address is known to everybody. That's the only thing that one may do with such a number.
    masked: FxHashMap<Reg, Set>,
    /// See `low_zeros`. Empty: nobody has asked for it yet.
    zeros: Vec<u8>,
    pub verdict: Verdict,
    /// How many calls have been looked at.
    pub work: u32,
    /// For each part of each input: the type of the whole input, and where in there the part lies. `None` in the second one: it's the address of the whole.
    types: Vec<Option<(TypeId, Option<u64>)>>,
    may_lead: FxHashMap<u32, bool>,
    /// `HOLDS_FOLLOW=name` prints what's known behind each step of the functions with this in their name.
    explains: Option<String>,
    pub is_shown: bool,
    pub shows_sizes: bool,
}

/// Which values an address leads to, as far as a type says it.
#[derive(Clone, Copy, PartialEq)]
enum Is {
    Type(TypeId),
    /// The address of one or many of these.
    Address(TypeId),
    /// Nobody knows what it is, but the type says that there's no function in there, however far somebody goes.
    Harmless,
}

/// So many of the lowest bits of each register are surely 0, up to three of them.
fn low_zeros(function: Body) -> Vec<u8> {
    let mut all = vec![3; function.registers as usize];
    function.params.iter().for_each(|one| all[one.0.at()] = 0);
    loop {
        let old = all.clone();
        for block in function.blocks {
            for step in &block.steps {
                let of = |one: &Val| zeros_of(one, &all);
                let many = match &step.what {
                    What::Math { op: Math::Mul, a, b, .. } => of(a) + of(b),
                    What::Math { op: Math::Shl, a, b: Val::Num(by, _), .. } => of(a) + (*by).min(3) as u8,
                    What::Math { op: Math::Add | Math::Sub | Math::Or | Math::Xor, a, b, .. } => of(a).min(of(b)),
                    What::Math { op: Math::And, a, b, .. } => of(a).max(of(b)),
                    What::Choose { yes, no, .. } => of(yes).min(of(no)),
                    What::Turn { how: Turn::Cut | Turn::WiderU | Turn::WiderS, into: Kind::Num(8..), a, .. } | What::Turn { how: Turn::Same, into: Kind::Num(_), a, .. } => of(a),
                    // any other: nothing is known about its lowest bits
                    _ => 0,
                };
                if let Some(to) = super::needs::written(&step.what) {
                    all[to.at()] = all[to.at()].min(many);
                }
            }
            let mut goes = |jump: &Jump| {
                for ((to, _), val) in function.blocks[jump.to.at()].params.iter().zip(&jump.with) {
                    all[to.at()] = all[to.at()].min(zeros_of(val, &all));
                }
            };
            match &block.end {
                End::Goto(jump) => goes(jump),
                End::If { yes, no, .. } => [yes, no].into_iter().for_each(goes),
                End::Switch { cases, other, .. } => cases.iter().map(|one| &one.1).chain([other]).for_each(goes),
                End::Give(_) | End::Crash(..) | End::Never => {}
            }
            block.steps.iter().filter_map(|step| step.what.if_crash()).for_each(|jump| {
                for ((to, _), val) in function.blocks[jump.to.at()].params.iter().zip(&jump.with) {
                    all[to.at()] = all[to.at()].min(zeros_of(val, &all));
                }
            });
        }
        if all == old {
            return all;
        }
    }
}

fn regs_in(val: &Val, into: &mut Vec<Reg>) {
    match val {
        Val::Reg(one) => into.push(*one),
        Val::Many(all) => all.iter().for_each(|one| regs_in(one, into)),
        Val::Num(..) | Val::Float(..) | Val::Sym(..) | Val::Undefined(_) | Val::Unknown(..) => {}
    }
}

fn zeros_of(val: &Val, all: &[u8]) -> u8 {
    match val {
        Val::Reg(reg) => all[reg.at()],
        Val::Num(one, _) => one.trailing_zeros().min(3) as u8,
        // any other: nothing is known about its lowest bits
        _ => 0,
    }
}

fn has_address(kind: &Kind) -> bool {
    let mut has = false;
    kinds_in(kind, &mut |one| has |= *one == Kind::Address);
    has
}

pub fn leaves(kind: &Kind) -> usize {
    let mut many = 0;
    kinds_in(kind, &mut |_| many += 1);
    many
}

/// The parts of it, one after the other.
pub fn kinds_in(kind: &Kind, see: &mut impl FnMut(&Kind)) {
    match kind {
        Kind::Nothing | Kind::Num(_) | Kind::Float(_) | Kind::Address => see(kind),
        Kind::Many(all, _) => all.iter().for_each(|one| kinds_in(&one.1, see)),
    }
}

pub fn flat(one: &Held, into: &mut Vec<Set>) {
    match one {
        Held::One(one) => into.push(*one),
        Held::Many(all) => all.iter().for_each(|one| flat(one, into)),
    }
}

fn next_of(function: Body, block: usize, see: &mut impl FnMut(BlockId)) {
    let block = &function.blocks[block];
    match &block.end {
        End::Goto(jump) => see(jump.to),
        End::If { when: _, yes, no } => {
            see(yes.to);
            see(no.to);
        }
        End::Switch { on: _, bits: _, cases, other } => {
            cases.iter().for_each(|one| see(one.1.to));
            see(other.to);
        }
        End::Give(_) | End::Crash(..) | End::Never => {}
    }
    for step in &block.steps {
        if let Some(jump) = step.what.if_crash() {
            see(jump.to);
        }
    }
}

impl<'a> Follow<'a> {
    pub fn new(asks: &'a Asks<'a>, is_second: bool, first: Fun) -> Self {
        Follow {
            rooms: Rooms::new(asks),
            asks,
            has_words_of: is_second,
            by_words: !is_second,
            is_inside: false,
            circle: FxHashMap::default(),
            goes_far: false,
            is_coarse: false,
            spent: 0,
            fun: first,
            function: asks.body(first),
            held: vec![],
            exact: vec![],
            starts: vec![],
            order: vec![],
            places: vec![],
            first: vec![],
            at: 0,
            again: false,
            ways: vec![],
            ways_at: FxHashMap::default(),
            active: vec![],
            memory: FxHashMap::default(),
            to_ours: false,
            calls: vec![],
            noted: FxHashMap::default(),
            ever: Now::default(),
            uses_ever: false,
            knows_code: false,
            is_twice: false,
            is_later: false,
            goes_on: false,
            starts_more: false,
            heaps: vec![],
            back: None,
            crash: None,
            gives: Held::default(),
            throws: NEW,
            shown: NEW,
            indexes: (NEW, NEW),
            questions: BTreeMap::new(),
            looks: FxHashMap::default(),
            asked_low: FxHashSet::default(),
            masked: FxHashMap::default(),
            zeros: vec![],
            verdict: Verdict::default(),
            work: 0,
            types: vec![],
            may_lead: FxHashMap::default(),
            explains: std::env::var("HOLDS_FOLLOW").ok(),
            is_shown: false,
            shows_sizes: std::env::var_os("HOLDS_SIZES").is_some(),
        }
    }

    /// What this function does, and whether it calls something that nobody knows. If that's too much, it's done once more with fewer things kept apart. If that's too much as well, nobody
    /// knows what it does.
    pub fn follow(&mut self, fun: Fun) -> (Effects, Verdict) {
        if !self.is_coarse && !super::counts::only_coarse() {
            let found = self.follow_once(fun, false);
            if !found.1.is_much {
                return found;
            }
        }
        self.follow_once(fun, true)
    }

    fn follow_once(&mut self, fun: Fun, is_coarse: bool) -> (Effects, Verdict) {
        let most = MOST_WORK[is_coarse as usize];
        self.rooms.sets.limit(AT_MOST * most);
        let found = up_to_limit(|| self.follow_to_the_end(fun, is_coarse));
        self.rooms.sets.limit(u64::MAX);
        found.unwrap_or_else(|| {
            self.spent += self.rooms.sets.spent();
            self.verdict.is_much = true;
            super::counts::followed(fun, is_coarse, self.rooms.sets.spent(), 0, self.rooms.passes(), self.verdict, false, (0, 0), self.work, None, 0);
            (Self::anything(), self.verdict)
        })
    }

    /// Everybody who leans on it is open, so it doesn't matter what's in here.
    fn anything() -> Effects {
        Effects { gives: Some(Held::One(Sets::marks(STRANGE))), throws: Some(Sets::marks(STRANGE)), turns: Turns { back: true, crash: true, ever: true }, ..Effects::default() }
    }

    fn follow_to_the_end(&mut self, fun: Fun, is_coarse: bool) -> (Effects, Verdict) {
        let began = std::time::Instant::now();
        let cpu = super::counts::cpu();
        (self.rooms.is_coarse, self.rooms.most_work) = (is_coarse, MOST_WORK[is_coarse as usize]);
        self.begin(fun);
        for pass in 1.. {
            self.again = false;
            self.rooms.start_pass();
            (self.back, self.crash, self.gives, self.throws) = (None, None, Held::default(), NEW);
            self.verdict = Verdict::default();
            if self.is_shown {
                eprintln!("==== pass {pass} of {}", self.asks.shown_fun(self.fun));
            }
            for at in 0..self.order.len() {
                self.at = at as u32;
                let block = self.order[at];
                if self.rooms.is_over() {
                    break;
                }
                if let Some(now) = &self.starts[block.at()] {
                    self.rooms.now = now.clone();
                    self.block(block);
                    let now = std::mem::take(&mut self.rooms.now);
                    self.was_there(&now);
                }
            }
            if self.rooms.is_done || !self.again && !self.rooms.again {
                break;
            }
            if pass >= MOST_PASSES || self.rooms.is_much || self.verdict.is_much {
                self.verdict.is_much = true;
                break;
            }
        }
        self.verdict.is_much |= self.rooms.is_much;
        self.spent += self.rooms.sets.spent();
        let is_unknown = |one: &Call| self.rooms.sets.atoms(one.who).iter().any(|atom| self.rooms.is_open(atom.room));
        self.verdict.is_handed = self.calls.iter().any(|one| is_unknown(&one.1));
        if self.verdict.is_much || self.rooms.is_done {
            if self.shows_sizes && self.verdict.is_much {
                eprintln!("TOO MUCH {:?} us, {} work, {} passes: {}", began.elapsed().as_micros(), self.rooms.sets.spent(), self.rooms.passes(), self.asks.shown_fun(self.fun));
            }
            super::counts::followed(fun, is_coarse, self.rooms.sets.spent(), super::counts::cpu() - cpu, self.rooms.passes(), self.verdict, self.rooms.is_done, self.rooms.sizes(), self.work, None, 0);
            return (Self::anything(), self.verdict);
        }
        let questions = self.all_questions();
        let ends = [self.back.as_mut(), self.crash.as_mut(), Some(&mut self.ever)];
        ends.into_iter().flatten().for_each(|one| one.settle(&self.rooms.sets));
        let marks = |room: Room| match room {
            Room::Made(way, which) => self.mark_of(way, Some(which)),
            Room::Own(step) => mark((self.asks.id(fun), step)),
            Room::World | Room::Numbers | Room::Steady | Room::Anywhere | Room::Code(..) | Room::Name(..) | Room::Constant(_) => 0,
            Room::In(_) | Room::Behind(..) | Room::Each(..) | Room::Far(_) | Room::Answer(..) | Room::Thrown(_) | Room::Theirs | Room::Apart(..) => 0,
        };
        let back = self.back.as_ref().map(|now| (now, &self.gives));
        let crash = self.crash.as_ref().map(|now| (now, self.throws));
        let mut effects = Telling::new(&self.rooms, marks).finish(&self.calls, back, crash, &self.ever, self.shown, self.indexes, &questions, self.is_twice);
        effects.is_by_words = !self.has_words_of;
        if self.shows_sizes {
            let (own, open) = self.rooms.sizes();
            eprintln!("SIZE {:?} us, {} work, {} passes, {own} own, {open} open, {} calls, {} told, {} noted: {}", began.elapsed().as_micros(), self.rooms.sets.spent(), self.rooms.passes(), self.work, effects.rooms.len(), effects.calls.len(), self.asks.shown_fun(self.fun));
        }
        super::counts::followed(fun, is_coarse, self.rooms.sets.spent(), super::counts::cpu() - cpu, self.rooms.passes(), self.verdict, self.rooms.is_done, self.rooms.sizes(), self.work, Some(&effects), self.calls.iter().filter(|one| one.1.is_later).count());
        if self.is_shown {
            eprintln!("{}: {}\n{:?}", self.asks.shown_fun(self.fun), effects.text(), self.verdict);
        }
        (effects, self.verdict)
    }

    pub fn text(&self, held: &Held) -> String {
        match held {
            Held::One(one) => self.rooms.text(*one),
            Held::Many(all) => format!("({})", all.iter().map(|one| self.text(one)).collect::<Vec<_>>().join(", ")),
        }
    }

    fn begin(&mut self, fun: Fun) {
        self.rooms.clear();
        self.fun = fun;
        self.function = self.asks.body(fun);
        self.is_shown = self.explains.as_ref().is_some_and(|one| self.asks.shown_fun(self.fun).contains(one));
        let blocks = self.function.blocks.len();
        self.held.clear();
        self.held.resize(self.function.registers as usize, Held::default());
        self.exact.clear();
        self.exact.resize(self.function.registers as usize, None);
        self.starts.clear();
        self.starts.resize(blocks, None);
        self.ways.clear();
        self.ways_at.clear();
        self.active.clear();
        self.memory.clear();
        self.heaps.clear();
        self.calls.clear();
        self.noted.clear();
        (self.ever, self.uses_ever, self.is_twice, self.is_later, self.goes_on, self.starts_more) = (Now::default(), false, false, false, false, false);
        self.knows_code = false;
        self.may_lead.clear();
        (self.shown, self.indexes, self.work) = (NEW, (NEW, NEW), 0);
        self.questions.clear();
        // Which block comes when: each one after all that lead to it, apart from circles
        self.order.clear();
        self.places.clear();
        self.places.resize(blocks, u32::MAX);
        let mut todo = if blocks == 0 { vec![] } else { vec![(BlockId::new(0), false)] };
        while let Some((block, is_done)) = todo.pop() {
            if is_done {
                self.order.push(block);
            } else if self.places[block.at()] == u32::MAX {
                self.places[block.at()] = 0;
                todo.push((block, true));
                next_of(self.function, block.at(), &mut |next| todo.push((next, false)));
            }
        }
        self.order.reverse();
        self.order.iter().zip(0..).for_each(|(block, at)| self.places[block.at()] = at);
        self.first.clear();
        let mut many = 0;
        for block in self.function.blocks {
            self.first.push(many);
            many += block.steps.len() as u32;
        }
        self.zeros.clear();
        self.masked.clear();
        self.asked_low.clear();
        if !self.stays() {
            for step in self.function.blocks.iter().flat_map(|one| &one.steps) {
                if let What::Math { op: Math::And, bits: 64, a: Val::Reg(one), b: Val::Num(0..=7, _), .. }
                | What::Math { op: Math::And, bits: 64, a: Val::Num(0..=7, _), b: Val::Reg(one), .. }
                | What::Turn { how: Turn::Cut, into: Kind::Num(1..=3), a: Val::Reg(one), .. } = &step.what
                {
                    self.asked_low.insert(*one);
                }
            }
        }
        self.looks = self.function.looks.iter().map(|one| (*one, NEW)).collect();
        let mut slot = 0;
        self.types.clear();
        for (at, (reg, kind)) in self.function.params.iter().enumerate() {
            let held = self.input(kind, &mut slot);
            self.held[reg.at()] = held;
            kinds_in(kind, &mut |one| self.rooms.numbers_in.push(matches!(one, Kind::Num(_) | Kind::Float(_))));
            let part = self.function.inputs.iter().flatten().find_map(|input| {
                input.parts.iter().find_map(|part| match part {
                    Part::Loaded(param, from) if *param as usize == at => Some((input.ty, Some(*from))),
                    Part::Address(param) if *param as usize == at => Some((input.ty, None)),
                    Part::Loaded(..) | Part::Address(_) => None,
                })
            });
            let mut places = vec![];
            places_in(kind, 0, &mut places);
            self.types.extend(places.iter().map(|place| part.map(|(ty, from)| (ty, from.map(|from| from + place)))));
        }
        if blocks > 0 {
            self.starts[0] = Some(Now::default());
        }
    }

    /// An input, with a number for each part of it.
    fn input(&mut self, kind: &Kind, slot: &mut u32) -> Held {
        if let Kind::Many(all, _) = kind {
            return Held::Many(all.iter().map(|one| self.input(&one.1, slot)).collect());
        }
        *slot += 1;
        self.part(kind, |_| Room::In(*slot - 1))
    }

    /// A value that only somebody else knows, or nobody.
    pub fn shape(&mut self, kind: &Kind, leaf: &mut impl FnMut(&mut Self, &Kind) -> Set) -> Held {
        match kind {
            Kind::Many(all, _) => Held::Many(all.iter().map(|one| self.shape(&one.1, leaf)).collect()),
            Kind::Nothing => Held::One(Sets::marks(SMALL)),
            Kind::Num(_) | Kind::Float(_) if self.stays() => Held::One(Sets::marks(SMALL)),
            Kind::Num(_) | Kind::Float(_) | Kind::Address => Held::One(leaf(self, kind)),
        }
    }

    /// One part of it, by the room that it leads to. A number may be an address as well, or a part of one.
    pub fn part(&mut self, kind: &Kind, room: impl Fn(&Self) -> Room) -> Held {
        self.shape(kind, &mut |follow, kind| {
            let room = room(follow);
            let off = if matches!(kind, Kind::Address | Kind::Num(64..) | Kind::Float(64)) { Off::START } else { Off::BITS };
            follow.rooms.address(room, off)
        })
    }

    /// In this language, a number is never an address.
    pub fn stays(&self) -> bool {
        self.asks.flags.numbers_stay_numbers
    }

    pub fn is_ours(&self) -> bool {
        self.function.is_ours && !self.is_inside
    }

    pub fn by(&self) -> By {
        if self.is_ours() { By::Ours } else { By::Library }
    }

    fn block(&mut self, block: BlockId) {
        let function = self.function;
        let here = &function.blocks[block.at()];
        for (step, number) in here.steps.iter().zip(self.first[block.at()]..) {
            self.is_inside = super::within::is_inside(step);
            self.uses_masked(&step.what);
            let goes_on = self.step(number, &step.what);
            self.numbers_are_known();
            if self.is_shown {
                let to = super::needs::written(&step.what).map_or(String::new(), |to| self.text(&self.held[to.at()]));
                eprintln!("{block:?}/{number} {:?}\n        {to}{}{:?} out [{}]", step.what, if goes_on { "" } else { " never comes back" }, self.verdict, self.rooms.now.text());
            }
            if !goes_on {
                return;
            }
        }
        if !self.masked.is_empty() {
            let mut used = vec![];
            super::needs::vals_at_end(&here.end, &mut |val| regs_in(val, &mut used));
            self.give_away(&used);
        }
        match &here.end {
            End::Goto(jump) => self.jump(jump),
            End::If { when, yes, no } => match self.decided(when, self.stays()) {
                Some(when) => self.jump(if when != 0 { yes } else { no }),
                None => {
                    self.jump(yes);
                    self.jump(no);
                }
            },
            End::Switch { on, bits: _, cases, other } => match self.exact(on) {
                Some(on) => self.jump(cases.iter().find(|one| one.0 == on as u128).map_or(other, |one| &one.1)),
                None => {
                    cases.iter().for_each(|one| self.jump(&one.1));
                    self.jump(other);
                }
            },
            End::Give(val) => {
                let gives = val.as_ref().map_or(Held::One(Sets::marks(SMALL)), |val| self.val(val));
                self.gives = self.join(&self.gives.clone(), &gives);
                let now = self.rooms.now.clone();
                match &mut self.back {
                    Some(back) => _ = back.join(&now, &mut self.rooms.sets),
                    None => self.back = Some(now),
                }
            }
            End::Crash(_, what) => {
                let throws = match what {
                    Thrown::This(val) => self.whole(val),
                    Thrown::Caught => self.caught(),
                    Thrown::Plain => self.rooms.error(),
                    Thrown::Nothing => return,
                };
                let now = self.rooms.now.clone();
                self.crashes(None, now, throws);
            }
            End::Never => {}
        }
    }

    /// What the last crash has brought along. If there was none, nobody knows what somebody takes it from.
    fn caught(&self) -> Set {
        if self.rooms.now.caught == NEW { Sets::marks(STRANGE) } else { self.rooms.now.caught }
    }

    /// At some point, that's what others have got and done.
    pub fn was_there(&mut self, now: &Now) {
        let is_new = self.ever.join(now, &mut self.rooms.sets);
        self.again |= is_new && self.uses_ever;
    }

    fn jump(&mut self, jump: &Jump) {
        let now = self.rooms.now.clone();
        self.go(jump, now);
    }

    fn go(&mut self, jump: &Jump, now: Now) {
        let to = jump.to.at();
        let mut is_new = match &mut self.starts[to] {
            Some(old) => old.join(&now, &mut self.rooms.sets),
            none => {
                *none = Some(now);
                true
            }
        };
        let function = self.function;
        for ((reg, _), val) in function.blocks[to].params.iter().zip(&jump.with) {
            let more = self.val(val);
            let sum = self.join(&self.held[reg.at()].clone(), &more);
            if sum != self.held[reg.at()] {
                self.held[reg.at()] = sum;
                is_new = true;
            }
        }
        self.again |= is_new && self.places[to] <= self.at;
    }

    /// This step may end with an error of the language, by itself: a sum that's too big, a division by 0, or an address that's null. If somebody in this function catches that, the part for the language writes the check
    /// down as steps of its own. So here it leaves the function, and whoever calls it may catch it.
    fn may_crash(&mut self) {
        let error = self.rooms.error();
        self.throws = self.rooms.sets.grow(self.throws, error);
        match &mut self.crash {
            Some(crash) => _ = crash.join(&self.rooms.now, &mut self.rooms.sets),
            None => self.crash = Some(self.rooms.now.clone()),
        }
    }

    fn may_be_null(&self, at: Set) -> bool {
        self.rooms.sets.flags(at) != 0 || !self.rooms.sets.atoms(at).iter().all(|atom| self.rooms.is_own(atom.room))
    }

    /// It crashes with one of these, and either somebody here catches it, or whoever calls this function.
    pub fn crashes(&mut self, if_crash: Option<&Jump>, mut now: Now, throws: Set) {
        if let Some(jump) = if_crash {
            // In Rust, a function that anybody may have set (`set_hook`) runs before somebody cleans up or catches it
            if self.asks.flags.has_crash_hook {
                now.turn();
            }
            now.caught = self.rooms.sets.and(now.caught, throws);
            return self.go(jump, now);
        }
        self.throws = self.rooms.sets.grow(self.throws, throws);
        match &mut self.crash {
            Some(crash) => _ = crash.join(&now, &mut self.rooms.sets),
            None => self.crash = Some(now),
        }
    }

    /// What it was until now, and what comes on top of that. See `Sets::grow`.
    pub fn join(&mut self, old: &Held, more: &Held) -> Held {
        self.put_together(old, more, Sets::grow)
    }

    /// One of the two.
    pub fn either(&mut self, a: &Held, b: &Held) -> Held {
        self.put_together(a, b, Sets::and)
    }

    fn put_together(&mut self, a: &Held, b: &Held, how: fn(&mut Sets, Set, Set) -> Set) -> Held {
        match (a, b) {
            (Held::One(a), Held::One(b)) => Held::One(how(&mut self.rooms.sets, *a, *b)),
            (Held::Many(a), Held::Many(b)) if a.len() == b.len() => Held::Many(a.iter().zip(b).map(|(a, b)| self.put_together(a, b, how)).collect()),
            (Held::One(NEW), other) | (other, Held::One(NEW)) => other.clone(),
            (Held::One(_) | Held::Many(_), Held::One(_) | Held::Many(_)) => {
                let (a, b) = (self.one(a), self.one(b));
                Held::One(how(&mut self.rooms.sets, a, b))
            }
        }
    }

    /// Everything in there.
    pub fn one(&mut self, held: &Held) -> Set {
        match held {
            Held::One(one) => *one,
            Held::Many(all) => all.iter().fold(NEW, |sum, one| {
                let one = self.one(one);
                self.rooms.sets.and(sum, one)
            }),
        }
    }

    pub fn val(&mut self, val: &Val) -> Held {
        match val {
            Val::Reg(reg) => self.held[reg.at()].clone(),
            Val::Num(one, _) => Held::One(number(*one)),
            Val::Float(one, _) => Held::One(number(*one as u128)),
            Val::Sym(name, plus) => Held::One(self.rooms.symbol(self.fun.0, *name, *plus, false)),
            Val::Many(all) => Held::Many(all.iter().map(|one| self.val(one)).collect()),
            Val::Undefined(kind) => self.shape(kind, &mut |_, _| Sets::marks(SMALL)),
            Val::Unknown(kind, _) => self.shape(kind, &mut |_, _| Sets::marks(STRANGE)),
        }
    }

    fn whole(&mut self, val: &Val) -> Set {
        let held = self.val(val);
        self.one(&held)
    }

    /// The number that it always is.
    pub fn exact(&self, val: &Val) -> Option<u64> {
        match val {
            Val::Num(one, _) => u64::try_from(*one).ok(),
            Val::Reg(reg) => self.exact[reg.at()],
            Val::Float(..) | Val::Sym(..) | Val::Many(_) | Val::Undefined(_) | Val::Unknown(..) => None,
        }
    }

    /// Which way it goes for sure. `is_ours`: no compiler writes a number as a condition there, so a part for a language has done it. To the prover it says by that what really happens, and to this search what may
    /// happen as well, because a function of the library does more than what can be proven about it.
    fn decided(&self, when: &Val, is_ours: bool) -> Option<u64> {
        if is_ours && matches!(when, Val::Num(..)) { None } else { self.exact(when) }
    }

    pub fn set(&mut self, to: Reg, held: Held) {
        self.held[to.at()] = held;
    }

    /// False if it doesn't go on from here.
    fn step(&mut self, number_of_step: u32, what: &'a What) -> bool {
        match what {
            What::Math { to, op, bits, a, b, big } => {
                let is_big = big.crashes() && !matches!(op, Math::And | Math::Or | Math::Xor | Math::Ones | Math::Leading | Math::Reversed);
                let is_by_zero = *big == Big::Wraps && matches!(op, Math::DivU | Math::DivS | Math::RemU | Math::RemS) && self.exact(b).is_none_or(|one| one == 0);
                if is_big || is_by_zero {
                    self.may_crash();
                }
                // What was always the same on the way so far needn't be that any more
                self.exact[to.at()] = self.calculated(*op, *bits, a, b).or_else(|| self.lowest_bits(*op, *bits, a, b));
                if let Some(known) = self.exact[to.at()] {
                    self.set(*to, Held::One(number(known as u128)));
                    return true;
                }
                let made = if self.stays() {
                    Sets::marks(SMALL)
                } else {
                    let (known, one, other) = ((self.exact(a), self.exact(b)), self.whole(a), self.whole(b));
                    // The address of a function or a global can stand here as it is
                    [one, other].into_iter().for_each(|one| self.rooms.becomes_number(one));
                    self.math(*op, *bits, (one, known.0), (other, known.1))
                };
                self.set(*to, Held::One(made));
            }
            What::Compare { to, op, bits, a, b } => {
                self.exact[to.at()] = if let (Some(a), Some(b), ..=64) = (self.exact(a), self.exact(b), *bits) { Some(compare(*op, *bits, a, b) as u64) } else { None };
                if let Some(known) = self.exact[to.at()] {
                    self.set(*to, Held::One(number(known as u128)));
                    return true;
                }
                if *bits == 64 && !self.stays() {
                    let (a, b) = (self.whole(a), self.whole(b));
                    self.compares((number_of_step, 0), a, b, !matches!(op, Compare::Equal | Compare::Differs));
                }
                // Two addresses that get compared stay addresses, and a number has been known since it was made of one
                self.set(*to, Held::One(Sets::marks(SMALL)));
            }
            What::FloatMath { to, op: _, bits: _, a, b } => {
                let (a, b) = (self.whole(a), self.whole(b));
                let both = self.rooms.sets.and(a, b);
                let made = if self.stays() { Sets::marks(SMALL) } else { self.rooms.bits(both) };
                self.set(*to, Held::One(made));
            }
            What::FloatCompare { to, op: _, bits: _, a: _, b: _, or_nan: _ } => {
                self.set(*to, Held::One(Sets::marks(SMALL)));
            }
            What::Turn { to, how, from, into, a } => {
                if let (Turn::Cut, Kind::Num(bits), Kind::Num(many)) = (how, from, into)
                    && let Some(known) = self.cut_to_lowest(*bits, *many, a)
                {
                    self.exact[to.at()] = Some(known);
                    self.set(*to, Held::One(number(known as u128)));
                    return true;
                }
                self.exact[to.at()] = match (how, into) {
                    (Turn::Cut, Kind::Num(bits)) => self.exact(a).map(|one| one & mask(*bits)),
                    (Turn::WiderU, _) => self.exact(a),
                    (Turn::WiderS, Kind::Num(bits @ ..=64)) => if let Kind::Num(old) = from { self.exact(a).map(|one| signed(*old, one) as u64 & mask(*bits)) } else { None },
                    (Turn::Same, Kind::Num(_) | Kind::Address) => self.exact(a),
                    (Turn::Cut | Turn::WiderS | Turn::ToNumU | Turn::ToNumS | Turn::FromNumU | Turn::FromNumS | Turn::ToFloat | Turn::Same | Turn::GetsOut | Turn::GetsRead, _) => None,
                };
                let held = if self.asked_low.contains(to) && (how, from, into) == (&Turn::Same, &Kind::Address, &Kind::Num(64)) && !self.looks.contains_key(to) {
                    let one = self.whole(a);
                    self.masked.insert(*to, one);
                    Held::One(one)
                } else if self.looks.contains_key(to) && !self.stays() {
                    let one = self.whole(a);
                    self.looks.insert(*to, one);
                    // What was no address in the first place stays as it is
                    Held::One(Sets::marks(self.rooms.sets.flags(one) | if self.rooms.sets.many(one) > 0 { COUNTED } else { 0 }))
                } else {
                    self.turned(*how, from, into, a)
                };
                self.set(*to, held);
            }
            What::Choose { to, kind: _, when, yes, no } => {
                // Java says that nobody knows an object if it's of another class. It's still the same one, and it comes from where that comes from
                let is_other = |one: &Val| self.asks.flags.numbers_stay_numbers && matches!(one, Val::Unknown(Kind::Address, _));
                let when = self.decided(when, true);
                self.exact[to.at()] = match when {
                    Some(when) => self.exact(if when != 0 { yes } else { no }),
                    None => self.exact(yes).filter(|one| self.exact(no) == Some(*one)),
                };
                let held = match when {
                    Some(when) => self.val(if when != 0 { yes } else { no }),
                    None if is_other(yes) => self.val(no),
                    None if is_other(no) => self.val(yes),
                    None => {
                        let (yes, no) = (self.val(yes), self.val(no));
                        self.either(&yes, &no)
                    }
                };
                self.set(*to, held);
            }
            What::Pick { to, from, at } => {
                let from = self.val(from);
                let held = self.pick(&from, at);
                self.set(*to, held);
            }
            What::Put { to, into, at, val } => {
                let (into, val) = (self.val(into), self.val(val));
                let held = self.put(into, at, val);
                self.set(*to, held);
            }
            What::Room { to, size, align, is_local, is_zero } => {
                let room = Room::Own(number_of_step);
                let made = if *is_local { self.rooms.local(room) } else { self.rooms.address(room, Off::START) };
                self.rooms.lies_at_multiple(made, u64::from(*align));
                let size = self.exact(size);
                self.rooms.is_as_large_as(made, size);
                if *is_zero {
                    self.rooms.store(made, Off::START, ANY_SIZE, Sets::marks(ZERO));
                }
                self.set(*to, Held::One(made));
            }
            // Whoever still looks there does something that nobody can say anything about
            What::Free { at: _ } => {}
            What::Move { to, from, plus, by, within } => {
                let from = self.whole(from);
                let made = self.further(from, *plus, by, *within);
                self.set(*to, Held::One(made));
            }
            What::Load { to, kind, at, null_crashes, is_head } => {
                let at = self.whole(at);
                if *null_crashes && self.may_be_null(at) {
                    self.may_crash();
                }
                let held = if *is_head && *kind == Kind::Address { Held::One(self.rooms.load(at, Off::START, 8, How::HEAD)) } else { self.load(at, Off::START, kind) };
                self.set(*to, held);
            }
            What::Store { kind, val, at, null_crashes, is_head } => {
                let (at, val) = (self.whole(at), self.val(val));
                if *null_crashes && self.may_be_null(at) {
                    self.may_crash();
                }
                if *is_head && *kind == Kind::Address {
                    let val = self.one(&val);
                    self.rooms.store_head(at, Off::START, 8, val);
                } else {
                    self.store(at, Off::START, kind, &val);
                }
            }
            What::Copy { to, from, size: many, is_apart: _ } => {
                let (size, is_torn) = (self.size(many), self.is_torn(many));
                if size > 0 {
                    let (to, from) = (self.whole(to), self.whole(from));
                    self.rooms.copy(to, Off::START, from, size, None, false, is_torn);
                }
            }
            What::Fill { at, byte, size: many } => {
                let (size, known, is_torn) = (self.size(many), self.exact(byte), self.is_torn(many));
                if size > 0 {
                    let (at, byte) = (self.whole(at), self.whole(byte));
                    let byte = if known == Some(0) { Sets::marks(ZERO) } else { self.rooms.bits(byte) };
                    self.rooms.lay(at, Piece { at: Off::START, size, lies: Lies::Value(byte), fits: false, is_head: false, is_torn });
                }
            }
            What::Call { to, kind, who, args, if_crash } => return self.call(number_of_step, *to, kind, who, args, if_crash.as_ref()),
            What::Unknown { to, kind, why, is_harmless } => {
                let Some(to) = to else {
                    // Either it waits for others, or it does something that nobody knows, and then the function is open for that reason
                    self.rooms.turn();
                    return true;
                };
                if !is_harmless {
                    self.rooms.turn();
                }
                let held = if **why == *CAUGHT {
                    let caught = self.caught();
                    self.shape(kind, &mut |_, kind| if *kind == Kind::Address { caught } else { Sets::marks(COUNTED) })
                } else if **why == *OWN_ERROR {
                    let error = self.rooms.error();
                    self.shape(kind, &mut |_, _| error)
                } else {
                    self.shape(kind, &mut |_, kind| Sets::marks(if *kind == Kind::Address { STRANGE } else { GIVEN }))
                };
                self.set(*to, held);
            }
            What::Assume { is_so: _ } => {}
        }
        true
    }

    fn call(&mut self, step: u32, to: Option<Reg>, kind: &Kind, who: &Who, args: &[(Val, Kind)], if_crash: Option<&Jump>) -> bool {
        let args = Args::Each(args.iter().map(|(val, kind)| Arg { held: self.val(val), kind: kind.clone(), exact: self.exact(val) }).collect());
        let who = match who {
            Who::Known(name) => self.rooms.symbol(self.fun.0, *name, 0, false),
            Who::Value(val) => self.whole(val),
        };
        let done = self.run(step, who, &args, kind, self.by());
        if let Some(now) = &done.ever {
            self.was_there(now);
        }
        if let Some(now) = done.crash {
            self.was_there(&now);
            self.crashes(if_crash, now, done.throws);
        }
        let Some(now) = done.back else { return false };
        self.rooms.now = now;
        if let Some(to) = to {
            self.set(to, done.gives);
        }
        true
    }

    fn size(&self, size: &Val) -> u32 {
        self.exact(size).map_or(ANY_SIZE, |size| u32::try_from(size).unwrap_or(ANY_SIZE))
    }

    /// May so many bytes end in the middle of an address? Nobody knows how many they are, and nobody sees either that it's some number times 8.
    fn is_torn(&mut self, size: &Val) -> bool {
        if self.stays() || self.exact(size).is_some() || super::counts::without(1024) {
            return false;
        }
        if self.zeros.is_empty() {
            self.zeros = low_zeros(self.function);
        }
        zeros_of(size, &self.zeros) < 3
    }

    /// What lies there, as the kind that somebody reads.
    pub fn load(&mut self, at: Set, off: Off, kind: &Kind) -> Held {
        let bytes = |bits: &u8| (*bits as u32).div_ceil(8);
        match kind {
            Kind::Nothing => Held::One(Sets::marks(SMALL)),
            Kind::Num(_) | Kind::Float(_) if self.stays() => Held::One(Sets::marks(SMALL)),
            Kind::Num(bits) | Kind::Float(bits) => {
                Held::One(self.rooms.load(at, off, bytes(bits), How::NUMBER))
            }
            Kind::Address => {
                let found = self.rooms.load(at, off, 8, How::ADDRESS);
                Held::One(self.address_of(found))
            }
            Kind::Many(all, _) => Held::Many(all.iter().map(|(from, kind)| self.load(at, off.plus(*from as i64), kind)).collect()),
        }
    }

    fn store(&mut self, at: Set, off: Off, kind: &Kind, val: &Held) {
        match (kind, val) {
            (Kind::Nothing, _) => {}
            (Kind::Num(_) | Kind::Float(_), _) if self.stays() => {}
            (Kind::Many(all, _), Held::Many(vals)) if all.len() == vals.len() => {
                all.iter().zip(vals).for_each(|((from, kind), val)| self.store(at, off.plus(*from as i64), kind, val));
            }
            (Kind::Num(_) | Kind::Float(_) | Kind::Address | Kind::Many(..), val) => {
                let mut val = self.one(val);
                // An address that's made of what only a caller knows. Who finds it here doesn't know any more how it has come about
                if *kind == Kind::Address && !self.stays() && self.rooms.sets.atoms(val).iter().any(|atom| atom.off.is_bits()) {
                    val = self.rooms.sets.and(val, Sets::marks(MADE));
                }
                let size = u32::try_from(kind.size()).unwrap_or(ANY_SIZE);
                self.rooms.store(at, off, size, val);
            }
        }
    }

    /// Somebody takes these bits for an address. If nobody knows where they come from, nobody knows what lies there.
    pub fn address_of(&mut self, one: Set) -> Set {
        if self.stays() {
            return one;
        }
        let marks = self.rooms.sets.flags(one);
        let made = marks & !(GIVEN | COUNTED) | if marks & GIVEN != 0 { STRANGE } else { 0 } | if marks & COUNTED != 0 { MADE } else { 0 };
        let one = self.rooms.sets.with(one, made);
        self.rooms.taken(one)
    }

    fn pick(&mut self, from: &Held, at: &[u32]) -> Held {
        match (from, at) {
            (one, []) => one.clone(),
            (Held::Many(all), [first, rest @ ..]) if (*first as usize) < all.len() => self.pick(&all[*first as usize], rest),
            // It isn't made of that many parts, so it's any of them
            (one, _) => Held::One(self.one(one)),
        }
    }

    fn put(&mut self, into: Held, at: &[u32], val: Held) -> Held {
        match (into, at) {
            (_, []) => val,
            (Held::Many(mut all), [first, rest @ ..]) if (*first as usize) < all.len() => {
                let first = *first as usize;
                let old = std::mem::take(&mut all[first]);
                all[first] = self.put(old, rest, val);
                Held::Many(all)
            }
            (into, _) => {
                let (into, val) = (self.one(&into), self.one(&val));
                Held::One(self.rooms.sets.and(into, val))
            }
        }
    }

    fn turned(&mut self, how: Turn, from: &Kind, into: &Kind, a: &Val) -> Held {
        let held = self.val(a);
        if self.stays() {
            // Only code that says by itself that it isn't safe does that (`Unsafe.AsPointer`, `NativePtr.ofNativeInt`), and there it's the same as in C. So these two decide, and not what else there is in the project
            if matches!((how, from, into), (Turn::Same, Kind::Address, Kind::Num(64))) {
                let one = self.one(&held);
                self.show(one);
            }
            return match into {
                Kind::Address if matches!(from, Kind::Num(_)) && self.exact(a) != Some(0) => Held::One(Sets::marks(STRANGE)),
                Kind::Address => held,
                Kind::Nothing | Kind::Num(_) | Kind::Float(_) | Kind::Many(..) => self.shape(into, &mut |_, _| Sets::marks(SMALL)),
            };
        }
        match how {
            Turn::Same => match into {
                Kind::Address => {
                    let one = self.one(&held);
                    if *from == Kind::Address {
                        return Held::One(one);
                    }
                    self.rooms.take(one);
                    Held::One(self.address_of(one))
                }
                Kind::Nothing => held,
                Kind::Num(_) | Kind::Float(_) | Kind::Many(..) => {
                    if has_address(from) && !has_address(into) {
                        let one = self.one(&held);
                        self.rooms.becomes_number(one);
                    }
                    held
                }
            },
            Turn::Cut => {
                let one = self.one(&held);
                if has_address(from) {
                    self.rooms.becomes_number(one);
                }
                Held::One(if matches!(into, Kind::Num(64..)) { one } else { self.rooms.bits(one) })
            }
            Turn::WiderU | Turn::WiderS => held,
            // An instruction has this that nobody here follows. Whatever comes out of it may lead there, and so it does as soon as others have the address
            Turn::GetsOut => {
                let one = self.one(&held);
                self.show(one);
                held
            }
            Turn::GetsRead => {
                let one = self.one(&held);
                let there = self.rooms.load(one, Off::ANY, ANY_SIZE, How::ADDRESS);
                self.show(there);
                held
            }
            Turn::ToNumU | Turn::ToNumS | Turn::FromNumU | Turn::FromNumS | Turn::ToFloat => {
                let one = self.one(&held);
                Held::One(self.rooms.bits(one))
            }
        }
    }

    /// Two addresses get compared as addresses, and the answer may say something about where they lie. It says nothing new if both lie in the same thing (`p < end`), or if the question is only whether they're the same: whoever
    /// hears that has had the address already. But if one of them comes from a number, each answer says more about where the other one is: which half of all places it's in, or that it isn't here. The order of two different
    /// things says that as well, since somebody can move one of them along until the answer changes. So then both are known to everybody, as if somebody had made numbers of them. What comes from a caller only he can tell apart,
    /// so he gets the question (`Effects::questions`). `key`: who asks.
    pub fn compares(&mut self, key: (u32, u32), a: Set, b: Set, is_order: bool) {
        let from_number = COUNTED | GIVEN | MADE | if is_order { STRANGE | PLAIN | STEADY } else { 0 };
        let whole = [a, b].map(|one| self.rooms.only(one, |rooms, atom| !rooms.is_number(atom)));
        for (one, other, all) in [(whole[0], whole[1], b), (whole[1], whole[0], a)] {
            if self.rooms.sets.many(one) == 0 {
                continue;
            }
            if self.rooms.sets.has(all, from_number) || self.rooms.sets.many(all) > self.rooms.sets.many(other) {
                self.rooms.becomes_number(one);
            } else if is_order && self.rooms.sets.many(other) > 0 && !self.rooms.is_same_thing(one, other) {
                let own = self.rooms.only(one, |rooms, atom| rooms.is_own(atom.room));
                self.rooms.becomes_number(own);
            }
        }
        // Whether two deep in a caller's things are the same is asked all the time, and he only knows that there are numbers somewhere in there. So that isn't asked, and it's a limit with a name (`WORDS.md`, 2)
        let open = whole.map(|one| self.rooms.only(one, |rooms, atom| rooms.is_open(atom.room) && (is_order || !rooms.is_many(atom.room))));
        let is_told = open.iter().any(|one| self.rooms.sets.many(*one) == 0) || self.rooms.is_same_thing(open[0], open[1]);
        if !is_told {
            let (old_a, old_b, _) = self.questions.get(&key).copied().unwrap_or((NEW, NEW, is_order));
            let new = (self.rooms.sets.grow(old_a, open[0]), self.rooms.sets.grow(old_b, open[1]), is_order);
            self.questions.insert(key, new);
        }
    }

    fn all_questions(&mut self) -> Vec<Question> {
        let mut all: Vec<Question> = vec![];
        for one in self.questions.values() {
            if all.contains(one) {
                continue;
            }
            match all.iter().rposition(|old| old.2 == one.2).filter(|_| all.len() >= MOST_QUESTIONS) {
                Some(at) => all[at] = (self.rooms.sets.and(all[at].0, one.0), self.rooms.sets.and(all[at].1, one.1), one.2),
                None => all.push(*one),
            }
        }
        all
    }

    /// See `masked`.
    fn uses_masked(&mut self, what: &'a What) {
        let is_asked = match what {
            _ if self.masked.is_empty() => true,
            What::Math { op: Math::And, bits, a, b, .. } => self.lowest_bits(Math::And, *bits, a, b).is_some(),
            What::Turn { how: Turn::Cut, from: Kind::Num(bits), into: Kind::Num(many), a, .. } => self.cut_to_lowest(*bits, *many, a).is_some(),
            What::Math { .. } | What::Compare { .. } | What::FloatMath { .. } | What::FloatCompare { .. } | What::Turn { .. } | What::Choose { .. } | What::Pick { .. } | What::Put { .. } | What::Room { .. } | What::Free { .. } | What::Move { .. } | What::Load { .. } | What::Store { .. } | What::Copy { .. } | What::Fill { .. } | What::Call { .. } | What::Unknown { .. } | What::Assume { .. } => false,
        };
        if is_asked {
            return;
        }
        let mut used = vec![];
        super::needs::vals_of(what, &mut |val| regs_in(val, &mut used));
        self.give_away(&used);
    }

    fn give_away(&mut self, used: &[Reg]) {
        for one in used.iter().filter_map(|one| self.masked.get(one)) {
            self.rooms.becomes_number(*one);
        }
        self.numbers_are_known();
    }

    /// Whoever asks for the lowest bits of an address that lies at a multiple of 8 knows what he gets. Rust's library puts a mark in there: whether it's an address at all (`fmt::Arguments::as_str`), or which kind of
    /// error it is (`io::Error`). Then only one way goes on from there.
    fn lowest_bits(&mut self, op: Math, bits: u8, a: &Val, b: &Val) -> Option<u64> {
        let (address, mask) = match (op, self.exact(a), self.exact(b)) {
            (Math::And, None, Some(mask)) => (a, mask),
            (Math::And, Some(mask), None) => (b, mask),
            (Math::RemU, None, Some(by)) if by.is_power_of_two() => (a, by - 1),
            _ => return None,
        };
        if bits != 64 || self.stays() {
            return None;
        }
        let address = match address {
            Val::Reg(one) if self.looks.contains_key(one) => self.looks[one],
            one @ (Val::Reg(_) | Val::Num(..) | Val::Float(..) | Val::Sym(..) | Val::Many(_) | Val::Undefined(_) | Val::Unknown(..)) => self.whole(one),
        };
        self.rooms.lowest_bits(address, mask)
    }

    /// An optimizer asks for the lowest bit by cutting the number down to that one (`trunc i64 %n to i1`).
    fn cut_to_lowest(&mut self, bits: u8, many: u8, a: &Val) -> Option<u64> {
        if matches!(many, 1..=3) && self.exact(a).is_none() { self.lowest_bits(Math::And, bits, a, &Val::Num((1 << many) - 1, bits)) } else { None }
    }

    /// A number that's always the same, because it's made of such numbers.
    fn calculated(&self, op: Math, bits: u8, a: &Val, b: &Val) -> Option<u64> {
        // Nothing is left of the other one
        if bits <= 64 && matches!(op, Math::And | Math::Mul) && (self.exact(a) == Some(0) || self.exact(b) == Some(0)) {
            return Some(0);
        }
        made_of(op, bits, self.exact(a)?, self.exact(b)?)
    }

    /// What's worked out from two values. An address goes along, whatever happens to it.
    fn math(&mut self, op: Math, bits: u8, (a, known_a): (Set, Option<u64>), (b, known_b): (Set, Option<u64>)) -> Set {
        let sets = &self.rooms.sets;
        let (marks_a, marks_b) = (sets.flags(a), sets.flags(b));
        let is_number = |sets: &Sets, one: Set, marks: u8| sets.many(one) == 0 || marks & (ZERO | SMALL | COUNTED) != 0;
        // Next to an address, a number that isn't always the same may lead to any other one: it may be the distance, and nobody sees that in it. Whoever moves an address as
        // an address stays in the same thing, as C and Rust want it. Whoever calculates with numbers doesn't have to
        let varies = |marks: u8, known: Option<u64>| known.is_none() && marks & (ZERO | SMALL | COUNTED) != 0 && !super::counts::without(1);
        // Who goes further from a function is nowhere in it, see `Rooms::further`
        let is_gone = |rooms: &Rooms, one: Set, by: Option<u64>| matches!(op, Math::Add | Math::Sub) && by != Some(0) && rooms.has_function(one) && !super::counts::without(64);
        let mut marks = (marks_a | marks_b) & (STRANGE | GIVEN | PLAIN | STEADY | MADE);
        if is_number(sets, a, marks_a) && is_number(sets, b, marks_b) || varies(marks_a, known_a) || varies(marks_b, known_b) || is_gone(&self.rooms, a, known_b) || is_gone(&self.rooms, b, known_a) {
            marks |= COUNTED;
        }
        if sets.many(a) == 0 && sets.many(b) == 0 {
            return Sets::marks(marks);
        }
        let is_scrambled = |sets: &Sets, one: Set| sets.atoms(one).iter().any(|one| one.off.is_bits());
        let whole = bits == 64;
        // Only the lowest bits of an address, which say nothing about where it is
        let small = |known: Option<u64>| known.is_some_and(|one| one <= 7);
        let made = match op {
            Math::Add if whole => {
                let (one, other) = (self.moved_by(a, b, known_b, false), self.moved_by(b, a, known_a, false));
                self.rooms.sets.and(one, other)
            }
            Math::Sub if whole => {
                if self.rooms.sets.many(b) == 0 {
                    self.moved_by(a, b, known_b, true)
                } else {
                    marks |= COUNTED;
                    self.rooms.distance(a, b)
                }
            }
            Math::And if whole && small(known_b) && !is_scrambled(&self.rooms.sets, a) => return Sets::marks(marks | COUNTED),
            Math::And if whole && small(known_a) && !is_scrambled(&self.rooms.sets, b) => return Sets::marks(marks | COUNTED),
            Math::RemU | Math::RemS if whole && small(known_b) && !is_scrambled(&self.rooms.sets, a) => return Sets::marks(marks | COUNTED),
            // Without some of the lowest or of the highest bits, it's still an address in there
            Math::And if whole && known_b.is_some_and(is_most) && self.rooms.sets.many(b) == 0 => self.rooms.masked(a),
            Math::And if whole && known_a.is_some_and(is_most) && self.rooms.sets.many(a) == 0 => self.rooms.masked(b),
            Math::Or if whole && small(known_b) => self.rooms.masked(a),
            Math::Or if whole && small(known_a) => self.rooms.masked(b),
            Math::Ones | Math::Leading | Math::Reversed => self.rooms.bits(a),
            Math::Add | Math::Sub | Math::Mul | Math::DivU | Math::DivS | Math::RemU | Math::RemS | Math::And | Math::Or | Math::Xor | Math::Shl | Math::ShrU | Math::ShrS => {
                let both = self.rooms.sets.and(a, b);
                self.rooms.bits(both)
            }
        };
        self.rooms.sets.with(made, marks)
    }

    /// The addresses in the first one, moved by the second one.
    fn moved_by(&mut self, one: Set, by: Set, known: Option<u64>, is_back: bool) -> Set {
        // Two addresses added up are none
        if self.rooms.sets.many(by) > 0 {
            return self.rooms.bits(one);
        }
        let by = known.map_or(Off::ANY, |by| Off::exactly(if is_back { (by as i64).wrapping_neg() } else { by as i64 }));
        self.rooms.further(one, by)
    }

    /// `from + plus + sum of (number * scale)`. It stays in the same room. Only if it leads nowhere, it's the number that says where.
    fn further(&mut self, from: Set, plus: i64, by: &[(Val, i64)], within: u64) -> Set {
        let (mut known, mut step) = (0i64, 0);
        let mut numbers = NEW;
        for (val, scale) in by {
            match self.exact(val) {
                Some(one) => known = known.wrapping_add((one as i64).wrapping_mul(*scale)),
                None => {
                    step = gcd(step, scale.unsigned_abs());
                    let number = self.whole(val);
                    numbers = self.rooms.sets.and(numbers, number);
                }
            }
        }
        let left = u64::try_from(known).map_or(0, |known| within.saturating_sub(known));
        let off = Off::exactly(plus.wrapping_add(known)).and(Off::many(step, left));
        if self.rooms.sets.many(from) > 0 || self.stays() {
            if numbers != NEW && !self.stays() {
                self.moves(from, numbers);
                self.rooms.becomes_number(numbers);
            }
            let mut there = self.rooms.further(from, off);
            if off != Off::START && !self.stays() && self.rooms.has_function(from) && !super::counts::without(64) {
                // Nothing lies inside of a function, so it's a number, and what has been added says where that leads
                let numbers = self.rooms.worked_out(numbers);
                let both = self.rooms.sets.and(there, numbers);
                there = self.address_of(both);
            }
            return self.or_there(there, numbers);
        }
        let marks = self.rooms.sets.flags(from);
        if numbers == NEW {
            let is_near = off.exact().is_some_and(|at| (-4096..4096).contains(&at));
            return Sets::marks(if marks & ZERO != 0 && !is_near { marks | COUNTED } else { marks });
        }
        let far = self.rooms.all_over(numbers);
        let both = self.rooms.sets.and(far, Sets::marks(marks | COUNTED));
        self.address_of(both)
    }

    /// If one of these addresses leads nowhere, then the number that gets added to it says where: `null + address`.
    pub fn or_there(&mut self, from: Set, numbers: Set) -> Set {
        let sets = &self.rooms.sets;
        let (may_be_nowhere, is_nowhere) = (sets.has(from, ZERO | SMALL | COUNTED), sets.many(from) == 0);
        let is_address = self.rooms.leads_somewhere(numbers) || is_nowhere && sets.has(numbers, STRANGE | GIVEN);
        if self.stays() || !may_be_nowhere || !is_address {
            return from;
        }
        let far = self.rooms.all_over(numbers);
        let far = self.address_of(far);
        self.rooms.sets.and(from, far)
    }

    /// Whoever calls this function knows whether one of these addresses leads nowhere, and whether one of these numbers is an address. A library does that all the time with
    /// what it finds somewhere, and there it means nothing. But `p.wrapping_add(n)` is a function of the library, and does nothing else.
    pub fn moves(&mut self, from: Set, numbers: Set) {
        let (rooms, is_ours) = (&self.rooms, self.is_ours());
        let fits = |one: Set| rooms.sets.atoms(one).iter().any(|one| if is_ours { rooms.is_open(one.room) } else { matches!(rooms.room(one.room), Room::In(_)) });
        if fits(from) && (fits(numbers) || is_ours && (rooms.sets.many(numbers) > 0 || rooms.sets.has(numbers, GIVEN | STRANGE))) {
            self.indexes = (self.rooms.sets.grow(self.indexes.0, from), self.rooms.sets.grow(self.indexes.1, numbers));
        }
    }

    /// Whatever has become a number is known to everybody from now on.
    pub fn numbers_are_known(&mut self) {
        let (all, read) = self.rooms.take_numbered();
        if all != NEW {
            self.show(all);
        }
        if read != NEW && !self.stays() {
            self.shown = self.rooms.sets.grow(self.shown, read);
        }
    }

    /// Everybody knows these addresses from now on.
    pub fn show(&mut self, one: Set) {
        if self.rooms.sets.many(one) == 0 {
            return;
        }
        let all: Vec<Atom> = self.rooms.sets.atoms(one).to_vec();
        // What only a caller knows may be a function as well
        if !self.knows_code && all.iter().any(|atom| self.rooms.is_open(atom.room) || self.rooms.is_function(atom.room)) {
            (self.knows_code, self.again) = (true, true);
        }
        for atom in all {
            let one = self.rooms.sets.one(atom.room, atom.off);
            if self.rooms.is_open(atom.room) || self.rooms.is_function(atom.room) {
                self.shown = self.rooms.sets.grow(self.shown, one);
            } else if self.rooms.is_own(atom.room) {
                self.rooms.let_out(one, ANYBODY, 0);
            }
        }
    }

    /// May there be a function in what lies behind this address, or is it one? What the inputs of this function are says so.
    pub fn may_lead_to_code(&mut self, room: u32) -> bool {
        if let Some(known) = self.may_lead.get(&room) {
            return *known;
        }
        // In C and in an `unsafe` of Rust, anything may lie anywhere, whatever its type says
        if !self.stays() {
            return true;
        }
        let from = if let Room::Far(from) = self.rooms.room(room) { from } else { room };
        let found = self.types_of(from).is_none_or(|all| all.iter().any(|one| {
            match one {
                Is::Type(ty) | Is::Address(ty) => has_code(self.asks.types(self.fun), *ty, &mut vec![]),
                Is::Harmless => false,
            }
        }));
        self.may_lead.insert(room, found);
        found
    }

    /// What the address of this room is itself. `None`: nobody knows.
    fn types_of(&self, room: u32) -> Option<Vec<Is>> {
        match self.rooms.room(room) {
            Room::In(slot) => {
                let (ty, from) = (*self.types.get(slot as usize)?)?;
                match from {
                    None => Some(vec![Is::Address(ty)]),
                    Some(from) => self.types_at(ty, Off::exactly(from as i64)),
                }
            }
            Room::Behind(from, off, _) | Room::Each(from, off) => {
                let mut found = vec![];
                for one in self.types_of(from)? {
                    let to = match one {
                        Is::Address(to) => to,
                        Is::Harmless => {
                            found.push(Is::Harmless);
                            continue;
                        }
                        Is::Type(ty) => match &self.asks.types(self.fun).types[ty.at()] {
                            Type::Address { to, .. } => *to,
                            Type::Num { .. } | Type::Float { .. } | Type::List { .. } | Type::Array { .. } | Type::Struct { .. } | Type::Choice { .. } | Type::Code | Type::Unknown { .. } => return None,
                        },
                    };
                    // It may be one of many
                    let size = size_of(self.asks.types(self.fun), to, 0)?;
                    let off = if size == 0 || off.exact().is_some_and(|at| (0..size as i64).contains(&at)) { off } else { off.and(Off::many(size, 0)) };
                    found.extend(self.types_at(to, off)?);
                }
                (!found.is_empty()).then_some(found)
            }
            Room::Far(_) | Room::Answer(..) | Room::Thrown(_) | Room::Theirs | Room::Apart(..) => None,
            Room::World | Room::Numbers | Room::Steady | Room::Anywhere | Room::Code(..) | Room::Name(..) | Room::Constant(_) | Room::Own(_) | Room::Made(..) => None,
        }
    }

    /// The values of 8 bytes that lie at this place in there.
    fn types_at(&self, ty: TypeId, off: Off) -> Option<Vec<Is>> {
        let mut found = vec![];
        let is_known = types_in(self.asks.types(self.fun), ty, 0, off, &mut found, 0);
        (is_known && !found.is_empty()).then_some(found)
    }
}

/// All but some of the lowest or of the highest bits.
fn is_most(mask: u64) -> bool {
    let (low, high) = (mask.trailing_zeros(), mask.leading_zeros());
    mask != 0 && low <= 12 && high <= 16 && mask.count_ones() + low + high == 64
}

/// What comes out of these two numbers, if this is one of the plain ways to calculate.
pub fn made_of(op: Math, bits: u8, a: u64, b: u64) -> Option<u64> {
    if bits > 64 {
        return None;
    }
    let made = match op {
        Math::Add => a.wrapping_add(b),
        Math::Sub => a.wrapping_sub(b),
        Math::Mul => a.wrapping_mul(b),
        Math::DivU => a.checked_div(b)?,
        Math::RemU => a.checked_rem(b)?,
        Math::And => a & b,
        Math::Or => a | b,
        Math::Xor => a ^ b,
        Math::Shl if b < bits as u64 => a << b,
        Math::ShrU if b < bits as u64 => a >> b,
        Math::Shl | Math::ShrU | Math::ShrS | Math::DivS | Math::RemS | Math::Ones | Math::Leading | Math::Reversed => return None,
    };
    Some(made & mask(bits))
}

pub fn mask(bits: u8) -> u64 {
    if bits >= 64 { u64::MAX } else { (1 << bits) - 1 }
}

pub fn signed(bits: u8, one: u64) -> i64 {
    if bits == 0 || bits >= 64 { one as i64 } else { (one << (64 - bits)) as i64 >> (64 - bits) }
}

pub fn compare(op: super::form::Compare, bits: u8, a: u64, b: u64) -> bool {
    use super::form::Compare;
    let signed = |one: u64| signed(bits, one);
    match op {
        Compare::Equal => a == b,
        Compare::Differs => a != b,
        Compare::LessU => a < b,
        Compare::LessS => signed(a) < signed(b),
        Compare::AtMostU => a <= b,
        Compare::AtMostS => signed(a) <= signed(b),
    }
}

/// Where each part of it lies.
fn places_in(kind: &Kind, from: u64, into: &mut Vec<u64>) {
    match kind {
        Kind::Nothing | Kind::Num(_) | Kind::Float(_) | Kind::Address => into.push(from),
        Kind::Many(all, _) => all.iter().for_each(|one| places_in(&one.1, from + one.0, into)),
    }
}

fn size_of(unit: &Unit, ty: TypeId, depth: u32) -> Option<u64> {
    if depth > 20 {
        return None;
    }
    match &unit.types[ty.at()] {
        Type::Num { bits, .. } | Type::Float { bits } => Some((*bits as u64).div_ceil(8)),
        Type::Address { .. } | Type::Code => Some(8),
        Type::List { size, .. } | Type::Struct { size, .. } | Type::Choice { size, .. } | Type::Unknown { size, .. } => Some(*size),
        Type::Array { item, count } => size_of(unit, *item, depth + 1)?.checked_mul(*count),
    }
}

/// Which values lie at this place in something of this type that lies at `from`? `false`: nobody knows.
fn types_in(unit: &Unit, ty: TypeId, from: u64, off: Off, found: &mut Vec<Is>, depth: u32) -> bool {
    let Some(size) = size_of(unit, ty, 0).filter(|_| depth <= 20 && found.len() < 50) else { return false };
    let is_there = |from: u64, size: u64| Off::exactly(from as i64).meets(u32::try_from(size).unwrap_or(ANY_SIZE), off, 8) != super::values::Meets::Never;
    if size == 0 || !is_there(from, size) {
        return true;
    }
    match &unit.types[ty.at()] {
        Type::Num { .. } | Type::Float { .. } | Type::Address { .. } | Type::Code => found.push(Is::Type(ty)),
        Type::List { address_at, item, .. } => {
            if is_there(from + address_at, 8) {
                found.push(Is::Address(*item));
            }
        }
        Type::Array { item, count } => {
            let Some(each) = size_of(unit, *item, 0).filter(|one| *one > 0) else { return false };
            // One stands for all of them
            let off = if *count > 1 { off.and(Off::many(each, 0)) } else { off };
            return types_in(unit, *item, from, off, found, depth + 1);
        }
        Type::Struct { fields, .. } => return fields.iter().all(|field| types_in(unit, field.ty, from + field.at, off, found, depth + 1)),
        Type::Choice { cases, .. } => return cases.iter().flat_map(|one| &one.fields).all(|field| types_in(unit, field.ty, from + field.at, off, found, depth + 1)),
        Type::Unknown { has_code: false, .. } => found.push(Is::Harmless),
        Type::Unknown { has_code: true, .. } => return false,
    }
    true
}

fn has_code(unit: &Unit, one: TypeId, seen: &mut Vec<TypeId>) -> bool {
    if seen.contains(&one) {
        return false;
    }
    seen.push(one);
    match &unit.types[one.at()] {
        Type::Num { .. } | Type::Float { .. } => false,
        Type::Address { to: item, .. } | Type::List { item, .. } | Type::Array { item, .. } => has_code(unit, *item, seen),
        Type::Struct { fields, .. } => fields.iter().any(|field| has_code(unit, field.ty, seen)),
        Type::Choice { cases, .. } => cases.iter().flat_map(|one| &one.fields).any(|field| has_code(unit, field.ty, seen)),
        Type::Code => true,
        Type::Unknown { has_code, .. } => *has_code,
    }
}
