//! What a call of a function does, for whoever calls it: a small piece of memory. What it writes where, what's new in there and still found by others, who has got what, which of
//! the things that it was handed it calls and with what, what it gives and what it throws. Rooms that only the caller knows are said by the way that leads there.
//! `follow.rs` tells it at the end of a function, and `calls.rs` puts it into the memory of whoever calls that one.

use super::between::{Slice, taken, written};
use super::form::{Kind, Unit};
use super::gate::Ids;
use super::mark::Mark;
use super::program::Fun;
use super::rooms::{Lies, Now, Piece, Room, Rooms};
use super::values::{Atom, NEW, Set};
use rustc_hash::{FxHashMap, FxHasher};
use std::hash::{Hash, Hasher};
use std::sync::{Arc, OnceLock};

/// What a register holds: one value, or several at once.
#[derive(Clone, PartialEq, Debug)]
pub enum Held {
    One(Set),
    Many(Vec<Held>),
}

impl Default for Held {
    fn default() -> Held {
        Held::One(NEW)
    }
}

/// Who calls something?
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum By {
    /// A function of the project.
    Ours,
    /// One of a library, that has a body here.
    Library,
    /// One without. It may call any function that it finds.
    Outsider,
    /// The same, and it goes by types, see `Outside::by_types`.
    Typed,
}

impl By {
    pub fn is_outsider(self) -> bool {
        matches!(self, By::Outsider | By::Typed)
    }
}

/// One input of a call.
#[derive(Clone, PartialEq, Debug)]
pub struct Arg {
    pub held: Held,
    pub kind: Kind,
    /// The number that it always is.
    pub exact: Option<u64>,
}

/// What somebody hands over.
#[derive(Clone, PartialEq, Debug)]
pub enum Args {
    Each(Vec<Arg>),
    /// Any of this may be in any input.
    All(Set),
}

/// A call of something that only the caller knows, or one that doesn't have to be over when this function is.
#[derive(Clone, PartialEq, Debug)]
pub struct Call {
    pub who: Set,
    pub args: Args,
    pub kind: Kind,
    pub by: By,
    /// It happens at any time from then on: another thread runs it, or it runs at the end of the program.
    pub is_later: bool,
    /// The same number for the same call each time.
    pub mark: u64,
}

impl Call {
    pub fn is_like(&self, by: By, kind: &Kind) -> bool {
        self.by == by && self.kind == *kind
    }
}

/// One room. The numbers in here are places in `Effects`.
#[derive(Clone, PartialEq, Debug)]
pub struct Told {
    pub room: Room,
    /// What it writes there: from here to there in `Effects::pieces`.
    pub pieces: (u32, u32),
    /// Who has it when the function comes back, and who may have written there. The same if it crashes, and for any point of the function.
    pub back: (u8, u8),
    pub crash: (u8, u8),
    pub ever: (u8, u8),
    /// It's gone when the function ends, and only who gets called in there has it.
    pub is_local: bool,
    /// Somebody in there takes it for an address although it's a number. See `Rooms::take`.
    pub is_taken: bool,
}

/// Have others had a turn when it comes back, when it crashes, or at any point? What somebody does whom only the caller knows isn't in here.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Turns {
    pub back: bool,
    pub crash: bool,
    pub ever: bool,
}

/// So many sets are the marks themselves.
pub const ONLY_MARKS: u32 = 256;

/// Two addresses that get compared. `true`: the question is which one is larger, and not only whether they're the same.
pub type Question = (Set, Set, bool);
/// So many of them stay apart. Of any more, all those with the same kind of question go into one.
pub const MOST_QUESTIONS: usize = 8;

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Effects {
    pub atoms: Vec<Atom>,
    /// As in `Sets`, but the first one is behind all that have only marks.
    pub sets: Vec<(u32, u32, u8)>,
    pub rooms: Vec<Told>,
    pub pieces: Vec<Piece>,
    pub calls: Vec<Call>,
    /// `None`: it never comes back.
    pub gives: Option<Held>,
    /// `None`: it never crashes.
    pub throws: Option<Set>,
    pub turns: Turns,
    /// The project makes the program go different ways because of the bits of these numbers. If there's an address in there, its bits get out by that.
    pub shown: Set,
    /// To addresses out of the first, it adds numbers out of the second. See `Follow::or_there`.
    pub indexes: (Set, Set),
    /// See `Follow::compares`.
    pub questions: Vec<Question>,
    /// It may come back in two programs, see `Outside::is_twice`.
    pub is_twice: bool,
    /// What it does depends on what it does itself: it reads where it may write, or calls something.
    pub is_late: bool,
    /// Wherever it calls something of the library, this goes by the table's words, and not by the library's own code. See `Follow::by_words`.
    pub is_by_words: bool,
}

