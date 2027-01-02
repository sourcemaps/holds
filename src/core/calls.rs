//! What happens when something gets called. This is the only place that knows: for functions of the project, for those of a library, for those without a body, and for whatever
//! nobody knows. If nobody has said that something is harmless, it isn't: it keeps what it gets, writes what it likes, lets others run, and calls all that it finds.

use super::effects::{Arg, Args, By, Call, Effects, Held, ONLY_MARKS, Told, mark};
use super::follow::{FURTHER, Follow, Way, flat, kinds_in, leaves};
use super::form::{Kind, SymId};
use super::program::{Fun, function};
use super::rooms::{ANYBODY, CIRCLE, How, Lies, Now, Piece, Room, Rooms, SOMEBODY};
use super::values::{ANY_SIZE, Atom, COUNTED, GIVEN, MADE, NEW, Off, PLAIN, SMALL, STEADY, STRANGE, Set, Sets, ZERO};
use super::look::{Calls, Does, Each, Gets, Has, Items, Keeps, List, Outside, Runs, Writes};
use std::sync::Arc;

/// What's there after a call. `None`: it never comes back, or it never crashes.
#[derive(Default)]
pub struct Done {
    pub back: Option<Now>,
    pub gives: Held,
    pub crash: Option<Now>,
    pub throws: Set,
    /// What others may have got and done at any point in there, if that's more: it may also wait for something forever.
    pub ever: Option<Now>,
}

/// Somebody gets called, and his rooms become those of this function.
struct Frame {
    way: u32,
    effects: Arc<Effects>,
    /// What each part of each input is, and whether he takes it for a number.
    slots: Vec<Set>,
    numbers: Vec<bool>,
    /// What others had done before. While he's being looked at, `Rooms::now` says what they may have done until any point in there.
    before: Now,
    /// He belongs to the same circle.
    is_circle: bool,
    rooms: Vec<Set>,
    sets: Vec<Set>,
    /// What came back from the calls in there, and what they threw.
    answers: Vec<(Held, Set)>,
}

impl Frame {
    /// Something has changed, so everything has to be looked up again.
    fn forget(&mut self) {
        self.rooms.fill(NOT_YET);
        self.sets.fill(NOT_YET);
    }
}

/// What's known of somebody who calls others, from the last time that they went through this function. Nobody goes around in there until nothing changes any more: calls in
/// calls would do that again and again for each other. Only the passes through the whole function do, and all of this only ever grows.
#[derive(Default)]
pub struct Memory {
    /// He calls himself with these inputs as well.
    slots: Option<Vec<Set>>,
    answers: Vec<(Held, Set)>,
    /// What he gives and throws, for whoever calls him again in there.
    gives: Held,
    throws: Set,
    is_asked: bool,
    /// What others may have got and done at any point in there.
    now: Now,
    /// One without a body has this from those that he calls, and does things like that.
    found: Set,
    /// They threw this, and he may let it pass.
    thrown: Set,
    manner: Option<Manner>,
}

/// How somebody does things who has no body here. If he calls others without one, he does all that they do as well.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Manner {
    keeps: Keeps,
    writes: Writes,
    is_alone: bool,
    /// See `Outside::by_types`.
    by_types: bool,
    /// He may have anything, wherever that's from.
    has_anything: bool,
    /// Whoever he calls may go on when he's over.
    is_later: bool,
    /// See `Outside::is_twice`.
    is_twice: bool,
}

impl Manner {
    fn adds(&mut self, other: &Outside) {
        self.keeps = self.keeps.min(other.keeps);
        self.writes = self.writes.min(other.writes.of_another());
        self.is_alone &= other.runs_alone();
        self.by_types &= other.by_types;
        self.has_anything |= other.has == Has::Anything;
        self.is_later |= other.calls == Calls::Always;
        self.is_twice |= other.is_twice;
    }
}

/// Somebody without a body calls whatever he can get at, and each of them gets whatever he has. If one of those calls another one, that's nothing new: he does it himself. All that's
/// new is what they hand each other, and then he has that as well.
pub struct Heap {
    all: Set,
    /// **Only those that he really calls himself, or has called before.** If one of them gets called in there, nobody looks at it again (`heap_of`).
    calls: Set,
    more: Set,
    /// Is it already known that he goes on when the call of him is over? And has it turned out that he does?
    goes_on: bool,
    starts_more: bool,
}

/// The inputs of a call by what they are, each with everything in it.
struct Given {
    addresses: Set,
    numbers: Set,
}

/// FOR MEASURING ONLY: `HOLDS_BY_TYPES=0` takes `with_room_for_code` away.
fn goes_by_types() -> bool {
    static ON: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var_os("HOLDS_BY_TYPES").is_none_or(|one| one != "0"));
    *ON
}

const NOT_YET: Set = u32::MAX;
/// So many calls in calls get followed.
const MOST_ACTIVE: usize = 16;
const MOST_ROUNDS: u32 = 12;
/// No function without a body hands more than that to somebody.
const MOST_HANDED: usize = 8;
/// The rooms of somebody without a body: what he has himself, and what he makes for whoever calls him.
const HIS: u64 = 0;
const FRESH: u64 = 1;

impl<'a> Follow<'a> {
    /// Something of this gets called with these inputs.
    pub fn run(&mut self, way: u32, who: Set, args: &Args, kind: &Kind, by: By) -> Done {
        self.work += 1;
        self.rooms.sets.spend(1 + self.rooms.now.seen());
        if self.rooms.is_over() {
            return Done::default();
        }
        self.numbers_are_known();
        let who = self.as_told(who);
        if let (true, Args::All(all)) = (by.is_outsider(), args) {
            return self.run_for(way, Some(who), *all, kind, by == By::Typed);
        }
        let marks = self.rooms.sets.flags(who);
        // One is known, as nearly always
        if self.rooms.sets.many(who) == 1
            && self.heaps.is_empty()
            && marks & !(ZERO | SMALL) == 0
            && let Some(Atom { room, .. }) = self.rooms.sets.atom(who, 0)
            && let Room::Code(..) | Room::Name(..) = self.rooms.room(room)
        {
            return self.run_known(self.rooms.room(room), way, args, kind, by);
        }
        let strange = marks & match by {
            By::Ours | By::Library => STRANGE | GIVEN | PLAIN | MADE | STEADY | COUNTED,
            By::Outsider | By::Typed => STRANGE | self.made_of_code(),
        };
        if strange == 0 && self.rooms.sets.many(who) > 1 && self.is_among_his(who) {
            // It comes out of what somebody without a body has mixed. He'd call all that he gets, those would call him again, and so on. So all of them have everything together, and he calls
            // whatever there is in it, not only these
            let all = self.all_of(args);
            let all = self.rooms.sets.and(all, who);
            return self.run_for(way, None, all, kind, false);
        }
        let mut sum = Done::default();
        let (mut unknown, mut is_data, mut is_known): (Vec<Atom>, bool, bool) = (vec![], false, false);
        let before = self.rooms.now.clone();
        for at in 0.. {
            let Some(atom) = self.rooms.sets.atom(who, at) else { break };
            let room = self.rooms.room(atom.room);
            if let Some(heap) = self.heap_of(atom.room, self.heaps.len()) {
                is_known = true;
                if let Room::Code(_, is_table) | Room::Name(_, _, is_table) = room {
                    self.is_table(is_table);
                }
                let has = self.all_of(args);
                let found = self.gives_to(heap, has);
                self.rooms.now = before.clone();
                let gives = self.any_of(found, kind);
                self.also(&mut sum, Done { back: Some(before.clone()), gives, crash: Some(before.clone()), throws: found, ever: None });
                continue;
            }
            match room {
                Room::Code(..) | Room::Name(..) => {
                    is_known = true;
                    let target = match room {
                        Room::Code(fun, _) => mark(fun),
                        Room::Name(unit, name, _) => mark((unit, name, 1)),
                        Room::World | Room::Numbers | Room::Steady | Room::Anywhere | Room::Constant(_) | Room::Own(_) | Room::Made(..) | Room::In(_) => 0,
                        Room::Behind(..) | Room::Each(..) | Room::Far(_) | Room::Answer(..) | Room::Thrown(_) | Room::Theirs | Room::Apart(..) => 0,
                    };
                    let way = self.way(way, 0, target);
                    self.rooms.now = before.clone();
                    let done = self.run_known(room, way, args, kind, by);
                    self.also(&mut sum, done);
                }
                Room::In(_) | Room::Behind(..) | Room::Each(..) | Room::Far(_) | Room::Answer(..) | Room::Thrown(_) | Room::Theirs => unknown.push(atom),
                // What a library's own error can do: say its text, or of which type it is
                room if Rooms::is_error(room) => {
                    is_known = true;
                    let error = self.rooms.error();
                    let gives = self.shape(kind, &mut |_, kind| if *kind == Kind::Address { error } else { Sets::marks(GIVEN) });
                    self.also(&mut sum, Done { back: Some(before.clone()), gives, crash: Some(before.clone()), throws: error, ever: None });
                }
                // A distance is no function, and nobody knows what it is instead
                Room::Apart(..) if by.is_outsider() => {}
                Room::Apart(..) => self.is_strange(true),
                // Data is no function either. Next to some, it's only there because nobody can tell their places apart
                Room::World | Room::Numbers | Room::Steady | Room::Anywhere | Room::Constant(_) | Room::Own(_) | Room::Made(..) => is_data = true,
            }
        }
        if !unknown.is_empty() {
            is_known = true;
            self.rooms.now = before.clone();
            let who = self.rooms.sets.of(0, unknown);
            let done = self.run_unknown(way, who, args, kind, by);
            self.also(&mut sum, done);
        }
        if marks & STEADY != 0 && by != By::Ours {
            // The library that has it calls it
            is_known = true;
            self.rooms.now = before.clone();
            self.rooms.turn();
            let gives = self.shape(kind, &mut |_, _| Sets::marks(STEADY));
            let (now, throws) = (self.rooms.now.clone(), self.rooms.error());
            self.also(&mut sum, Done { back: Some(now.clone()), gives, crash: Some(now), throws, ever: None });
        }
        // Somebody without a body only calls what's a function. If anybody else gets to call something that isn't one, or that nobody has ever put there, nobody knows what that does
        // In C and in Rust, data counts even if it's next to a function: it may have been one, on a way that nobody has followed
        let is_unset = !self.stays() && !is_known && !is_data && self.rooms.sets.many(who) == 0 && marks & SMALL != 0;
        // In Java and .NET, a number is never a function or an object, so if there's nothing else, whoever should be called here has got lost on the way. Only behind null there's really nobody, and that
        // crashes before the call
        let is_lost = self.stays() && !is_known && self.rooms.sets.many(who) == 0 && marks & SMALL != 0;
        let is_nothing = !by.is_outsider() && (who == NEW || is_data && !(is_known && self.stays()) || is_unset || is_lost);
        if strange != 0 || is_nothing {
            // Maybe it's only not known yet
            self.is_strange(strange != 0);
            if self.is_shown {
                eprintln!("{}{by:?} calls something strange: {}", "  ".repeat(self.active.len() + 1), self.rooms.text(who));
            }
            // If nobody has been found so far, somebody may still be in the next pass, and then nothing may be left of this one. If it stays like that, the verdict of the last pass says so
            if strange != 0 {
                self.rooms.now = before;
                let done = self.run_strange(args, kind);
                self.also(&mut sum, done);
            }
        }
        sum
    }