impl Effects {
    /// Does it add numbers to the address of this room?
    pub fn is_indexed(&self, room: u32) -> bool {
        let Some(at) = self.indexes.0.checked_sub(ONLY_MARKS) else { return false };
        let (from, many, _) = self.sets[at as usize];
        self.atoms[from as usize..(from + many) as usize].iter().any(|one| one.room == room)
    }

    /// For whoever wants to see it: `r3` is a room, and `s300` a set.
    pub fn text(&self) -> String {
        let mut all = String::new();
        for (at, one) in self.rooms.iter().enumerate() {
            let pieces = &self.pieces[one.pieces.0 as usize..one.pieces.1 as usize];
            all += &format!("\n    r{at} {:?}{} back {:?} crash {:?} ever {:?} {pieces:?}", one.room, if one.is_local { " local" } else { "" }, one.back, one.crash, one.ever);
        }
        for (at, (from, many, marks)) in self.sets.iter().enumerate() {
            all += &format!("\n    s{} marks {marks} {:?}", at as u32 + ONLY_MARKS, &self.atoms[*from as usize..(from + many) as usize]);
        }
        for one in &self.calls {
            all += &format!("\n    {one:?}");
        }
        all + &format!("\n    gives {:?} throws {:?} turns {:?} shown {} indexes {:?} questions {:?} twice {} late {}", self.gives, self.throws, self.turns, self.shown, self.indexes, self.questions, self.is_twice, self.is_late)
    }
}

/// What's known about each function. Whoever leans on one has waited until it's there.
pub struct Known {
    first: Vec<u32>,
    all: Vec<OnceLock<State>>,
    ids: Arc<Ids>,
    /// It gets written down for the next run.
    is_kept: bool,
}

enum State {
    /// Its own code says too little, so what the table says about it counts everywhere.
    Told,
    /// Nobody can say what it does, so whoever leads to it is open.
    Open,
    Does(Slot),
}

/// What one of them does. If that's from an earlier run, it's only its bytes, until somebody wants to have it.
#[derive(Clone)]
struct Slot {
    kept: Option<(Mark, Slice)>,
    effects: Arc<OnceLock<Arc<Effects>>>,
}

/// In the place of a mark: the table's words count for this one, it's open, and nobody has looked at it at all.
pub const TOLD: Mark = 0;
pub const OPEN: Mark = 1;
pub const UNSEEN: Mark = 2;

impl Known {
    pub fn new(units: &[Arc<Unit>], ids: Arc<Ids>, is_kept: bool) -> Known {
        let mut many = 0;
        let mut first = vec![];
        for unit in units {
            first.push(many);
            many += unit.functions.len() as u32;
        }
        Known { first, all: (0..many).map(|_| OnceLock::new()).collect(), ids, is_kept }
    }

    fn at(&self, one: Fun) -> &OnceLock<State> {
        &self.all[(self.first[one.0 as usize] + one.1) as usize]
    }

    fn slot(&self, one: Fun) -> Option<&Slot> {
        match self.at(one).get()? {
            State::Does(slot) => Some(slot),
            State::Told | State::Open => None,
        }
    }

    pub fn get(&self, one: Fun) -> Option<Arc<Effects>> {
        let slot = self.slot(one)?;
        let read = || {
            let text = &slot.kept.as_ref().expect("it's there, or its bytes are").1;
            Arc::new(taken(text, &self.ids).expect("what was kept can't be read"))
        };
        Some(slot.effects.get_or_init(read).clone())
    }

    pub fn set(&self, one: Fun, what: Arc<Effects>) {
        let kept = self.is_kept.then(|| written(&what, &self.ids)).map(|one| (super::mark::mark(&one[..]), one));
        _ = self.at(one).set(State::Does(Slot { kept, effects: Arc::new(OnceLock::from(what)) }));
    }

    /// An earlier run has found it out, and it still counts.
    pub fn set_kept(&self, one: Fun, mark: Mark, text: Slice) {
        _ = self.at(one).set(State::Does(Slot { kept: Some((mark, text)), effects: Arc::default() }));
    }

    /// The same as the other one knows, if that's something.
    pub fn set_as(&self, one: Fun, other: &Known) -> bool {
        other.slot(one).is_some_and(|slot| self.at(one).set(State::Does(slot.clone())).is_ok())
    }

    /// From now on, the table's words count for this one.
    pub fn set_told(&self, one: Fun) {
        _ = self.at(one).set(State::Told);
    }

    pub fn set_open(&self, one: Fun) {
        _ = self.at(one).set(State::Open);
    }

    pub fn is_told(&self, one: Fun) -> bool {
        matches!(self.at(one).get(), Some(State::Told))
    }

    /// `None`: nobody is through with it yet, or nothing gets kept.
    pub fn mark(&self, one: Fun) -> Option<Mark> {
        match self.at(one).get()? {
            State::Told => Some(TOLD),
            State::Open => Some(OPEN),
            State::Does(slot) => Some(slot.kept.as_ref()?.0),
        }
    }

    pub fn written(&self, one: Fun) -> Option<(Mark, Slice)> {
        self.slot(one)?.kept.clone()
    }
}

pub fn mark(of: impl Hash) -> u64 {
    let mut hasher = FxHasher::default();
    of.hash(&mut hasher);
    let all = hasher.finish();
    all ^ all >> 32
}

/// What a function does, as it comes together at its end.
pub struct Telling<'r, 'a, F> {
    pub rooms: &'r Rooms<'a>,
    pub out: Effects,
    /// The number of a room that has been made here or below, for whoever calls this function.
    marks: F,
    rooms_at: FxHashMap<u32, u32>,
    sets_at: FxHashMap<Set, Set>,
    /// By the way that they're on: the places of the calls in `Effects`.
    calls_at: FxHashMap<u32, u32>,
    /// Rooms that others have to know about, with what's in there.
    todo: Vec<u32>,
    /// Those of this function that somebody got whom only a caller knows. See `Room::Theirs`.
    theirs: Vec<u32>,
}

impl<'r, 'a, F: Fn(Room) -> u64> Telling<'r, 'a, F> {
    pub fn new(rooms: &'r Rooms<'a>, marks: F) -> Self {
        Telling { rooms, out: Effects::default(), marks, rooms_at: FxHashMap::default(), sets_at: FxHashMap::default(), calls_at: FxHashMap::default(), todo: vec![], theirs: vec![] }
    }

    fn set(&mut self, one: Set) -> Set {
        if one < ONLY_MARKS {
            return one;
        }
        if let Some(known) = self.sets_at.get(&one) {
            return *known;
        }
        let marks = self.rooms.sets.flags(one);
        let mut all = vec![];
        for atom in self.rooms.sets.atoms(one).iter().map(|one| self.rooms.sets.settled(*one)) {
            // Even if it's gone by then: only the caller finds out what somebody read in here, and maybe it was that
            all.push(Atom { room: self.tell(atom.room), off: atom.off });
        }
        let known = if all.is_empty() {
            marks as Set
        } else {
            self.out.sets.push((self.out.atoms.len() as u32, all.len() as u32, marks));
            self.out.atoms.append(&mut all);
            ONLY_MARKS + self.out.sets.len() as u32 - 1
        };
        self.sets_at.insert(one, known);
        known
    }

    fn held(&mut self, one: &Held) -> Held {
        match one {
            Held::One(one) => Held::One(self.set(*one)),
            Held::Many(all) => Held::Many(all.iter().map(|one| self.held(one)).collect()),
        }
    }

    fn tell(&mut self, number: u32) -> u32 {
        let number = self.rooms.same(number);
        if let Some(known) = self.rooms_at.get(&number) {
            return *known;
        }
        let room = self.rooms.room(number);
        let room = match room {
            Room::World | Room::Numbers | Room::Steady | Room::Anywhere | Room::Code(..) | Room::Name(..) | Room::Constant(_) | Room::In(_) => room,
            Room::Own(_) | Room::Made(..) => Room::Made(0, (self.marks)(room)),
            Room::Behind(from, off, how) => Room::Behind(self.tell(from), off, how),
            Room::Each(from, off) => Room::Each(self.tell(from), off),
            Room::Far(from) => Room::Far(self.tell(from)),
            // Without the call that it comes from, nobody knows what it is
            Room::Answer(way, part) => self.calls_at.get(&way).map_or(Room::Anywhere, |at| Room::Answer(*at, part)),
            Room::Thrown(way) => self.calls_at.get(&way).map_or(Room::Anywhere, |at| Room::Thrown(*at)),
            Room::Theirs => {
                for at in 0..self.theirs.len() {
                    self.tell(self.theirs[at]);
                }
                room
            }
            Room::Apart(a, b) => Room::Apart(self.set(a), self.set(b)),
        };
        // Something in there may have led back here
        if let Some(known) = self.rooms_at.get(&number) {
            return *known;
        }
        let at = self.out.rooms.len() as u32;
        self.out.rooms.push(Told { room, pieces: (0, 0), back: (0, 0), crash: (0, 0), ever: (0, 0), is_local: self.rooms.is_local(number), is_taken: false });
        self.rooms_at.insert(number, at);
        self.todo.push(number);
        at
    }