    /// Whoever makes an address of a number that he has worked out may have made that of a function, if the bits of one have got known.
    fn made_of_code(&self) -> u8 {
        if self.knows_code && !super::counts::without(128) { MADE } else { 0 }
    }

    /// Nobody knows what gets called here. `is_sure`: and nothing that gets found later on can change that.
    fn is_strange(&mut self, is_sure: bool) {
        self.verdict.is_strange = true;
        self.rooms.is_done |= is_sure && !self.is_shown;
    }

    /// What's known about somebody without a body, or about one in the library who counts as such here (`as_told`).
    fn said(&self, unit: u32, name: SymId) -> Option<&'a Outside> {
        let name = self.rooms.units[unit as usize].name(name);
        self.program.outside(name).or_else(|| self.program.words(name))
    }

    /// Where the table's words count (`by_words`), a function of the library whose own code is there as well is one without a body. And everywhere, if its own code says too little.
    fn as_told(&mut self, who: Set) -> Set {
        if !self.program.has_words() {
            return who;
        }
        let told = |follow: &Self, room: u32| match follow.rooms.room(room) {
            Room::Code(fun, is_table) if follow.program.is_told(fun) && (follow.by_words || follow.known.is_told(fun)) => Some(Room::Name(fun.0, function(&follow.rooms.units[fun.0 as usize], fun).symbol, is_table)),
            // any other: then its own code gets followed, as everywhere else
            _ => None,
        };
        if !self.rooms.sets.atoms(who).iter().any(|atom| told(self, atom.room).is_some()) {
            return who;
        }
        let mut all = self.rooms.sets.atoms(who).to_vec();
        for atom in &mut all {
            if let Some(room) = told(self, atom.room) {
                atom.room = self.rooms.number(room);
            }
        }
        self.rooms.sets.of(self.rooms.sets.flags(who), all)
    }

    /// Is one of these a function without a body that calls what it's handed?
    fn is_among_his(&self, who: Set) -> bool {
        self.rooms.sets.atoms(who).iter().any(|atom| match self.rooms.room(atom.room) {
            Room::Name(unit, name, _) => self.said(unit, name).is_some_and(|one| one.open.is_none() && one.calls != Calls::Nobody),
            Room::World | Room::Numbers | Room::Steady | Room::Anywhere | Room::Code(..) | Room::Constant(_) | Room::Own(_) | Room::Made(..) => false,
            Room::In(_) | Room::Behind(..) | Room::Each(..) | Room::Far(_) | Room::Answer(..) | Room::Thrown(_) | Room::Theirs | Room::Apart(..) => false,
        })
    }

    /// Somebody gives any of these addresses, or a number that nobody here has chosen.
    fn any_of(&mut self, all: Set, kind: &Kind) -> Held {
        let number = self.rooms.sets.and(all, Sets::marks(GIVEN));
        self.shape(kind, &mut |_, kind| if *kind == Kind::Address { all } else { number })
    }

    fn also(&mut self, sum: &mut Done, one: Done) {
        for (sum, one) in [(&mut sum.back, one.back), (&mut sum.crash, one.crash), (&mut sum.ever, one.ever)] {
            match (sum, one) {
                (Some(sum), Some(one)) => _ = sum.join(&one, &mut self.rooms.sets),
                (sum @ None, one) => *sum = one,
                (Some(_), None) => {}
            }
        }
        sum.gives = self.either(&sum.gives.clone(), &one.gives);
        sum.throws = self.rooms.sets.and(sum.throws, one.throws);
    }

    fn run_known(&mut self, room: Room, way: u32, args: &Args, kind: &Kind, by: By) -> Done {
        match room {
            Room::Code(fun, is_table) => {
                self.is_table(is_table);
                self.apply(fun, way, args)
            }
            Room::Name(unit, name, is_table) => {
                self.is_table(is_table);
                self.run_outsider(unit, name, way, args, kind, by)
            }
            Room::World | Room::Numbers | Room::Steady | Room::Anywhere | Room::Constant(_) | Room::Own(_) | Room::Made(..) | Room::In(_) => self.run_strange(args, kind),
            Room::Behind(..) | Room::Each(..) | Room::Far(_) | Room::Answer(..) | Room::Thrown(_) | Room::Theirs | Room::Apart(..) => self.run_strange(args, kind),
        }
    }

    /// Whoever got a table with functions calls one of them. That counts if it's another function of the project.
    fn is_table(&mut self, is_table: bool) {
        self.verdict.is_table |= is_table && self.to_ours && !self.active.is_empty();
    }

    /// The way to a call in a call. The same function in the same call again is the same way: otherwise it would never end.
    fn way(&mut self, above: u32, call: u64, target: u64) -> u32 {
        let mut one = above;
        while let Some(way) = self.ways.get(one.wrapping_sub(FURTHER) as usize) {
            if (way.mark, way.target) == (call, target) {
                return one;
            }
            one = way.above;
        }
        if let Some(known) = self.ways_at.get(&(above, call, target)) {
            return *known;
        }
        let key = mark((self.ways.get(above.wrapping_sub(FURTHER) as usize).map_or(above as u64, |one| one.key), call, target));
        let way = FURTHER + self.ways.len() as u32;
        self.ways.push(Way { above, mark: call, target, key });
        self.ways_at.insert((above, call, target), way);
        way
    }

    /// Everything that somebody gets there.
    fn all_of(&mut self, args: &Args) -> Set {
        match args {
            Args::All(all) => *all,
            Args::Each(all) => all.iter().fold(NEW, |sum, one| {
                let one = self.one(&one.held);
                self.rooms.sets.and(sum, one)
            }),
        }
    }

    /// Nobody knows what it does, and nobody ever will.
    fn run_strange(&mut self, args: &Args, kind: &Kind) -> Done {
        let all = self.all_of(args);
        self.rooms.let_out(all, ANYBODY, 0);
        self.rooms.turn();
        let gives = self.shape(kind, &mut |_, _| Sets::marks(STRANGE));
        let now = self.rooms.now.clone();
        Done { back: Some(now.clone()), gives, crash: Some(now), throws: Sets::marks(STRANGE), ever: None }
    }

    /// Only a caller knows who that is. So he has to look at it, and until then it's one more thing that this function does.
    fn run_unknown(&mut self, way: u32, who: Set, args: &Args, kind: &Kind, by: By) -> Done {
        let all = self.all_of(args);
        self.rooms.let_out(all, SOMEBODY, 0);
        self.rooms.turn_of_somebody();
        let way = self.note(way, who, args, kind, by, self.is_later);
        if by.is_outsider() {
            // He has it now, like everything else that he gets from others
            let theirs = self.rooms.theirs();
            let gives = self.any_of(theirs, kind);
            let now = self.rooms.now.clone();
            return Done { back: Some(now.clone()), gives, crash: Some(now), throws: theirs, ever: None };
        }
        let mut part = 0;
        let gives = self.shape(kind, &mut |follow, kind| {
            part += 1;
            let off = if matches!(kind, Kind::Address | Kind::Num(64..) | Kind::Float(64)) { Off::START } else { Off::BITS };
            let one = follow.rooms.address(Room::Answer(way, part - 1), off);
            if *kind != Kind::Address {
                // A number that nobody knows anything about, if somebody ever takes it for an address
                follow.rooms.take(one);
            }
            one
        });
        let throws = self.rooms.address(Room::Thrown(way), Off::START);
        let now = self.rooms.now.clone();
        Done { back: Some(now.clone()), gives, crash: Some(now), throws, ever: None }
    }

    /// Somebody without a body calls another one. Whatever that one can get at, he can get at as well, so he calls it himself. What's left is how the other one does things.
    fn adds(&mut self, manner: &mut Manner, unit: u32, name: SymId) {
        let worst = Outside::unasked();
        let other = self.said(unit, name).filter(|one| one.open.is_none());
        manner.adds(other.unwrap_or(&worst));
        if self.is_shown {
            eprintln!("{}he calls {} as well: {manner:?}", "  ".repeat(self.active.len() + 1), self.program.shown(self.rooms.units[unit as usize].name(name)));
        }
        // He starts something that goes on, so whoever runs all this has to look at what that finds then
        self.starts_more |= manner.is_later && !self.goes_on;
    }

    /// By this number, whoever calls this function knows a call in there again, or a room (`which`) that's new in there. If somebody in the same circle has already said that he
    /// does that, it's the same one however often they've called each other until then.
    pub fn mark_of(&self, way: u32, which: Option<u64>) -> u64 {
        let key = self.ways.get(way.wrapping_sub(FURTHER) as usize).map_or(way as u64, |one| one.key);
        let (mut above, mut last) = (way, None);
        while let Some(one) = self.ways.get(above.wrapping_sub(FURTHER) as usize) {
            // Small numbers are steps in between
            last = last.or((one.mark > u8::MAX as u64).then_some(one.mark));
            above = one.above;
        }
        match (which, last) {
            (None, Some(last)) if above == CIRCLE => last,
            (Some(which), _) if above == CIRCLE => if way == CIRCLE { which } else { mark((key, which)) },
            (which, _) => mark((self.fun, key, which)),
        }
    }

    /// Whoever calls this function has to look at that call as well. It gives the way by which it's known. If something else calls the same with the same, that's one call: otherwise
    /// there'd be more of them with each level, since each way through a function that drops something has a call of its own.
    fn note(&mut self, way: u32, who: Set, args: &Args, kind: &Kind, by: By, is_later: bool) -> u32 {
        let mark = self.mark_of(way, None);
        let known = self.noted.get(&way).copied().filter(|at| self.calls[*at].1.is_like(by, kind));
        let known = known.or_else(|| self.calls.iter().position(|(_, one)| one.is_like(by, kind) && (one.mark == mark || one.who == who && one.args == *args)));
        let at = known.unwrap_or(self.calls.len());
        self.noted.insert(way, at);
        if at == self.calls.len() {
            self.calls.push((way, Call { who, args: args.clone(), kind: kind.clone(), by, is_later, mark }));
            return way;
        }
        let old = self.calls[at].1.clone();
        let who = self.rooms.sets.grow(old.who, who);
        let args = match (&old.args, args) {
            (Args::Each(a), Args::Each(b)) if a.len() == b.len() => Args::Each(a.iter().zip(b).map(|(a, b)| self.arg(a, b)).collect()),
            (Args::Each(_) | Args::All(_), Args::Each(_) | Args::All(_)) => {
                let (one, other) = (self.all_of(&old.args), self.all_of(args));
                Args::All(self.rooms.sets.grow(one, other))
            }
        };
        self.calls[at].1 = Call { who, args, is_later: old.is_later || is_later, ..old };
        self.calls[at].0
    }

    /// The same input as it was until now, and as it is this time.
    fn arg(&mut self, old: &Arg, more: &Arg) -> Arg {
        Arg { held: self.join(&old.held, &more.held), kind: old.kind.clone(), exact: old.exact.filter(|_| old.exact == more.exact) }
    }

    /// That gets called at any time from now on, maybe by another thread, and maybe when this function is long over. `run` does it, and gives what comes back.
    fn at_any_time(&mut self, mut run: impl FnMut(&mut Self) -> Set) -> Set {
        // What it leaves somewhere may be there from now on
        let before = std::mem::replace(&mut self.goes_on, true);
        let found = run(self);
        if self.is_later {
            self.goes_on = before;
            return found;
        }
        // And it finds whatever this function does until its end, and what others do meanwhile
        let after = self.rooms.now.clone();
        self.rooms.now.join(&self.ever, &mut self.rooms.sets);
        self.rooms.turn();
        (self.uses_ever, self.is_later) = (true, true);
        let more = run(self);
        (self.is_later, self.goes_on) = (false, before);
        self.rooms.now = after;
        self.rooms.sets.and(found, more)
    }

    /// May a caller do something to this after this function is over?
    fn is_seen(&mut self, one: Set) -> bool {
        let all = self.rooms.reach(one);
        self.rooms.sets.atoms(all).iter().any(|atom| self.rooms.is_open(atom.room) || self.rooms.is_own(atom.room) && !self.rooms.is_local(atom.room))
    }

    /// One without a body. Whatever he does is said in `Outside`.
    fn run_outsider(&mut self, unit: u32, name: SymId, way: u32, args: &Args, kind: &Kind, by: By) -> Done {
        let text = self.rooms.units[unit as usize].name(name).clone();
        let program = self.program;
        let Some(known) = self.said(unit, name).filter(|one| one.open.is_none()) else {
            if self.is_shown {
                eprintln!("{}nobody says anything about {}", "  ".repeat(self.active.len() + 1), program.shown(&text));
            }
            return self.run_strange(args, kind); // and it's open for that reason
        };
        if known.does == Does::Undefined {
            return Done::default();
        }
        if self.shows_sizes {
            eprintln!("OUTSIDER {:?} {:?} {:?} {:?} {:?}: {}", known.calls, known.has, known.writes, known.keeps, known.does, program.shown(&text));
        }
        if self.is_shown {
            eprintln!("{}{} without a body on {way:x}: {:?}, {:?}, {:?}, {:?}, {:?}, {}, {:?}", "  ".repeat(self.active.len() + 1), program.shown(&text), known.calls, known.runs, known.has, known.writes, known.keeps, known.is_alone, known.does);
        }
        let given = self.given(args);
        if known.code_is_open && self.has_code(given.addresses) {
            self.verdict.is_unsaid = true;
        }
        let mut manner = Manner { keeps: known.keeps, writes: known.writes, is_alone: known.runs_alone(), by_types: known.by_types, has_anything: known.has == Has::Anything, is_later: false, is_twice: known.is_twice };
        let is_plain = known.does == Does::Crashes && program.crashes_plainly(&text);
        if is_plain && (known.keeps, known.writes, manner.is_alone) == (Keeps::Nothing, Writes::Nothing, true) && !self.has_code(given.addresses) {
            // All that it gives to whoever catches that is a text
            return Done { crash: Some(self.rooms.now.clone()), throws: self.rooms.error(), ..Done::default() };
        }
        // He looks at the bytes that lie there, and if there's an address among them, something about it may come out in any way: by what he gives, writes or keeps. Whoever only moves them doesn't look
        let moves = matches!(known.does, Does::Room { .. } | Does::Frees(_) | Does::Resizes { .. } | Does::Crashes | Does::Ends | Does::Undefined);
        let is_silent = *kind == Kind::Nothing && (known.writes, known.keeps, known.calls) == (Writes::Nothing, Keeps::Nothing, Calls::Nobody);
        let looked = if known.hands_on.is_empty() { given.addresses } else { self.given_but(args, known.hands_on).addresses };
        if !self.stays() && !moves && !is_silent {
            // `writev` sends out what the addresses in its list lead to, and not those themselves
            let there = if known.keeps == Keeps::BytesBehind { self.rooms.load(looked, Off::ANY, 8, How::ADDRESS) } else { looked };
            self.rooms.load(there, Off::START, ANY_SIZE, How::NUMBER);
            self.numbers_are_known();
        }
        // Somebody without a body calls what he has got as an address. A number may say where to write, if he takes one for an address, but not whom to call
        let to_call = given.addresses;
        let given = if manner.writes == Writes::Anything { Given { addresses: self.rooms.sets.and(given.addresses, given.numbers), ..given } } else { given };
        let kept = Given { addresses: if known.hands_on.is_empty() { given.addresses } else { looked }, ..given };
        let itself = self.rooms.address(Room::Name(unit, name, false), Off::START);
        // Somebody finds his own things by an address that he gives, or leaves somewhere
        let is_seen = known.calls != Calls::Nobody || known.writes < Writes::There || super::begins::may_lead(kind);
        let (his, mine) = match known.has {
            Has::Anything | Has::Functions | Has::Inputs if !is_seen => (NEW, NEW),
            Has::Anything | Has::Functions | Has::Inputs => {
                let any = self.rooms.anywhere();
                let his = self.rooms.address(Room::Made(way, HIS), any);
                (his, if known.has == Has::Functions { self.rooms.sets.and(his, itself) } else { his })
            }
            Has::New | Has::Empty => (NEW, NEW),
        };
        let begin = self.rooms.sets.and(given.addresses, mine);
        let mut all;
        // What those threw that he called
        let mut thrown = NEW;
        if known.calls == Calls::Nobody {
            all = self.does(way, &manner, args, &kept, begin, his);
        } else {
            let key = self.key(way, mark((unit, name, 1)));
            let mut found = NEW;
            if let Some(memory) = self.memory.get(&key) {
                (found, thrown, manner) = (memory.found, memory.thrown, memory.manner.unwrap_or(manner));
                self.rooms.now.join(&memory.now, &mut self.rooms.sets);
            }
            let has = self.rooms.sets.and(begin, found);
            all = self.does(way, &manner, args, &kept, has, his);
            let (changes, before) = (self.rooms.changes, (found, thrown, manner, self.rooms.now.clone()));
            let who = if to_call == given.addresses {
                all
            } else {
                let has = self.rooms.sets.and(to_call, mine);
                let has = self.rooms.sets.and(has, found);
                self.rooms.reach_by(has, manner.by_types)
            };
            let more = if known.calls == Calls::Now && !manner.is_later {
                let more = self.run_his(way, known.runs, args, (who, all), itself, by, &mut manner, &mut thrown);
                manner.is_later |= std::mem::take(&mut self.starts_more);
                more
            } else {
                let more = self.at_any_time(|follow| follow.run_his(way, known.runs, args, (who, all), itself, by, &mut manner, &mut thrown));
                // Somebody finds what comes back from it
                self.rooms.let_out(more, ANYBODY, 0);
                more
            };
            found = self.rooms.sets.grow(found, more);
            if changes != self.rooms.changes || before != (found, thrown, manner, self.rooms.now.clone()) {
                let has = self.rooms.sets.and(begin, found);
                all = self.does(way, &manner, args, &kept, has, his);
            }
            let is_new = before != (found, thrown, manner, self.rooms.now.clone());
            let memory = self.memory.entry(key).or_default();
            self.rooms.again |= is_new;
            (memory.found, memory.thrown, memory.manner, memory.now) = (found, thrown, Some(manner), self.rooms.now.clone());
        }
        if known.does == Does::Ends {
            // Nobody comes back from there. But until then he has given something away, and somebody may still get to hear that: see `Outside::is_twice`
            return Done { ever: Some(self.rooms.now.clone()), ..Done::default() };
        }
        let gives = self.gives_of_his(known, way, args, &given, all, kind);
        // Also if it's somebody else who does that, and he calls him
        if manner.is_twice {
            self.goes_on_twice();
            self.rooms.now.join(&self.ever, &mut self.rooms.sets);
        }
        let now = self.rooms.now.clone();
        let throws = if program.crashes_plainly(&text) {
            // By itself he only throws something of his own
            let error = self.rooms.error();
            self.rooms.sets.and(error, thrown)
        } else {
            all
        };
        // Whoever gets or frees memory never crashes in Rust: the language leaves it undefined if an allocator does
        let is_memory = matches!(known.does, Does::Room { .. } | Does::Frees(_) | Does::Resizes { .. }) && program.has_crash_hook();
        let crash = (!is_memory).then(|| now.clone());
        if known.does == Does::Crashes {
            return Done { crash, throws, ..Done::default() };
        }
        Done { back: Some(now), gives, crash, throws, ever: None }
    }

    /// From here on there are two of this program, and each address is the same in both. Whatever one of them gives away at any point of this function, the other one may get to hear: through a
    /// pipe, or as the number that a program ends with. So that counts as given away for both.
    fn goes_on_twice(&mut self) {
        (self.uses_ever, self.is_twice) = (true, true);
    }

    /// May somebody who gets these find a function by that?
    fn has_code(&mut self, from: Set) -> bool {
        let all = self.rooms.reach(from);
        if self.rooms.sets.has(all, STRANGE) {
            return true;
        }
        for at in 0.. {
            let Some(Atom { room, .. }) = self.rooms.sets.atom(all, at) else { break };
            let is_code = match self.rooms.room(room) {
                Room::Code(..) | Room::Name(..) => true,
                Room::World | Room::Anywhere => true,
                Room::Numbers | Room::Steady | Room::Constant(_) | Room::Own(_) | Room::Made(..) | Room::Apart(..) => false,
                Room::In(_) | Room::Behind(..) | Room::Each(..) | Room::Far(_) | Room::Answer(..) | Room::Thrown(_) | Room::Theirs => self.may_lead_to_code(room),
            };
            if is_code {
                return true;
            }
        }
        false
    }

    /// What somebody without a body does himself, before and after he calls others: he keeps what he's handed, lets others run, looks at everything that he can get at, and
    /// writes. It gives what he can get at. `his`: the room for whatever he has himself.
    fn does(&mut self, way: u32, manner: &Manner, args: &Args, given: &Given, has: Set, his: Set) -> Set {
        match manner.keeps {
            Keeps::Everything => {
                self.rooms.let_out(given.addresses, ANYBODY, 0);
            }
            Keeps::Bytes | Keeps::BytesBehind => {
                // An address at any place of his inputs, and not some bytes of it: that would be a number already
                let from = if manner.keeps == Keeps::BytesBehind { self.rooms.load(given.addresses, Off::ANY, 8, How::ADDRESS) } else { given.addresses };
                let there = self.rooms.load(from, Off::START, ANY_SIZE, How::ADDRESS);
                self.rooms.let_out(there, ANYBODY, 0);
            }
            Keeps::Nothing => {}
        }
        // An address that somebody gets as a number may come back in many ways, such as in what he works out from it
        if manner.keeps != Keeps::Nothing || !self.stays() {
            self.rooms.let_out(given.numbers, ANYBODY, 0);
        }
        if !manner.is_alone {
            self.rooms.turn();
        }
        if let (Writes::List(list), Args::Each(each)) = (manner.writes, args) {
            self.new_list(way, list, each);
            return has;
        }
        let mut all = self.rooms.reach_by(has, manner.by_types);
        if manner.has_anything {
            all = self.rooms.sets.and(all, Sets::marks(STRANGE));
        }
        self.rooms.mix(his, all, true);
        let first = if let Args::Each(each) = args { each.first().map_or(NEW, |one| if let Held::One(one) = one.held { one } else { NEW }) } else { all };
        match manner.writes {
            Writes::Anything => {
                let any = self.rooms.sets.and(all, Sets::marks(GIVEN));
                self.rooms.mix(all, any, false);
            }
            // It takes no number for an address. What it has from a global without functions, or from one where they never get exchanged, stays like that
            Writes::Typed | Writes::List(_) => {
                let to = self.rooms.sets.with(all, self.rooms.sets.flags(all) & STRANGE);
                let to = self.with_room_for_code(to);
                self.rooms.mix(to, all, true);
            }
            Writes::There => self.rooms.store(first, Off::START, ANY_SIZE, Sets::marks(STRANGE)),
            Writes::Numbers => {
                let size = if let Args::Each(each) = args { each.get(1).and_then(|one| one.exact) } else { None };
                let size = size.map_or(ANY_SIZE, |size| u32::try_from(size).unwrap_or(ANY_SIZE));
                if size > 0 {
                    self.rooms.store(first, Off::START, size, Sets::marks(GIVEN));
                }
            }
            Writes::Nothing => {}
        }
        all
    }

    /// Where somebody who goes by types may leave something that has functions in it. In Java and .NET, everything in memory is of the type that the program says: whoever puts an object
    /// somewhere has one that fits there, and no number ever becomes an address. So if nothing behind an input can have a function in it by its type, whatever a library puts there has none
    /// either, and nobody ever finds a function there. (`has_code` is true as soon as somebody else may have written a class that fits.) Data may still get there, and a caller may change that:
    /// but there's no room for a function in such data, so nobody has to follow it. In C and Rust, types promise nothing here.
    fn with_room_for_code(&mut self, to: Set) -> Set {
        if !self.stays() || !goes_by_types() {
            return to;
        }
        let all: Vec<Atom> = self.rooms.sets.atoms(to).to_vec();
        let without: Vec<u32> = all.iter().map(|one| one.room).filter(|room| match self.rooms.room(*room) {
            Room::In(_) | Room::Behind(..) | Room::Each(..) | Room::Far(_) => !self.may_lead_to_code(*room),
            Room::Answer(..) | Room::Thrown(_) | Room::Theirs | Room::Apart(..) => false,
            Room::World | Room::Numbers | Room::Steady | Room::Anywhere | Room::Code(..) | Room::Name(..) | Room::Constant(_) | Room::Own(_) | Room::Made(..) => false,
        }).collect();
        if without.is_empty() { to } else { self.rooms.sets.only(to, !0, |atom| !without.contains(&atom.room)) }
    }

    /// See `Writes::List`. Nobody finds anything by the numbers: they only say how many items there are, or for how many there's room.
    fn new_list(&mut self, way: u32, list: List, each: &[Arg]) {
        let input = |follow: &mut Self, at: u8| each.get(at as usize).map_or(Sets::marks(STRANGE), |one| follow.one(&one.held));
        let (to, place) = (input(self, 0), Off::exactly(list.address_at as i64));
        let old = match list.items {
            Items::Same => self.rooms.load(to, place, 8, How::ADDRESS),
            Items::Of(at) => {
                let other = input(self, at);
                self.rooms.load(other, place, 8, How::ADDRESS)
            }
            Items::Behind(at) => input(self, at),
            Items::Nothing => NEW,
        };
        let made = self.rooms.address(Room::Made(way, FRESH), Off::START);
        self.rooms.copy(made, Off::START, old, ANY_SIZE, None, false, false);
        // An empty list has the address of nothing, and that's a small number
        let address = self.rooms.sets.and(made, Sets::marks(SMALL));
        self.rooms.store(to, place, 8, address);
        for at in list.numbers_at {
            self.rooms.store(to, Off::exactly(*at as i64), 8, Sets::marks(SMALL));
        }
    }

    /// What somebody without a body gives.
    fn gives_of_his(&mut self, known: &Outside, way: u32, args: &Args, given: &Given, all: Set, kind: &Kind) -> Held {
        let new = |follow: &mut Self, from: Set| {
            let made = follow.rooms.address(Room::Made(way, FRESH), Off::START);
            if from != NEW {
                follow.rooms.copy(made, Off::START, from, ANY_SIZE, None, true, false);
            }
            made
        };
        let or_null = |follow: &mut Self, made: Set, may_fail: bool| Held::One(if may_fail { follow.rooms.sets.and(made, Sets::marks(ZERO)) } else { made });
        match (&known.does, known.has) {
            (Does::Room { size: _, is_zero, may_fail }, _) => {
                let made = new(self, NEW);
                if *is_zero {
                    self.rooms.store(made, Off::START, ANY_SIZE, Sets::marks(ZERO));
                }
                or_null(self, made, *may_fail)
            }
            (Does::Resizes { at, size: _, may_fail }, _) => {
                let old = match args {
                    Args::Each(each) => each.get(*at).map_or(Held::default(), |one| one.held.clone()),
                    Args::All(all) => Held::One(*all),
                };
                let old = self.one(&old);
                let made = new(self, old);
                or_null(self, made, *may_fail)
            }
            (Does::Frees(_), _) => Held::One(Sets::marks(SMALL)),
            (_, Has::New | Has::Empty) => {
                let from = if known.has == Has::New { given.addresses } else { NEW };
                let made = new(self, from);
                self.shape(kind, &mut |follow, kind| if *kind == Kind::Address { follow.rooms.sets.and(made, Sets::marks(ZERO)) } else { Sets::marks(GIVEN) })
            }
            // Any of these addresses, or a number that nobody here has chosen
            (_, Has::Inputs | Has::Functions | Has::Anything) => {
                let number = if known.writes == Writes::Anything { self.rooms.bits(all) } else { NEW };
                let number = self.rooms.sets.and(number, Sets::marks(GIVEN));
                self.shape(kind, &mut |_, kind| if *kind == Kind::Address { all } else { number })
            }
        }
    }

    /// The same without these inputs.
    fn given_but(&mut self, args: &Args, but: &[u8]) -> Given {
        match args {
            Args::All(_) => self.given(args),
            Args::Each(all) => {
                let mut given = Given { addresses: NEW, numbers: NEW };
                all.iter().zip(0..).filter(|one| !but.contains(&one.1)).for_each(|(one, _)| self.split(&one.held, &one.kind, &mut given));
                given
            }
        }
    }

    fn given(&mut self, args: &Args) -> Given {
        let mut given = Given { addresses: NEW, numbers: NEW };
        match args {
            Args::All(all) => given.addresses = *all,
            Args::Each(all) => all.iter().for_each(|one| self.split(&one.held, &one.kind, &mut given)),
        }
        given
    }

    fn split(&mut self, held: &Held, kind: &Kind, into: &mut Given) {
        if let (Held::Many(all), Kind::Many(kinds, _)) = (held, kind)
            && all.len() == kinds.len()
        {
            return all.iter().zip(kinds.iter()).for_each(|(one, kind)| self.split(one, &kind.1, into));
        }
        let mut one = self.one(held);
        let is_number = matches!(kind, Kind::Num(_) | Kind::Float(_));
        // An address that's made of what only a caller knows, and nobody will tell him that
        if !is_number && !self.stays() && self.rooms.sets.atoms(one).iter().any(|atom| atom.off.is_bits()) {
            one = self.rooms.sets.and(one, Sets::marks(MADE));
        }
        let to = if is_number { &mut into.numbers } else { &mut into.addresses };
        *to = self.rooms.sets.and(*to, one);
    }

    /// Somebody without a body calls others, and this is what comes back from them.
    #[allow(clippy::too_many_arguments)]
    fn run_his(&mut self, way: u32, runs: Runs, args: &Args, (who, all): (Set, Set), itself: Set, by: By, manner: &mut Manner, thrown: &mut Set) -> Set {
        // If he hands on whatever he has, nobody can follow the library's own code with that. So for everybody who gets called in there, the table's words count. If each input is known, it's a call like any other
        let was = self.by_words;
        self.by_words |= !runs.says_all();
        let found = self.run_his_by_words(way, runs, args, (who, all), itself, by, manner, thrown);
        self.by_words = was;
        found
    }

    fn run_his_by_words(&mut self, way: u32, runs: Runs, args: &Args, (who, all): (Set, Set), itself: Set, by: By, manner: &mut Manner, thrown: &mut Set) -> Set {
        let Args::Each(each) = args else { return self.run_all(way, (who, who), all, itself, manner, thrown) };
        let input = |at: u8| each.get(at as usize).cloned().unwrap_or(Arg { held: Held::One(Sets::marks(STRANGE)), kind: Kind::Address, exact: None });
        // Each of them with the item that it stands in, if there's one
        let (mut called, mut found) = (vec![], NEW);
        let gets = match runs {
            Runs::All => return self.run_all(way, (who, who), all, itself, manner, thrown),
            Runs::Some(these) => {
                for (one, at) in these.iter().zip(0..) {
                    let way = self.way(way, 10, at);
                    let more = self.run_his_by_words(way, *one, args, (who, all), itself, by, manner, thrown);
                    found = self.rooms.sets.and(found, more);
                }
                return found;
            }
            Runs::Inputs(which, gets) => {
                for at in which {
                    called.push((self.one(&input(*at).held), NEW));
                }
                gets
            }
            Runs::Behind(at, off, gets) => {
                let from = self.one(&input(at).held);
                called.push((self.rooms.load(from, Off::exactly(off as i64), 8, How::ADDRESS), NEW));
                gets
            }
            Runs::Each(Each { list: (at, behind), size, who, gets }) => {
                // A text without any values has an odd number there, by which the library knows that (`fmt::Arguments::as_str`). No list lies at an odd place, nor at one that's nearly null. At any other fixed place there may be one
                if behind.is_none() && input(at).exact.is_some_and(|one| one % 2 == 1 || one < 4096) {
                    return found;
                }
                let mut list = self.one(&input(at).held);
                if let Some(off) = behind {
                    list = self.rooms.load(list, Off::exactly(off as i64), 8, How::ADDRESS);
                }
                for item in self.rooms.items(list, size) {
                    called.push((self.rooms.load(item, Off::exactly(who as i64), 8, How::ADDRESS), item));
                }
                gets
            }
        };
        for (at, (who, item)) in called.into_iter().enumerate() {
            // Null: there's nobody to call
            if self.rooms.sets.many(who) == 0 && self.rooms.sets.flags(who) & !(ZERO | SMALL) == 0 && who != NEW {
                continue;
            }
            let handed = self.handed_by_him(each, gets, item, all);
            let way = self.way(way, 3, at as u64);
            let before = self.rooms.now.clone();
            if self.is_later && self.is_seen_with(who, &handed) {
                self.note(way, who, &handed, &Kind::Address, by, true);
            }
            let done = self.run(way, who, &handed, &Kind::Address, by);
            self.is_back(before, &done);
            *thrown = self.rooms.sets.and(*thrown, done.throws);
            // A number isn't found by anybody, and neither is a part of an address
            let gives = self.one(&done.gives);
            let gives = self.rooms.sets.only(gives, STRANGE, |atom| !atom.off.is_bits());
            found = self.rooms.sets.and(found, gives);
        }
        found
    }

    /// What somebody without a body hands the one that he calls. `item`: the one in which that one stands, if it's in a list.
    fn handed_by_him(&mut self, each: &[Arg], gets: &[Gets], item: Set, all: Set) -> Args {
        let input = |at: u8| each.get(at as usize).cloned().unwrap_or(Arg { held: Held::One(Sets::marks(STRANGE)), kind: Kind::Address, exact: None });
        let address = |one: Set| Arg { held: Held::One(one), kind: Kind::Address, exact: None };
        let mut handed = vec![];
        let anything = Arg { held: Held::One(self.rooms.sets.and(all, Sets::marks(STRANGE))), kind: Kind::Address, exact: None };
        for one in gets {
            handed.push(match *one {
                Gets::Input(at) => input(at),
                Gets::Item(list, size) => {
                    let list = self.one(&input(list).held);
                    let further = Off::many(input(size).exact.unwrap_or(1).max(1), 0);
                    Arg { held: Held::One(self.rooms.further(list, further)), kind: Kind::Address, exact: None }
                }
                Gets::Behind(at) => {
                    let from = self.one(&input(at).held);
                    Arg { held: Held::One(self.rooms.reach(from)), kind: Kind::Address, exact: None }
                }
                Gets::At(at, off) => {
                    let from = self.one(&input(at).held);
                    Arg { held: Held::One(self.rooms.load(from, Off::exactly(off as i64), 8, How::ADDRESS)), kind: Kind::Address, exact: None }
                }
                Gets::InItem(off) => address(self.rooms.load(item, Off::exactly(off as i64), 8, How::ADDRESS)),
                Gets::Own(name) => match self.program.global_named(name) {
                    Some(one) => address(self.rooms.address(Room::Constant(one), Off::START)),
                    None => anything.clone(),
                },
                Gets::Number => Arg { held: Held::One(Sets::marks(GIVEN)), kind: Kind::Num(64), exact: None },
                Gets::Anything => anything.clone(),
            });
        }
        // Nobody has said what the others are
        handed.resize(handed.len().max(MOST_HANDED), anything);
        Args::Each(handed)
    }

    fn is_seen_with(&mut self, who: Set, args: &Args) -> bool {
        let all = self.all_of(args);
        let all = self.rooms.sets.and(all, who);
        self.is_seen(all)
    }

    /// It was called by somebody else, and he goes on, whether it came back or not.
    fn is_back(&mut self, before: Now, done: &Done) {
        self.rooms.now = before;
        for now in [&done.back, &done.crash, &done.ever].into_iter().flatten() {
            self.rooms.now.join(now, &mut self.rooms.sets);
        }
    }

    /// Which of the first ones of those who call whatever they can get at has this function already?
    fn heap_of(&self, room: u32, first: usize) -> Option<usize> {
        let is_code = match self.rooms.room(room) {
            Room::Code(..) | Room::Name(..) => true,
            Room::World | Room::Numbers | Room::Steady | Room::Anywhere | Room::Constant(_) | Room::Own(_) | Room::Made(..) | Room::Apart(..) => false,
            Room::In(_) | Room::Behind(..) | Room::Each(..) | Room::Far(_) | Room::Answer(..) | Room::Thrown(_) | Room::Theirs => true,
        };
        if is_code { self.heaps[..first].iter().rposition(|heap| self.rooms.is_among(room, heap.calls)) } else { None }
    }

    /// He gets these as well, and gives anything that he has.
    fn gives_to(&mut self, heap: usize, more: Set) -> Set {
        let Heap { all, goes_on, .. } = self.heaps[heap];
        let more = self.rooms.beyond(more, all);
        let more = self.rooms.sets.and(self.heaps[heap].more, more);
        self.heaps[heap].more = more;
        self.heaps[heap].starts_more |= self.goes_on && !goes_on;
        self.rooms.sets.and(all, more)
    }

    /// Somebody without a body calls every function in `who`, and each of them gets whatever he has: `all`. It gives what he has got by that. `calls`: see `Heap`.
    fn run_all(&mut self, way: u32, (who, calls): (Set, Set), all: Set, itself: Set, manner: &mut Manner, thrown: &mut Set) -> Set {
        let (who, calls) = (self.as_told(who), self.as_told(calls));
        let mut found = NEW;
        let mut unknown = vec![];
        // He may also take a number for an address, and then nobody knows what lies there
        let takes_numbers = manner.writes == Writes::Anything && self.rooms.sets.has(all, GIVEN);
        let args = Args::All(if takes_numbers { self.rooms.sets.and(all, Sets::marks(STRANGE)) } else { all });
        let mut functions = vec![];
        let others = self.heaps.len();
        self.heaps.push(Heap { all, calls, more: NEW, goes_on: self.goes_on, starts_more: false });
        for at in 0.. {
            let Some(atom) = self.rooms.sets.atom(who, at) else { break };
            if itself == self.rooms.sets.one(atom.room, Off::START) {
                continue;
            }
            match self.rooms.room(atom.room) {
                Room::Code(fun, _) => {
                    if let Some(heap) = self.heap_of(atom.room, others) {
                        let more = self.gives_to(heap, all);
                        found = self.rooms.sets.and(found, more);
                        *thrown = self.rooms.sets.and(*thrown, more);
                        continue;
                    }
                    functions.push(atom);
                    let way = self.way(way, 1, mark(fun));
                    let before = self.rooms.now.clone();
                    let done = self.apply(fun, way, &args);
                    self.is_back(before, &done);
                    let gives = self.one(&done.gives);
                    found = self.rooms.sets.and(found, gives);
                    found = self.rooms.sets.and(found, done.throws);
                    *thrown = self.rooms.sets.and(*thrown, done.throws);
                }
                Room::Name(unit, name, _) => self.adds(manner, unit, name),
                Room::In(_) | Room::Behind(..) | Room::Each(..) | Room::Far(_) | Room::Answer(..) | Room::Thrown(_) | Room::Theirs => {
                    if !self.may_lead_to_code(atom.room) {
                        continue;
                    }
                    match self.heap_of(atom.room, others) {
                        Some(heap) => {
                            let more = self.gives_to(heap, all);
                            found = self.rooms.sets.and(found, more);
                            *thrown = self.rooms.sets.and(*thrown, more);
                        }
                        None => unknown.push(atom),
                    }
                }
                Room::Apart(..) | Room::World | Room::Numbers | Room::Steady | Room::Anywhere | Room::Constant(_) | Room::Own(_) | Room::Made(..) => {}
            }
        }
        if self.is_later && !functions.is_empty() && self.is_seen(all) {
            let who = self.rooms.sets.of(0, functions);
            let way = self.way(way, 4, 0);
            self.note(way, who, &args, &Kind::Address, if manner.by_types { By::Typed } else { By::Outsider }, true);
        }
        if !unknown.is_empty() {
            let who = self.rooms.sets.of(0, unknown);
            if self.is_shown {
                eprintln!("{}somebody without a body calls what only a caller knows: {}", "  ".repeat(self.active.len() + 1), self.rooms.text(who));
            }
            let way = self.way(way, 2, 0);
            let done = self.run_unknown(way, who, &args, &Kind::Address, if manner.by_types { By::Typed } else { By::Outsider });
            let gives = self.one(&done.gives);
            found = self.rooms.sets.and(found, gives);
            *thrown = self.rooms.sets.and(*thrown, done.throws);
        }
        if self.rooms.sets.has(who, STRANGE | PLAIN | self.made_of_code()) {
            *thrown = self.rooms.sets.and(*thrown, Sets::marks(STRANGE));
            self.is_strange(true);
            if self.is_shown {
                eprintln!("{}somebody without a body finds something strange: {}", "  ".repeat(self.active.len() + 1), self.rooms.text(who));
            }
        }
        let heap = self.heaps.pop();
        self.starts_more |= heap.as_ref().is_some_and(|one| one.starts_more);
        self.rooms.sets.and(found, heap.map_or(NEW, |one| one.more))
    }

    /// Somebody without a body calls these, and only this function knows who they are. He has already called whatever else is in `all`. `None`: he hasn't called any of it yet.
    fn run_for(&mut self, way: u32, who: Option<Set>, all: Set, kind: &Kind, by_types: bool) -> Done {
        let key = self.key(way, 7);
        let mut manner = Manner { keeps: Keeps::Nothing, writes: Writes::Nothing, is_alone: true, by_types, has_anything: false, is_later: false, is_twice: false };
        let mut found = NEW;
        if let Some(memory) = self.memory.get(&key) {
            (found, manner) = (memory.found, memory.manner.unwrap_or(manner));
            self.rooms.now.join(&memory.now, &mut self.rooms.sets);
        }
        let has = self.rooms.sets.and(all, found);
        let all = self.does(way, &manner, &Args::All(has), &Given { addresses: has, numbers: NEW }, has, NEW);
        // They hand each other something new, so now all of them get that, and he calls whatever lies behind it
        let who = who.filter(|_| found == NEW).unwrap_or(all);
        let before = (found, manner, self.rooms.now.clone());
        let was = std::mem::replace(&mut self.by_words, true);
        let more = if manner.is_later {
            // One of them keeps what it gets, and calls that later on, as `on_exit` does
            let more = self.at_any_time(|follow| follow.run_all(way, (who, all), all, NEW, &mut manner, &mut NEW.clone()));
            self.rooms.let_out(more, ANYBODY, 0);
            more
        } else {
            let before = std::mem::take(&mut self.starts_more);
            let more = self.run_all(way, (who, all), all, NEW, &mut manner, &mut NEW.clone());
            manner.is_later |= self.starts_more;
            // Whoever calls all of this, and has no body either, goes on with it
            self.starts_more = before || self.starts_more && !self.heaps.is_empty();
            more
        };
        self.by_words = was;
        if manner.is_twice {
            self.goes_on_twice();
            self.rooms.now.join(&self.ever, &mut self.rooms.sets);
        }
        let more = self.rooms.beyond(more, all);
        found = self.rooms.sets.grow(found, more);
        self.rooms.again |= before != (found, manner, self.rooms.now.clone());
        let memory = self.memory.entry(key).or_default();
        (memory.found, memory.manner, memory.now) = (found, Some(manner), self.rooms.now.clone());
        let has = self.rooms.sets.and(all, more);
        let gives = self.any_of(has, kind);
        let now = self.rooms.now.clone();
        Done { back: Some(now.clone()), gives, crash: Some(now), throws: has, ever: None }
    }

    /// Places behind something that only a caller knows, as often as many steps further.
    fn repeated(&mut self, one: Set) -> Set {
        if !self.rooms.sets.atoms(one).iter().any(|atom| atom.off != Off::START && self.rooms.is_open(atom.room)) {
            return one;
        }
        let all: Vec<Atom> = self.rooms.sets.atoms(one).iter().map(|atom| if self.rooms.is_open(atom.room) { Atom { off: atom.off.repeated(), ..*atom } } else { *atom }).collect();
        self.rooms.sets.of(self.rooms.sets.flags(one), all)
    }

    /// What each part of each input gets.
    fn slots(&mut self, fun: Fun, args: &Args) -> Vec<Set> {
        let params = &function(&self.rooms.units[fun.0 as usize], fun).params;
        let mut found = vec![];
        let all = match args {
            Args::Each(all) => all,
            // Each input gets what fits by its type
            Args::All(all) => {
                let addresses = self.rooms.sets.with(*all, self.rooms.sets.flags(*all) & !(GIVEN | COUNTED));
                let numbers = self.rooms.sets.and(*all, Sets::marks(GIVEN));
                params.iter().for_each(|(_, kind)| kinds_in(kind, &mut |one| found.push(if *one == Kind::Address { addresses } else { numbers })));
                return found;
            }
        };
        for (at, (_, kind)) in params.iter().enumerate() {
            let many = leaves(kind);
            let Some(one) = all.get(at) else {
                found.extend((0..many).map(|_| Sets::marks(STRANGE)));
                continue;
            };
            let mut parts = vec![];
            flat(&one.held, &mut parts);
            if parts.len() != many {
                // Who calls it takes it for something else than it is
                let one = self.one(&one.held);
                parts = vec![one; many];
            }
            found.append(&mut parts);
        }
        found
    }

    /// `old`: what it was until now.
    fn slots_and(&mut self, old: &[Set], more: &[Set]) -> Vec<Set> {
        std::iter::zip(old, more).map(|(old, more)| self.rooms.sets.grow(*old, *more)).collect()
    }

    /// Where it stands in `memory`. What happens at some time later on has nothing to do with what happens now.
    fn key(&self, way: u32, target: u64) -> (u32, u64) {
        (way, target.wrapping_add(self.is_later as u64))
    }

    /// Puts what a function does into the memory of this one.
    fn apply(&mut self, fun: Fun, way: u32, args: &Args) -> Done {
        // It leads back to the one who calls it, so there may be no room left for one more call, whether that ever ends or not
        let is_deep = self.program.deep_calls_crash && self.circle.contains_key(&fun);
        // It only runs once, so maybe it has run already, or is running just now, and then whoever calls it goes on at once
        let is_start = self.program.starts.contains(&fun);
        let before = (is_deep || is_start).then(|| self.rooms.now.clone());
        let mut done = self.apply_one(fun, way, args);
        let Some(before) = before else { return done };
        let also = |now: Option<Now>, sets: &mut Sets| {
            let mut sum = before.clone();
            now.iter().for_each(|one| _ = sum.join(one, sets));
            Some(sum)
        };
        if is_deep {
            done.crash = also(done.crash, &mut self.rooms.sets);
            let error = self.rooms.error();
            done.throws = self.rooms.sets.and(done.throws, error);
        }
        if is_start {
            done.back = also(done.back, &mut self.rooms.sets);
        }
        done
    }

    fn apply_one(&mut self, fun: Fun, way: u32, args: &Args) -> Done {
        let (all, is_circle) = match (self.words.filter(|_| self.by_words), self.circle.get(&fun)) {
            (Some(words), _) => match words.get(fun) {
                Some(effects) => (vec![effects.clone()], false),
                // By words it's open for everybody
                None => {
                    self.is_strange(true);
                    return Done::default();
                }
            },
            // None: it's looked at once more when somebody knows what this one does
            (None, Some(all)) => (all.clone(), true),
            (None, None) => match self.known.get(fun) {
                Some(effects) => (vec![effects.clone()], false),
                None => {
                    self.verdict.is_much = true;
                    return Done::default();
                }
            },
        };
        if let [effects] = &all[..] {
            return self.apply_effects(fun, effects.clone(), is_circle, way, args);
        }
        // It does one of these, see `needs::solve`
        let (before, mut sum) = (self.rooms.now.clone(), Done::default());
        for (effects, at) in all.into_iter().zip(0..) {
            self.rooms.now = before.clone();
            let way = if at == 0 { way } else { self.way(way, 9, at) };
            let done = self.apply_effects(fun, effects, is_circle, way, args);
            self.also(&mut sum, done);
        }
        sum
    }

    fn apply_effects(&mut self, fun: Fun, effects: Arc<Effects>, is_circle: bool, way: u32, args: &Args) -> Done {
        let mut slots = self.slots(fun, args);
        if is_circle && self.goes_far {
            slots.iter_mut().for_each(|one| *one = self.repeated(*one));
        }
        let key = self.key(way, mark(fun));
        if self.active.contains(&key) {
            // He calls himself in there. So what he does there, he also does with these inputs
            let old = self.memory.get(&key).and_then(|one| one.slots.clone());
            let sum = old.as_ref().map_or_else(|| slots.clone(), |old| self.slots_and(old, &slots));
            self.rooms.again |= old.as_ref() != Some(&sum);
            let memory = self.memory.entry(key).or_default();
            (memory.slots, memory.is_asked) = (Some(sum), true);
            let (gives, throws, now) = (memory.gives.clone(), memory.throws, self.rooms.now.clone());
            return Done { back: Some(now.clone()), gives, crash: Some(now), throws, ever: None };
        }
        if self.active.len() >= MOST_ACTIVE {
            self.verdict.is_much = true;
            return Done::default();
        }
        if self.active.is_empty() {
            self.to_ours = function(&self.rooms.units[fun.0 as usize], fun).is_ours;
        }
        self.active.push(key);
        if self.is_shown {
            let name = self.program.shown(self.rooms.units[fun.0 as usize].name(function(&self.rooms.units[fun.0 as usize], fun).symbol));
            eprintln!("{}{name} on {way:x}: {} rooms, {} calls, work {}, heaps {}", "  ".repeat(self.active.len()), effects.rooms.len(), effects.calls.len(), self.work, self.heaps.len());
        }
        self.rooms.sets.spend(effects.rooms.len() + effects.sets.len() + effects.pieces.len());
        let (rooms, sets) = (vec![NOT_YET; effects.rooms.len()], vec![NOT_YET; effects.sets.len()]);
        let mut numbers = vec![];
        let params = &function(&self.rooms.units[fun.0 as usize], fun).params;
        params.iter().for_each(|(_, kind)| kinds_in(kind, &mut |one| numbers.push(*one != Kind::Address)));
        let was = self.by_words;
        self.by_words |= effects.is_by_words;
        let done = self.apply_with(key, Frame { way, slots, numbers, before: self.rooms.now.clone(), is_circle, rooms, sets, answers: vec![], effects });
        self.by_words = was;
        self.active.pop();
        done
    }

    fn apply_with(&mut self, key: (u32, u64), mut frame: Frame) -> Done {
        let effects = frame.effects.clone();
        // Nobody else gets anything in there, and nobody else gets to do anything
        let is_alone = effects.calls.is_empty() && !effects.turns.ever && effects.rooms.iter().all(|one| one.ever.0 != ANYBODY);
        if effects.calls.is_empty() {
            self.writes(&mut frame, is_alone);
        } else {
            self.calls_others(key, &mut frame);
        }
        let gives = effects.gives.as_ref().map(|one| self.bind_held(&mut frame, one));
        let throws = effects.throws.map(|one| self.bind(&mut frame, one));
        if effects.indexes.0 != NEW {
            let (from, numbers) = (self.bind(&mut frame, effects.indexes.0), self.bind(&mut frame, effects.indexes.1));
            self.moves(from, numbers);
        }
        for (&(a, b, is_order), at) in effects.questions.iter().zip(1..) {
            let (a, b) = (self.bind(&mut frame, a), self.bind(&mut frame, b));
            self.compares((frame.way, at), a, b, is_order);
        }
        if let Some(memory) = self.memory.get(&key) {
            let (old, old_throws, is_asked) = (memory.gives.clone(), memory.throws, memory.is_asked);
            let new = self.join(&old, gives.as_ref().unwrap_or(&Held::One(NEW)));
            let new_throws = self.rooms.sets.grow(old_throws, throws.unwrap_or(NEW));
            self.rooms.again |= is_asked && (&new, new_throws) != (&old, old_throws);
            let memory = self.memory.entry(key).or_default();
            (memory.gives, memory.throws) = (new, new_throws);
        }
        let mut done = Done::default();
        if let Some(gives) = gives {
            done.gives = gives;
            done.back = Some(self.leave(&mut frame, is_alone, effects.turns.back, |told| told.back));
        }
        if let Some(throws) = throws {
            done.throws = throws;
            done.crash = Some(self.leave(&mut frame, is_alone, effects.turns.crash, |told| told.crash));
        }
        done.ever = (!is_alone).then(|| self.rooms.now.clone());
        if effects.is_twice {
            self.goes_on_twice();
            for now in [&mut done.back, &mut done.crash].into_iter().flatten() {
                now.join(&self.ever, &mut self.rooms.sets);
            }
        }
        done
    }

    /// What he writes and leaves to others himself. What he reads there depends on what he writes, and on what others may do.
    fn writes(&mut self, frame: &mut Frame, is_alone: bool) {
        let effects = frame.effects.clone();
        for round in 0.. {
            if self.rooms.is_over() {
                break;
            }
            let changes = self.rooms.changes;
            let before = (!is_alone).then(|| self.rooms.now.clone());
            frame.forget();
            // Whoever reads something in there after others had a turn may find whatever they've done until then. So all that they get in there, they have from the beginning
            self.gets_out(frame, |told| told.ever);
            self.gets_known(frame);
            self.lay_pieces(frame);
            if effects.turns.ever {
                self.rooms.turn();
            }
            if is_alone && !effects.is_late || changes == self.rooms.changes && before.is_none_or(|one| one == self.rooms.now) {
                break;
            }
            if round > MOST_ROUNDS {
                self.verdict.is_much = true;
                break;
            }
        }
    }

    /// The same for somebody who calls what only this function knows. See `Memory`.
    fn calls_others(&mut self, key: (u32, u64), frame: &mut Frame) {
        let effects = frame.effects.clone();
        frame.answers = vec![(Held::default(), NEW); effects.calls.len()];
        if let Some(memory) = self.memory.get(&key) {
            if memory.answers.len() == frame.answers.len() {
                frame.answers = memory.answers.clone();
            }
            self.rooms.now.join(&memory.now, &mut self.rooms.sets);
            if let Some(more) = memory.slots.clone() {
                frame.slots = self.slots_and(&more, &frame.slots);
            }
        }
        self.writes(frame, false);
        let (mut changes, before) = (self.rooms.changes, self.rooms.now.clone());
        let mut is_new = false;
        for (at, call) in effects.calls.iter().enumerate() {
            if self.rooms.is_over() {
                break;
            }
            if changes != self.rooms.changes {
                changes = self.rooms.changes;
                frame.forget();
            }
            let who = self.bind(frame, call.who);
            if who == NEW {
                continue; // it isn't known yet what comes back from another one
            }
            let args = match &call.args {
                Args::Each(all) => Args::Each(all.iter().map(|one| Arg { held: self.bind_held(frame, &one.held), kind: one.kind.clone(), exact: one.exact }).collect()),
                Args::All(all) => Args::All(self.bind(frame, *all)),
            };
            let way = self.way(if frame.is_circle { CIRCLE } else { frame.way }, call.mark, 0);
            let (mut gives, mut throws) = frame.answers[at].clone();
            let mut run = |follow: &mut Self| {
                let before = follow.rooms.now.clone();
                let done = follow.run(way, who, &args, &call.kind, call.by);
                follow.is_back(before, &done);
                gives = follow.join(&gives, &done.gives);
                throws = follow.rooms.sets.grow(throws, done.throws);
                follow.one(&done.gives)
            };
            let mut is_later = call.is_later;
            if !is_later {
                run(self);
                is_later = std::mem::take(&mut self.starts_more);
            }
            if is_later {
                self.at_any_time(run);
                // It may still run when this function is over. So whoever can get at what it has then has to look at it again, and so on all the way up
                if self.is_seen_with(who, &args) {
                    self.note(way, who, &args, &call.kind, call.by, true);
                }
            }
            if effects.turns.ever {
                self.rooms.turn();
            }
            if (&gives, throws) != (&frame.answers[at].0, frame.answers[at].1) {
                frame.answers[at] = (gives, throws);
                frame.forget();
                is_new = true;
            }
        }
        // What he writes may be what came back, or lie where they have put something
        self.writes(frame, false);
        is_new |= before != self.rooms.now;
        let memory = self.memory.entry(key).or_default();
        self.rooms.again |= is_new;
        (memory.answers, memory.now) = (frame.answers.clone(), self.rooms.now.clone());
    }

    /// It comes back, or it crashes: who has got what until then, and may have written there?
    fn leave(&mut self, frame: &mut Frame, is_alone: bool, has_turned: bool, of: impl Fn(&Told) -> (u8, u8)) -> Now {
        let ever = self.rooms.now.clone();
        // If only a caller knows who gets called in there, nobody can tell what has happened until one of its ends and what hasn't
        if !is_alone && frame.effects.calls.is_empty() {
            self.rooms.now = frame.before.clone();
            self.gets_known(frame);
            self.lay_pieces(frame);
            if has_turned {
                self.rooms.turn();
            }
            self.gets_out(frame, of);
        }
        std::mem::replace(&mut self.rooms.now, ever)
    }

    /// The bits of some addresses get known in there. That comes before anything that he writes: he may have found the place by that.
    fn gets_known(&mut self, frame: &mut Frame) {
        let effects = frame.effects.clone();
        let shown = self.bind(frame, effects.shown);
        self.show(shown);
        for (at, told) in effects.rooms.iter().enumerate().filter(|one| one.1.is_taken) {
            // It's gone when he comes back. Until then, only those may get there who get called in there and whom nobody has known in there
            if told.is_local && effects.calls.is_empty() {
                continue;
            }
            let one = self.bind_room(frame, at as u32);
            self.rooms.take(one);
        }
    }

    /// Others get these rooms in there, and may write there.
    fn gets_out(&mut self, frame: &mut Frame, of: impl Fn(&Told) -> (u8, u8)) {
        let effects = frame.effects.clone();
        for (at, told) in effects.rooms.iter().enumerate() {
            let (has, wrote) = of(told);
            if has == ANYBODY {
                let one = self.bind_room(frame, at as u32);
                self.rooms.let_out(one, has, if wrote == ANYBODY { wrote } else { 0 });
            }
        }
    }

    fn lay_pieces(&mut self, frame: &mut Frame) {
        let effects = frame.effects.clone();
        for (at, told) in effects.rooms.iter().enumerate().filter(|one| one.1.pieces.0 < one.1.pieces.1) {
            let to = self.bind_room(frame, at as u32);
            // Whoever gets everything that somebody without a body has goes by types, and finds an address where one belongs. But if he makes one of a number himself, that counts
            let is_number = self.is_number(frame, told.room);
            for piece in &effects.pieces[told.pieces.0 as usize..told.pieces.1 as usize] {
                let (to, at) = self.place_of(to, piece.at);
                self.lay_piece(frame, to, &Piece { at, ..*piece }, is_number || piece.at.is_bits());
            }
        }
    }

    /// Does the one who gets called get that as a number? If he uses it as an address all the same, he has made one of it.
    fn is_number(&self, frame: &Frame, room: Room) -> bool {
        match room {
            Room::In(slot) => frame.numbers.get(slot as usize).is_some_and(|one| *one),
            Room::Behind(_, _, how) => how.is_number,
            Room::World | Room::Numbers | Room::Steady | Room::Anywhere | Room::Code(..) | Room::Name(..) | Room::Constant(_) | Room::Own(_) | Room::Made(..) => false,
            Room::Each(..) | Room::Far(_) | Room::Answer(..) | Room::Thrown(_) | Room::Theirs | Room::Apart(..) => false,
        }
    }

    fn lay_piece(&mut self, frame: &mut Frame, to: Set, piece: &Piece, is_number: bool) {
        let fits = piece.fits || !self.heaps.is_empty() && !is_number;
        let to = if fits { self.with_room_for_code(to) } else { to };
        match piece.lies {
            Lies::Value(one) => {
                let what = self.bind(frame, one);
                self.rooms.lay(to, Piece { lies: Lies::Value(what), fits, ..*piece });
            }
            Lies::Typed(one) => {
                let what = self.bind(frame, one);
                self.rooms.lay(to, Piece { lies: Lies::Typed(what), fits: true, ..*piece });
            }
            Lies::Bytes(room, off, is_late) => {
                let from = self.bind_room(frame, room);
                let from = self.at(from, off);
                let from = self.rooms.taken(from);
                let then = if is_late || frame.before == self.rooms.now { None } else { Some(&mut frame.before) };
                self.rooms.copy(to, piece.at, from, piece.size, then, fits, piece.is_torn);
            }
        }
    }

    /// What he has made of this. `BITS`: he has worked something out from it, and otherwise it's so much further.
    fn at(&mut self, one: Set, off: Off) -> Set {
        // There's no address in it, so it's a number, and that's a large one now
        let is_fixed = self.rooms.sets.many(one) == 0 && off.exact().is_some_and(|at| !(-4096..4096).contains(&at)) && self.rooms.sets.has(one, ZERO | SMALL) && !self.stays();
        if is_fixed { self.rooms.sets.and(one, Sets::marks(COUNTED)) } else { self.rooms.further(one, off) }
    }

    /// The same for somebody who looks there, or writes there: so he has made an address of it.
    fn place_of(&mut self, one: Set, off: Off) -> (Set, Off) {
        if off.is_bits() { (self.rooms.worked_out(one), Off::ANY) } else { (one, off) }
    }

    fn bind_held(&mut self, frame: &mut Frame, held: &Held) -> Held {
        match held {
            Held::One(one) => Held::One(self.bind(frame, *one)),
            Held::Many(all) => Held::Many(all.iter().map(|one| self.bind_held(frame, one)).collect()),
        }
    }

    /// What a value in there is here.
    fn bind(&mut self, frame: &mut Frame, one: Set) -> Set {
        if one < ONLY_MARKS {
            return one;
        }
        let at = (one - ONLY_MARKS) as usize;
        if frame.sets[at] != NOT_YET {
            return frame.sets[at];
        }
        let effects = frame.effects.clone();
        let (from, many, marks) = effects.sets[at];
        let mut sum = Sets::marks(marks);
        for atom in &effects.atoms[from as usize..(from + many) as usize] {
            let room = self.bind_room(frame, atom.room);
            let one = self.at(room, atom.off);
            sum = self.rooms.sets.and(sum, one);
        }
        frame.sets[at] = sum;
        sum
    }

    /// Which addresses here are the ones of this room in there?
    fn bind_room(&mut self, frame: &mut Frame, at: u32) -> Set {
        if frame.rooms[at as usize] != NOT_YET {
            return frame.rooms[at as usize];
        }
        let effects = frame.effects.clone();
        let told = &effects.rooms[at as usize];
        // In case that it leads back to itself
        frame.rooms[at as usize] = NEW;
        let found = match told.room {
            Room::World | Room::Numbers | Room::Steady | Room::Code(..) | Room::Name(..) | Room::Constant(_) => self.rooms.address(told.room, Off::START),
            Room::Anywhere => Sets::marks(STRANGE),
            Room::Own(_) | Room::Made(..) => {
                let which = if let Room::Made(_, which) = told.room { which } else { at as u64 };
                let room = Rooms::made(if frame.is_circle { CIRCLE } else { frame.way }, which);
                if told.is_local { self.rooms.local(room) } else { self.rooms.address(room, Off::START) }
            }
            Room::In(slot) => frame.slots.get(slot as usize).copied().unwrap_or(Sets::marks(STRANGE)),
            Room::Behind(from, off, how) => {
                let is_theirs = matches!(effects.rooms[from as usize].room, Room::Own(_) | Room::Made(..));
                let from = self.bind_room(frame, from);
                let (from, off) = self.place_of(from, off);
                self.load_in(frame, from, off, How { is_late: how.is_late || is_theirs, ..how })
            }
            Room::Each(from, off) => {
                let from = self.bind_room(frame, from);
                let (from, off) = self.place_of(from, off);
                let how = How { is_late: true, ..How::ADDRESS };
                let mut all = self.load_in(frame, from, off, how);
                for round in 0.. {
                    let more = self.load_in(frame, all, off, how);
                    let sum = self.rooms.sets.grow(all, more);
                    if sum == all {
                        break;
                    }
                    if round > MOST_ROUNDS {
                        all = self.rooms.reach(from);
                        break;
                    }
                    all = sum;
                }
                all
            }
            Room::Far(from) => {
                // He takes it for an address, even if it came as a number
                let is_number = self.is_number(frame, effects.rooms[from as usize].room);
                let from = self.bind_room(frame, from);
                let from = if is_number { self.address_of(from) } else { from };
                self.rooms.reach(from)
            }
            Room::Answer(call, part) => {
                let mut parts = vec![];
                let gives = frame.answers[call as usize].0.clone();
                flat(&gives, &mut parts);
                // It gives something else than it was called for
                if (part as usize) < parts.len() { parts[part as usize] } else { self.one(&gives) }
            }
            Room::Thrown(call) => frame.answers[call as usize].1,
            Room::Theirs => {
                let mut all = NEW;
                for (at, told) in effects.rooms.iter().enumerate() {
                    if told.ever.0 >= SOMEBODY && matches!(told.room, Room::Own(_) | Room::Made(..)) {
                        let one = self.bind_room(frame, at as u32);
                        all = self.rooms.sets.and(all, one);
                    }
                }
                for (at, _) in effects.calls.iter().enumerate().filter(|one| one.1.by.is_outsider()) {
                    let (gives, throws) = frame.answers[at].clone();
                    let gives = self.one(&gives);
                    all = self.rooms.sets.and(all, gives);
                    all = self.rooms.sets.and(all, throws);
                }
                self.rooms.reach(all)
            }
            Room::Apart(a, b) => {
                let (a, b) = (self.bind(frame, a), self.bind(frame, b));
                self.rooms.distance(a, b)
            }
        };
        // He adds a number to this address. If it leads nowhere, it's the number that says where, so in there it stands for that as well
        let found = if effects.is_indexed(at) {
            let numbers = self.bind(frame, effects.indexes.1);
            self.or_there(found, numbers)
        } else {
            found
        };
        frame.rooms[at as usize] = found;
        found
    }

    /// What lies there now, or what lay there before the call.
    fn load_in(&mut self, frame: &mut Frame, from: Set, off: Off, how: How) -> Set {
        if how.is_late || frame.before == self.rooms.now {
            return self.rooms.load(from, off, 8, how);
        }
        std::mem::swap(&mut self.rooms.now, &mut frame.before);
        let found = self.rooms.load(from, off, 8, how);
        std::mem::swap(&mut self.rooms.now, &mut frame.before);
        found
    }
}