    /// What has been written there, and into whatever that leads to.
    fn contents(&mut self) {
        while let Some(number) = self.todo.pop() {
            let from = self.out.pieces.len() as u32;
            for piece in self.rooms.told(number) {
                let lies = match piece.lies {
                    Lies::Value(one) => Lies::Value(self.set(one)),
                    Lies::Typed(one) => Lies::Typed(self.set(one)),
                    Lies::Bytes(room, off, is_late) => Lies::Bytes(self.tell(room), off, is_late),
                };
                self.out.pieces.push(Piece { lies, ..*piece });
            }
            let at = self.rooms_at[&number];
            self.out.rooms[at as usize].pieces = (from, self.out.pieces.len() as u32);
        }
    }

    /// `ever`: whatever others may have got and done at any point of the function.
    #[allow(clippy::too_many_arguments)]
    pub fn finish(mut self, calls: &[(u32, Call)], back: Option<(&Now, &Held)>, crash: Option<(&Now, Set)>, ever: &Now, shown: Set, indexes: (Set, Set), questions: &[Question], is_twice: bool) -> Effects {
        self.theirs = ever.seen_by_others().filter(|one| self.rooms.is_own(*one)).collect();
        // Those that came to be the same later on, too
        let mut all: Vec<(&Call, bool)> = vec![];
        for (way, call) in calls {
            let known = all.iter().position(|(one, _)| one.is_like(call.by, &call.kind) && one.who == call.who && one.args == call.args);
            let at = known.unwrap_or(all.len());
            if at == all.len() {
                all.push((call, false));
            }
            all[at].1 |= call.is_later;
            self.calls_at.insert(*way, at as u32);
        }
        for (call, is_later) in all {
            let who = self.set(call.who);
            let args = match &call.args {
                Args::Each(all) => Args::Each(all.iter().map(|one| Arg { held: self.held(&one.held), kind: one.kind.clone(), exact: one.exact }).collect()),
                Args::All(one) => Args::All(self.set(*one)),
            };
            self.out.calls.push(Call { who, args, kind: call.kind.clone(), is_later, ..*call });
        }
        for number in self.rooms.left() {
            self.tell(*number);
        }
        self.out.gives = back.map(|one| self.held(one.1));
        self.out.throws = crash.map(|one| self.set(one.1));
        self.out.turns = Turns { back: back.is_some_and(|one| one.0.has_turned), crash: crash.is_some_and(|one| one.0.has_turned), ever: ever.has_turned };
        self.out.shown = self.set(shown);
        self.out.indexes = (self.set(indexes.0), self.set(indexes.1));
        self.out.questions = questions.iter().map(|one| (self.set(one.0), self.set(one.1), one.2)).collect();
        self.out.is_twice = is_twice;
        for number in ever.seen_by_anybody() {
            if self.rooms.is_open(number) {
                self.tell(number);
            }
        }
        for number in self.rooms.all_taken() {
            if self.rooms.is_open(*number) {
                self.tell(*number);
            }
        }
        self.contents();
        for (number, at) in &self.rooms_at {
            let told = &mut self.out.rooms[*at as usize];
            told.is_taken = self.rooms.is_taken(*number);
            told.back = back.map_or((0, 0), |one| one.0.of(*number));
            told.crash = crash.map_or((0, 0), |one| one.0.of(*number));
            told.ever = ever.of(*number);
        }
        let reads = |one: &Told| matches!(one.room, Room::Behind(..) | Room::Each(..) | Room::Far(_) | Room::Theirs | Room::Apart(..));
        self.out.is_late = !self.out.calls.is_empty() || !self.out.pieces.is_empty() && self.out.rooms.iter().any(reads);
        self.out
    }
}
