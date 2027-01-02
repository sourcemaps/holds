//! What lies where, and who has the address of it? That's what the search for needs knows about memory while it follows a function. NOTES.md says why it's like this.
//!
//! A room belongs to this function as long as every address that leads there is accounted for. Whatever lies in a room can only be read by `load`, `copy` and `reach`, and
//! all three ask who has the room. Nobody else gets at `lies`, so nobody can forget to ask.

use super::form::{Kind, SymId, Unit, Val};
use super::program::{Fun, Glob, Program, Target, function, global, names_in};
use super::values::{ANY_SIZE, Atom, COUNTED, GIVEN, MADE, Meets, NEW, Off, PLAIN, SMALL, STEADY, STRANGE, Set, Sets, ZERO};
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::Arc;

/// Which room is it? The numbers in here are those of other rooms, unless it says something else.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Room {
    /// The globals that others can change, and everything that others have.
    World,
    /// Those that have no functions in them, by their types.
    Numbers,
    /// Those of `Unit::steady`.
    Steady,
    /// Wherever something strange leads: `*unknown = f`.
    Anywhere,
    /// The code of a function that has a body here. `true`: its address comes out of a table that counts, see `Look::tables_are_open`.
    Code(Fun, bool),
    /// One without, by its name in this unit.
    Name(u32, SymId, bool),
    Constant(Glob),
    /// Made by the step with this number.
    Own(u32),
    /// Made by a function that gets called on this way. The second number says which one of its rooms it is.
    Made(u32, u64),
    /// What this input leads to, or the function that it is. All parts of all inputs have a number.
    In(u32),
    /// What the address leads to that lies at this place in there. For a room of this function: what others have put there.
    Behind(u32, Off, How),
    /// That one, and what the address leads to that lies at this place in there, and so on: a list, where each one has the address of the next.
    Each(u32, Off),
    /// Everything that somebody finds who has the address of this room.
    Far(u32),
    /// What comes back from a call of something that isn't known here, on this way. The second number counts the parts of it.
    Answer(u32, u32),
    /// What such a call may throw.
    Thrown(u32),
    /// Everything that those have whom only a caller knows: whatever they put into rooms of this function, and what they give to somebody without a body who calls them. He handles
    /// all of that at once, so nobody has to tell apart where in there each thing lies.
    Theirs,
    /// How far it is from the second address to the first one. As soon as somebody knows that both lie in the same room, it's just a number.
    Apart(Set, Set),
}

/// What's there if somebody goes further from an address?
#[derive(Clone, Copy, PartialEq)]
enum Inside {
    /// It's a function.
    Nothing,
    Places,
    /// Only a caller knows what it is.
    Unknown,
}

/// Whatever has been made in the same circle of functions, for `Room::Made`.
pub const CIRCLE: u32 = u32::MAX;
/// With `CIRCLE`: an error that a library or the language makes itself. It's a new one each time, and this room stands for all of them.
const ERROR: u64 = u64::MAX;

/// How has it been read?
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct How {
    /// Others had had a turn before.
    pub is_late: bool,
    /// Whoever has read it takes it for a number.
    pub is_number: bool,
    /// It's the head of an object, see `What::Load`. That never changes, so it's never late either.
    pub is_head: bool,
}

impl How {
    pub const ADDRESS: How = How { is_late: false, is_number: false, is_head: false };
    pub const NUMBER: How = How { is_number: true, ..How::ADDRESS };
    pub const HEAD: How = How { is_head: true, ..How::ADDRESS };
}

impl std::fmt::Debug for How {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(if self.is_late { "late" } else { "early" })?;
        f.write_str(if self.is_number { " number" } else { "" })?;
        f.write_str(if self.is_head { " head" } else { "" })
    }
}

/// What has been written somewhere.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Lies {
    /// If there's room for more than one address: one of these at each place.
    Value(Set),
    /// The same from somebody who never puts a number where an address belongs. So whoever reads a number there gets one that nobody here has chosen, and no address.
    Typed(Set),
    /// What lies in another room from there on. `true`: as it was after others had had a turn. For a room of this function: only what they have put there.
    Bytes(u32, Off, bool),
}

/// So many bytes from there on.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Piece {
    pub at: Off,
    pub size: u32,
    pub lies: Lies,
    /// Whoever has written it goes by types: it's `Typed`, or somebody without a body has handed him all that he has. So it isn't in a global that has no functions by its type.
    pub fits: bool,
    /// The head of an object, see `What::Store`. Whoever reads one doesn't find what lies anywhere else in the same room.
    pub is_head: bool,
    /// Maybe not all of it has got there: nobody knows how much has been copied, and it may end in the middle of an address.
    pub is_torn: bool,
}

struct Place {
    room: Room,
    /// How many addresses lie before it, one behind the other.
    depth: u32,
    /// Where the way to it begins, and how many of these begin here that a caller has to look up.
    root: u32,
    behind: u32,
    lies: Vec<Piece>,
    /// When somebody has looked at it for the last time.
    read_in: u32,
    /// Nobody keeps apart any more what lies where in there, and so each thing may lie at each place. Only what says of which class an object is stays where it is.
    is_mixed: bool,
    /// Somebody without a body has mixed it with everything else that he has.
    is_in_heap: bool,
    /// It's gone when the function ends that has made it.
    is_local: bool,
    /// Somebody takes this number for an address. Nobody sees where it has come from, so it may lead to anything that's known.
    is_taken: bool,
    /// Its address is a multiple of this. 1: nobody has said anything about that, as with everything that comes from a caller.
    align: u64,
    /// So many bytes are in it. `i64::MAX`: nobody has said that.
    ends: i64,
}

/// Who has the address of a room? Nobody else, those behind an input or in a function that somebody handed over, or anybody.
pub const SOMEBODY: u8 = 1;
pub const ANYBODY: u8 = 2;

/// Who has which room at one point of the function, and who may have written into it since. That's all that depends on the order of the steps.
#[derive(Clone, Default, Debug)]
pub struct Now {
    /// Something has run in between that may have let others do something: whoever reads what lies behind an input reads what's there now.
    pub is_late: bool,
    /// Others surely may have done something, whoever calls this function.
    pub has_turned: bool,
    /// What the last crash has brought along.
    pub caught: Set,
    /// By room: who has it, and who may have written there.
    out: Vec<(u32, u8, u8)>,
    /// `Sets::merges`, when these were the right numbers for the rooms.
    merges: u32,
}

impl PartialEq for Now {
    fn eq(&self, other: &Now) -> bool {
        (self.is_late, self.has_turned, self.caught) == (other.is_late, other.has_turned, other.caught) && self.out == other.out
    }
}

impl Now {
    /// Some rooms may have become one since.
    pub fn settle(&mut self, sets: &Sets) {
        if std::mem::replace(&mut self.merges, sets.merges) == sets.merges || self.out.is_empty() {
            return;
        }
        for (room, has, wrote) in std::mem::take(&mut self.out) {
            self.raise(sets.same(room), has, wrote);
        }
    }

    /// True if that says something new.
    /// See `Rooms::turn`.
    pub fn turn(&mut self) {
        (self.is_late, self.has_turned) = (true, true);
        self.out.iter_mut().for_each(|one| one.2 = one.1);
    }

    pub fn join(&mut self, other: &Now, sets: &mut Sets) -> bool {
        self.settle(sets);
        let before = (self.is_late, self.has_turned, self.caught);
        self.is_late |= other.is_late;
        self.has_turned |= other.has_turned;
        self.caught = sets.grow(self.caught, other.caught);
        let mut is_new = before != (self.is_late, self.has_turned, self.caught);
        for &(room, has, wrote) in &other.out {
            is_new |= self.raise(sets.same(room), has, wrote);
        }
        is_new
    }

    fn raise(&mut self, room: u32, has: u8, wrote: u8) -> bool {
        match self.out.binary_search_by_key(&room, |one| one.0) {
            Ok(at) => {
                let old = self.out[at];
                self.out[at] = (room, old.1.max(has), old.2.max(wrote));
                self.out[at] != old
            }
            Err(at) => {
                self.out.insert(at, (room, has, wrote));
                true
            }
        }
    }

    /// Who has this room, and who may have written there. Both have to be settled.
    pub fn of(&self, room: u32) -> (u8, u8) {
        self.out.binary_search_by_key(&room, |one| one.0).map_or((0, 0), |at| (self.out[at].1, self.out[at].2))
    }

    /// For whoever wants to see it.
    pub fn seen(&self) -> usize {
        self.out.len()
    }

    pub fn text(&self) -> String {
        let marks = format!("{}{}", if self.is_late { "late " } else { "" }, if self.has_turned { "turned " } else { "" });
        marks + &self.out.iter().map(|one| format!("{}:{}{}", one.0, one.1, one.2)).collect::<Vec<_>>().join(" ")
    }

    pub fn seen_by_others(&self) -> impl Iterator<Item = u32> + '_ {
        self.out.iter().map(|one| one.0)
    }

    pub fn seen_by_anybody(&self) -> impl Iterator<Item = u32> + '_ {
        self.out.iter().filter(|one| one.1 == ANYBODY).map(|one| one.0)
    }
}

/// What's in a constant.
pub struct Table {
    /// The parts that say more than a number.
    parts: Vec<u32>,
    /// The parts lie one behind the other, so nobody has to go through all of them.
    is_sorted: bool,
    /// It has functions of the project in it, and those count.
    is_open: bool,
}

pub type Constants = FxHashMap<Glob, Table>;

impl Table {
    pub fn new(program: &Program, units: &[Arc<Unit>], one: Glob) -> Table {
        let parts = &global(&units[one.0 as usize], one).parts;
        let is_ours = |name| matches!(program.target(one.0, name), Target::Fun(fun) if function(&units[fun.0 as usize], fun).is_ours);
        let mut is_open = false;
        if program.tables_are_open {
            parts.iter().for_each(|part| names_in(&part.1, &mut |name| is_open |= is_ours(name)));
        }
        let parts_with = parts.iter().zip(0..).filter(|(part, _)| !is_number(&part.1)).map(|(_, at)| at).collect();
        Table { parts: parts_with, is_sorted: parts.is_sorted_by_key(|part| part.0), is_open }
    }
}

fn is_number(val: &Val) -> bool {
    match val {
        Val::Num(..) | Val::Float(..) | Val::Undefined(_) => true,
        Val::Reg(_) | Val::Sym(..) | Val::Unknown(..) => false,
        Val::Many(all) => all.iter().all(is_number),
    }
}

/// What a number is that stands there.
pub fn number(number: u128) -> Set {
    Sets::marks(match number {
        0 => ZERO,
        1..4096 => SMALL,
        _ => COUNTED,
    })
}

pub struct Rooms<'a> {
    pub program: &'a Program,
    pub units: &'a [Arc<Unit>],
    constants: &'a Constants,
    pub sets: Sets,
    pub now: Now,
    all: Vec<Place>,
    numbers: FxHashMap<Room, u32>,
    /// Those of them that stand for what lies behind several places.
    ranges: Vec<(Room, u32)>,
    symbols: FxHashMap<(u32, SymId), Set>,
    in_tables: FxHashMap<(Glob, Off, u32, bool), Set>,
    /// For each part of each input: is it a number?
    pub numbers_in: Vec<bool>,
    /// How many of `all` belong to this function. The others are only there so that nobody has to get their memory again.
    many: usize,
    /// Those that lie behind an input, or anywhere, and have something in them now.
    left: Vec<u32>,
    /// All that are taken, see `Place`.
    taken: Vec<u32>,
    /// What has become a number since somebody last asked, see `becomes_number`.
    numbered: Set,
    /// What somebody has read as a number behind an input since then.
    read: Set,
    /// When somebody has gone through these for the last time.
    left_read_in: u32,
    pass: u32,
    /// Something lies somewhere now that somebody has already looked for.
    pub again: bool,
    /// Counts how often something new lies somewhere.
    pub changes: u64,
    /// Something was too much to follow.
    pub is_much: bool,
    /// Something strange gets called, whatever else gets found. So nobody has to look any further.
    pub is_done: bool,
    /// Fewer things stay apart: with that, it takes less time, and gives the same answer or a worse one.
    pub is_coarse: bool,
    /// So much work and no more, see `Sets::work`.
    pub most_work: u64,
}

/// So many addresses one behind the other, and then it's everything further back. The second one is for `Rooms::is_coarse`.
const MOST_DEEP: [u32; 2] = [7, 1];
/// If one of them comes up again, so many stay apart.
const FEW_DEEP: [u32; 2] = [4, 0];
/// So many that begin at the same one stay apart, and then it's everything further back as well.
const MOST_BEHIND: [u32; 2] = [60, 12];
const MOST_ROOMS: usize = 20_000;
/// So many things in a room stay apart.
const MOST_PIECES: usize = 300;
/// What lies anywhere behind an input.
const BEYOND: How = How { is_late: true, ..How::ADDRESS };

impl<'a> Rooms<'a> {
    pub fn new(program: &'a Program, units: &'a [Arc<Unit>], constants: &'a Constants) -> Self {
        Rooms {
            program,
            units,
            constants,
            sets: Sets::default(),
            now: Now::default(),
            all: vec![],
            numbers: FxHashMap::default(),
            ranges: vec![],
            symbols: FxHashMap::default(),
            in_tables: FxHashMap::default(),
            numbers_in: vec![],
            many: 0,
            left: vec![],
            taken: vec![],
            numbered: NEW,
            read: NEW,
            left_read_in: 0,
            pass: 0,
            again: false,
            changes: 0,
            is_much: false,
            is_done: false,
            is_coarse: false,
            most_work: 0,
        }
    }

    /// It's too much for one function, or it's known already that it's open. Then nothing that gets found from here on counts any more, and everybody who leads to it is open.
    pub fn is_over(&mut self) -> bool {
        self.is_much |= self.sets.spent() > self.most_work;
        self.is_much || self.is_done
    }

    /// How many rooms of its own, and how many that only a caller knows?
    pub fn sizes(&self) -> (usize, usize) {
        let open = (0..self.many as u32).filter(|one| self.is_open(*one)).count();
        ((0..self.many as u32).filter(|one| self.is_own(*one) && self.same(*one) == *one).count(), open)
    }

    /// The number of the room that this one is by now. See `make_one`.
    pub fn same(&self, room: u32) -> u32 {
        self.sets.same(room)
    }

    pub fn passes(&self) -> u32 {
        self.pass
    }

    /// For the next function.
    pub fn clear(&mut self) {
        self.sets.clear();
        self.now = Now::default();
        self.numbers.clear();
        self.ranges.clear();
        self.symbols.clear();
        self.in_tables.clear();
        self.numbers_in.clear();
        self.left.clear();
        self.taken.clear();
        (self.numbered, self.read) = (NEW, NEW);
        (self.many, self.pass, self.again, self.is_much, self.is_done, self.left_read_in) = (0, 0, false, false, false, 0);
    }

    /// Somebody goes through the function once more.
    pub fn start_pass(&mut self) {
        self.pass += 1;
        self.again = false;
    }

    /// The number of a room.
    pub fn number(&mut self, room: Room) -> u32 {
        let room = self.kept_apart(room);
        if let Some(known) = self.numbers.get(&room) {
            return *known;
        }
        let number = self.many;
        let (depth, root) = match room {
            Room::Behind(from, _, _) | Room::Each(from, _) | Room::Far(from) => (self.all[from as usize].depth + 1, self.all[from as usize].root),
            Room::World | Room::Numbers | Room::Steady | Room::Anywhere | Room::Code(..) | Room::Name(..) | Room::Constant(_) => (0, number as u32),
            Room::Own(_) | Room::Made(..) | Room::In(_) | Room::Answer(..) | Room::Thrown(_) | Room::Theirs | Room::Apart(..) => (0, number as u32),
        };
        if number == self.all.len() {
            self.all.push(Place { room, depth, root, behind: 0, lies: vec![], read_in: 0, is_mixed: false, is_in_heap: false, is_local: false, is_taken: false, align: 1, ends: i64::MAX });
        } else {
            let place = &mut self.all[number];
            (place.room, place.depth, place.root, place.behind, place.read_in, place.is_mixed, place.is_in_heap, place.is_local, place.is_taken, place.align, place.ends) = (room, depth, root, 0, 0, false, false, false, false, 1, i64::MAX);
            place.lies.clear();
        }
        self.all[root as usize].behind += 1;
        self.many += 1;
        self.is_much |= self.many > MOST_ROOMS;
        self.numbers.insert(room, number as u32);
        number as u32
    }

    pub fn room(&self, number: u32) -> Room {
        self.all[number as usize].room
    }

    pub fn address(&mut self, room: Room, off: Off) -> Set {
        let number = self.number(room);
        self.sets.one(number, off)
    }

    /// See `ERROR`. All that the library has put in there is its own as well, down to its functions, so whatever somebody reads there leads here again.
    pub fn error(&mut self) -> Set {
        let any = self.anywhere();
        let inside = self.address(Room::Made(CIRCLE, ERROR), any);
        self.store(inside, Off::ANY, ANY_SIZE, inside);
        self.address(Room::Made(CIRCLE, ERROR), Off::START)
    }

    pub fn is_error(room: Room) -> bool {
        room == Room::Made(CIRCLE, ERROR)
    }

    /// One that a function makes that gets called on this way.
    pub fn made(way: u32, which: u64) -> Room {
        Room::Made(if which == ERROR { CIRCLE } else { way }, which)
    }

    /// If less stays apart: one room for all that somebody makes at the same place, whichever way leads there.
    fn kept_apart(&self, room: Room) -> Room {
        if let (Room::Made(_, which), true) = (room, self.is_coarse) { Room::Made(CIRCLE, which) } else { room }
    }

    /// The same for one that's gone when the function ends that has made it.
    pub fn local(&mut self, room: Room) -> Set {
        let room = self.kept_apart(room);
        let is_first = !self.numbers.contains_key(&room);
        let number = self.number(room);
        self.all[number as usize].is_local |= is_first;
        self.sets.one(number, Off::START)
    }

    /// The address of each item in this list. If nobody can tell them apart, it's one address that may be any of them. None: there's no list, only a number in its place.
    pub fn items(&mut self, list: Set, size: u16) -> Vec<Set> {
        if self.sets.many(list) == 0 && self.sets.flags(list) & !(ZERO | SMALL | COUNTED) == 0 {
            return vec![];
        }
        // If anything more comes in there, this has to be looked at again
        self.load(list, Off::START, 8, How::ADDRESS);
        let size = size.max(1) as i64;
        let end = match (self.sets.many(list), self.sets.atom(list, 0)) {
            (1, Some(Atom { room, off })) if self.sets.flags(list) == 0 && self.is_own(room) => {
                let place = &self.all[self.same(room) as usize];
                let end = |one: &Piece| Some(one.at.exact()? + if one.size == ANY_SIZE { return None } else { one.size as i64 });
                let end = if place.is_mixed { None } else { place.lies.iter().map(end).try_fold(0, |most, one| Some(most.max(one?))) };
                off.exact().and_then(|at| Some((end? - at).max(0) as u64)).map(|bytes| bytes.div_ceil(size as u64)).filter(|many| *many <= 32)
            }
            _ => None,
        };
        match end {
            Some(many) => (0..many as i64).map(|at| self.further(list, Off::exactly(at * size))).collect(),
            None => vec![self.further(list, Off::many(size as u64, u64::MAX))],
        }
    }

    /// A new room lies at a multiple of this.
    pub fn lies_at_multiple(&mut self, one: Set, align: u64) {
        if let Some(atom) = self.sets.atom(one, 0) {
            let room = self.same(atom.room) as usize;
            self.all[room].align = align.max(1);
        }
    }

    /// A new room has so many bytes. `None`: nobody here knows how many.
    pub fn is_as_large_as(&mut self, one: Set, size: Option<u64>) {
        if let Some(atom) = self.sets.atom(one, 0) {
            let room = self.same(atom.room) as usize;
            self.all[room].ends = size.and_then(|one| i64::try_from(one).ok()).unwrap_or(i64::MAX);
        }
    }

    /// Is that behind the end of a room, or before its beginning, while the same address may be inside as well? Whoever walks over a list stands there at the last, and doesn't read there. If it's nowhere else, something is wrong, and then
    /// it counts. (`WORDS.md`, limit 2: by moving an address, nobody gets from one thing into another.)
    fn has_passed(&self, from: Set, atom: Atom, further: Off) -> bool {
        let (room, ends) = (self.same(atom.room), self.all[self.same(atom.room) as usize].ends);
        let is_outside = |one: &Atom| one.off.and(further).exact().is_some_and(|at| !(0..ends).contains(&at));
        ends != i64::MAX && is_outside(&atom) && self.sets.atoms(from).iter().any(|one| self.same(one.room) == room && !is_outside(one))
    }

    /// Some of the lowest bits of these addresses, if everybody knows them: by how the room lies, and by where in it that is. `mask`: which ones.
    pub fn lowest_bits(&self, one: Set, mask: u64) -> Option<u64> {
        if self.sets.flags(one) != 0 {
            return None;
        }
        let of = |atom: &Atom| {
            let align = self.all[self.same(atom.room) as usize].align;
            atom.off.exact().filter(|_| align.is_power_of_two() && mask < align && matches!(self.room(atom.room), Room::Own(_))).map(|at| at as u64 & mask)
        };
        let mut all = self.sets.atoms(one).iter().map(of);
        let first = all.next()??;
        all.all(|one| one == Some(first)).then_some(first)
    }

    pub fn is_local(&self, number: u32) -> bool {
        self.all[self.same(number) as usize].is_local
    }

    /// Did this function make it, or one that it calls? Then nobody else has it, unless they got it from here.
    pub fn is_own(&self, number: u32) -> bool {
        matches!(self.room(number), Room::Own(_) | Room::Made(..))
    }

    /// Does this stand for any number of things that only a caller can tell apart?
    pub fn is_many(&self, number: u32) -> bool {
        matches!(self.room(number), Room::Each(..) | Room::Far(_) | Room::Answer(..) | Room::Theirs)
    }

    /// Does only a caller know which room that is?
    pub fn is_open(&self, number: u32) -> bool {
        match self.room(number) {
            Room::In(_) | Room::Behind(..) | Room::Each(..) | Room::Far(_) | Room::Answer(..) | Room::Thrown(_) | Room::Theirs | Room::Apart(..) => true,
            Room::World | Room::Numbers | Room::Steady | Room::Anywhere | Room::Code(..) | Room::Name(..) | Room::Constant(_) | Room::Own(_) | Room::Made(..) => false,
        }
    }

    /// A part of this number, or something worked out from it. It's still a part of the same address.
    pub fn bits(&mut self, one: Set) -> Set {
        self.becomes_number(one);
        self.moved(one, |_, _| Off::BITS)
    }

    /// An address becomes a number here, as a whole or in part. C and Rust say that from then on any number may lead there, whoever has it and however he has come by it. So it's known to everybody, and nobody has to
    /// follow what happens to that number: it may get compared, or be a length, or go through a thread. There's no list of what makes an address known, only this. See `Follow::numbers_are_known`.
    pub fn becomes_number(&mut self, one: Set) {
        // FOR MEASURING ONLY: 2048 shows what it costs that numbers are known
        if self.program.numbers_stay_numbers || self.sets.many(one) == 0 || super::counts::without(2048) {
            return;
        }
        let fresh = self.only(one, |rooms, atom| !rooms.is_number(atom));
        self.numbered = self.sets.and(self.numbered, fresh);
    }

    /// What has become a number, and what has been read as one behind an input.
    pub fn take_numbered(&mut self) -> (Set, Set) {
        (std::mem::replace(&mut self.numbered, NEW), std::mem::replace(&mut self.read, NEW))
    }

    /// What a function has worked out from a number that only this one knows. Many small ones make a large one, so how large it was says nothing any more.
    pub fn worked_out(&mut self, one: Set) -> Set {
        let marks = self.sets.flags(one);
        let one = if marks & (ZERO | SMALL) != 0 && !super::counts::without(2) { self.sets.with(one, marks & !(ZERO | SMALL) | COUNTED) } else { one };
        self.bits(one)
    }

    /// The same addresses, so much further. Whoever does that stays in the same room. But a function has nothing inside: from there on it's a number, and that may lead to any other one.
    pub fn further(&mut self, one: Set, by: Off) -> Set {
        if by == Off::START {
            return one;
        }
        if by.is_bits() {
            return self.worked_out(one);
        }
        let one = if self.has_function(one) && !super::counts::without(64) { self.sets.with(one, self.sets.flags(one) | COUNTED) } else { one };
        self.moved(one, |is, off| if is == Inside::Nothing { Off::BITS } else { off.and(by) })
    }

    /// Without some of the lowest or of the highest bits, or with others there. It's still the same address, or a function that somebody has put a mark on.
    pub fn masked(&mut self, one: Set) -> Set {
        self.moved(one, |is, off| if is == Inside::Nothing { Off::BITS } else { off.and(Off::ANY) })
    }

    /// Somebody takes these numbers for addresses. What's made of the bits of one leads anywhere in that room, and with a function it's that one again. (If a number has come in between, the
    /// marks say so.) If only a caller knows what it was, it stays like that: maybe it was a number there, see `worked_out`.
    pub fn taken(&mut self, one: Set) -> Set {
        self.moved(one, |is, off| match is {
            _ if !off.is_bits() => off,
            Inside::Nothing => Off::START,
            Inside::Places => Off::ANY,
            Inside::Unknown => off,
        })
    }

    /// Any place in these rooms.
    pub fn all_over(&mut self, one: Set) -> Set {
        self.moved(one, |is, _| if is == Inside::Nothing { Off::START } else { Off::ANY })
    }

    /// Only those addresses that fit, and no marks.
    pub fn only(&mut self, one: Set, fits: impl Fn(&Self, Atom) -> bool) -> Set {
        let all: Vec<Atom> = self.sets.atoms(one).iter().copied().filter(|atom| fits(self, *atom)).collect();
        self.sets.of(0, all)
    }

    /// Do all of these addresses lead to the same one thing, or can nobody tell those of one side from those of the other?
    pub fn is_same_thing(&self, a: Set, b: Set) -> bool {
        let all = |one: Set| self.sets.atoms(one).iter().map(|atom| self.same(atom.room)).collect::<std::collections::BTreeSet<u32>>();
        let (a, b) = (all(a), all(b));
        a == b && !a.iter().any(|one| self.is_many(*one))
    }

    pub fn has_function(&self, one: Set) -> bool {
        self.sets.atoms(one).iter().any(|atom| self.is_function(atom.room))
    }

    pub fn is_function(&self, room: u32) -> bool {
        self.inside(room) == Inside::Nothing
    }

    fn inside(&self, room: u32) -> Inside {
        match self.room(room) {
            Room::Code(..) | Room::Name(..) => Inside::Nothing,
            Room::World | Room::Numbers | Room::Steady | Room::Anywhere | Room::Constant(_) | Room::Own(_) | Room::Made(..) => Inside::Places,
            Room::In(_) | Room::Behind(..) | Room::Each(..) | Room::Far(_) | Room::Answer(..) | Room::Thrown(_) | Room::Theirs | Room::Apart(..) => Inside::Unknown,
        }
    }

    /// The same addresses at other places in their rooms.
    fn moved(&mut self, one: Set, to: impl Fn(Inside, Off) -> Off) -> Set {
        if self.sets.atoms(one).iter().all(|atom| to(self.inside(atom.room), atom.off) == atom.off) {
            return one;
        }
        let all: Vec<Atom> = self.sets.atoms(one).iter().map(|atom| Atom { room: atom.room, off: to(self.inside(atom.room), atom.off) }).collect();
        self.sets.of(self.sets.flags(one), all)
    }

    /// For whoever wants to see what's known.
    pub fn text(&self, one: Set) -> String {
        let names = ["zero", "small", "counted", "given", "plain", "steady", "made", "strange"];
        let mut all: Vec<String> = names.iter().enumerate().filter(|name| self.sets.flags(one) >> name.0 & 1 != 0).map(|name| name.1.to_string()).collect();
        for atom in self.sets.atoms(one) {
            let room = match self.room(atom.room) {
                Room::Code(fun, _) => format!("fn {}", self.program.shown(self.units[fun.0 as usize].name(function(&self.units[fun.0 as usize], fun).symbol))),
                Room::Name(unit, name, _) => format!("fn {}", self.program.shown(self.units[unit as usize].name(name))),
                // any other: only for whoever reads it
                other => format!("{}:{other:?}", atom.room),
            };
            all.push(format!("{room}{}", if atom.off == Off::START { String::new() } else { format!("+{:?}", atom.off) }));
        }
        format!("{{{}}}", all.join(" "))
    }

    /// The address of a function or a global.
    pub fn symbol(&mut self, unit: u32, name: SymId, plus: i64, is_table: bool) -> Set {
        let one = match self.symbols.get(&(unit, name)) {
            Some(known) => *known,
            None => {
                let room = self.named(unit, name);
                let one = self.address(room, Off::START);
                self.symbols.insert((unit, name), one);
                one
            }
        };
        match self.sets.atom(one, 0).map(|atom| self.room(atom.room)) {
            Some(Room::Code(fun, false)) if is_table => self.address(Room::Code(fun, true), Off::START),
            Some(Room::Name(unit, name, false)) if is_table => self.address(Room::Name(unit, name, true), Off::START),
            Some(Room::Constant(_) | Room::Code(..) | Room::Name(..)) if plus != 0 => self.further(one, Off::exactly(plus)),
            _ => one,
        }
    }

    pub fn named(&self, unit: u32, name: SymId) -> Room {
        match self.program.target(unit, name) {
            Target::Outside => Room::Name(unit, name, false),
            Target::Fun(fun) => {
                // The language part may know better than the body
                let is_known = !function(&self.units[fun.0 as usize], fun).is_ours && self.program.outside(self.units[unit as usize].name(name)).is_some();
                if is_known { Room::Name(unit, name, false) } else { Room::Code(fun, false) }
            }
            Target::Glob(one) => {
                let global = global(&self.units[one.0 as usize], one);
                if self.units[one.0 as usize].steady.contains(&global.symbol) {
                    Room::Steady
                } else if global.is_constant {
                    Room::Constant(one)
                } else if global.may_get_code || !self.program.numbers_stay_numbers {
                    Room::World
                } else {
                    Room::Numbers
                }
            }
        }
    }

    /// What the address leads to that lies there.
    fn behind(&mut self, from: u32, off: Off, how: How) -> u32 {
        let off = self.place(from, off);
        let how = How { is_late: how.is_late && !how.is_head || self.is_own(from), ..how };
        let wanted = match self.room(from) {
            Room::Far(_) | Room::Theirs => return from,
            Room::Each(_, step) if step == off => return from,
            // One more like the last two: that's a list, and from there on nobody tells apart which one it is
            Room::Behind(before, step, _) if step == off && matches!(self.room(before), Room::Behind(_, step, _) if step == off) => Room::Each(from, off),
            Room::World | Room::Numbers | Room::Steady | Room::Anywhere | Room::Code(..) | Room::Name(..) | Room::Constant(_) | Room::Own(_) | Room::Made(..) | Room::In(_) | Room::Behind(..) | Room::Each(..) | Room::Answer(..) | Room::Thrown(_) | Room::Apart(..) => Room::Behind(from, off, how),
        };
        if let Some(known) = self.numbers.get(&wanted) {
            return *known;
        }
        // A function that calls itself for the next one asks for all from the first one on, then for all from the second one on, and so on. The first question has all of them in it
        if let (Room::Behind(..), false) = (wanted, off.is_exact()) {
            let has_it = |one: &(Room, u32)| matches!(one.0, Room::Behind(other, wider, other_how) if other == from && other_how == how && wider.includes(off));
            if let Some(known) = self.ranges.iter().find(|one| has_it(one)) {
                return known.1;
            }
        }
        let root = self.all[from as usize].root;
        if self.all[root as usize].behind >= MOST_BEHIND[self.is_coarse as usize] {
            return self.number(Room::Far(root));
        }
        if let Room::Each(..) = wanted {
            return self.number(wanted);
        }
        // The same step as before, with others in between: that's a tree, or something like it. But not if it's only a few steps: a box in a box with a function behind it goes by the first place, the second one (its
        // table), and the first one again
        let (mut above, mut is_again) = (from, false);
        while let Room::Behind(before, step, _) = self.room(above)
            && step == off
        {
            above = before;
        }
        while let Room::Behind(before, step, _) | Room::Each(before, step) = self.room(above) {
            is_again |= step == off;
            above = before;
        }
        let depth = self.all[from as usize].depth;
        let found = if is_again && depth >= FEW_DEEP[self.is_coarse as usize] || depth >= MOST_DEEP[self.is_coarse as usize] { Room::Far(from) } else { wanted };
        let number = self.number(found);
        if found == wanted && !off.is_exact() {
            self.ranges.push((found, number));
        }
        number
    }

    /// Somewhere in a room. An object is only ever known by its own address.
    pub fn anywhere(&self) -> Off {
        if self.program.numbers_stay_numbers { Off::START } else { Off::ANY }
    }

    /// Somebody gets to a place by an address that's made of bits. That's anywhere in there, and if only a caller knows the room, it stays `BITS`: see `taken`.
    fn place(&self, room: u32, off: Off) -> Off {
        if off.is_bits() && !self.is_open(room) { Off::ANY } else { off }
    }

    /// The addresses that a distance is made of. Whoever takes it for an address may mean any of them.
    fn both(&mut self, a: Set, b: Set) -> Set {
        let both = self.sets.and(a, b);
        self.all_over(both)
    }

    /// What only a caller knows: so many bytes from there on.
    fn unknown(&mut self, from: u32, off: Off, size: u32, how: How) -> Set {
        let found = self.unknown_there(from, off, size, how);
        let is_far = |atom: &Atom| matches!(self.room(atom.room), Room::Far(_) | Room::Each(..) | Room::Theirs);
        // Back there nobody tells apart any more what's an address and what isn't, and whoever looks it up there finds only the addresses
        if how.is_number && self.sets.atoms(found).iter().any(is_far) { self.sets.and(found, Sets::marks(GIVEN)) } else { found }
    }

    fn unknown_there(&mut self, from: u32, off: Off, size: u32, how: How) -> Set {
        if let Room::Far(_) | Room::Theirs = self.room(from) {
            return self.sets.one(from, self.anywhere());
        }
        if size == 8 {
            let there = self.behind(from, off, how);
            return self.sets.one(there, if matches!(self.room(there), Room::Far(_)) { self.anywhere() } else { Off::START });
        }
        if size < 8 {
            // The address that it's a part of
            let start = off.exact().map_or(if off.is_bits() { off } else { Off::ANY }, |at| Off::exactly(at - at.rem_euclid(8)));
            let there = self.behind(from, start, how);
            return self.sets.one(there, Off::BITS);
        }
        let Some(at) = off.exact().filter(|_| size <= 64) else {
            let there = self.behind(from, if off.is_bits() { off } else { Off::ANY }, how);
            return self.sets.one(there, Off::ANY);
        };
        let mut all = NEW;
        for further in 0..size.div_ceil(8) {
            let there = self.behind(from, Off::exactly(at + 8 * further as i64), how);
            let one = self.sets.one(there, Off::ANY);
            all = self.sets.and(all, one);
        }
        all
    }

    /// Who may have written into this room of ours? In Java and .NET, others may do that at any time, and in the other languages only when they get a turn.
    fn written_by(&mut self, room: u32) -> u8 {
        self.now.settle(&self.sets);
        let (has, wrote) = self.now.of(self.same(room));
        if self.program.others_write_any_time { has } else { wrote }
    }

    /// What lies at these addresses now, or that much further.
    pub fn load(&mut self, from: Set, further: Off, size: u32, how: How) -> Set {
        let mut found = self.led_by(from, !how.is_number);
        for at in 0.. {
            let Some(atom) = self.sets.atom(from, at) else { break };
            if self.has_passed(from, atom, further) {
                continue;
            }
            let one = self.lies_at(atom.room, atom.off.and(further), size, How { is_late: self.now.is_late, ..how });
            found = self.sets.and(found, one);
            if self.is_wild(atom.room) {
                for room in self.in_reach().into_iter().filter(|one| *one != self.same(atom.room)).collect::<Vec<_>>() {
                    let one = self.lies_at(room, Off::ANY, size, How { is_late: self.now.is_late, ..how });
                    found = self.sets.and(found, one);
                }
            }
        }
        if how.is_number {
            self.becomes_number(found);
            // What lies behind an input may be an address for whoever calls this function, and then that one gets known. Only he can tell
            let read = self.only(found, |rooms, atom| matches!(rooms.room(atom.room), Room::Behind(..) | Room::Each(..) | Room::Far(_)));
            self.read = self.sets.and(self.read, read);
        }
        // Whoever compares an address with a number that others have chosen may find it by that
        if how.is_number && self.sets.has(found, STRANGE) { self.sets.and(found, Sets::marks(GIVEN)) } else { found }
    }

    /// What lies where an address leads, as far as only its marks say that.
    fn led_by(&self, from: Set, is_address: bool) -> Set {
        let (marks, stays) = (self.sets.flags(from), self.program.numbers_stay_numbers);
        let mut found = 0;
        if marks & (STRANGE | GIVEN | MADE) != 0 {
            found |= STRANGE;
        }
        if marks & PLAIN != 0 {
            found |= if is_address { PLAIN } else { GIVEN };
        }
        if marks & STEADY != 0 {
            found |= if is_address { STEADY } else { STEADY | GIVEN };
        }
        if marks & COUNTED != 0 && !stays {
            found |= STRANGE;
        }
        // No thing lies at null, nor at a small number: it crashes there, or nobody ever gets there. So there's only null behind them, and by that somebody sees that a call through it never happens. But if an address
        // in C or Rust leads to nothing else, maybe this search has lost something on the way, and then that's what counts
        let (is_nowhere, is_lost) = (if stays { ZERO } else { ZERO | SMALL }, !stays && self.sets.many(from) == 0);
        if marks & (ZERO | SMALL | COUNTED) != 0 {
            found |= if is_address && !is_lost && marks & (ZERO | SMALL | COUNTED) & !is_nowhere == 0 { ZERO } else { SMALL };
        }
        Sets::marks(found)
    }

    fn lies_at(&mut self, room: u32, off: Off, size: u32, how: How) -> Set {
        let room = self.same(room);
        let (off, is_address) = (self.place(room, off), !how.is_number);
        match self.room(room) {
            Room::World | Room::Anywhere => Sets::marks(STRANGE),
            Room::Numbers => Sets::marks(if is_address { PLAIN } else { GIVEN }),
            Room::Steady => Sets::marks(if is_address { STEADY } else { STEADY | GIVEN }),
            // Its machine code. There's no address in it that anybody could take out
            Room::Code(..) | Room::Name(..) => Sets::marks(if is_address { SMALL } else { COUNTED }),
            Room::Constant(one) => self.constant(one, off, size, is_address),
            Room::Own(_) | Room::Made(..) => {
                let mut found = match if how.is_head { 0 } else { self.written_by(room) } {
                    0 => NEW,
                    SOMEBODY if self.is_in_heap(room) => {
                        let theirs = self.theirs();
                        if is_address { theirs } else { self.sets.and(theirs, Sets::marks(GIVEN)) }
                    }
                    SOMEBODY => self.unknown(room, off, size, how),
                    _ => Sets::marks(STRANGE),
                };
                self.all[room as usize].read_in = self.pass;
                self.sets.spend(self.all[room as usize].lies.len());
                let (mut is_set, mut is_mixed) = (found != NEW, false);
                // The zeros that a new room begins with are no head: nobody has said yet what it is, and maybe nobody ever does, as for an array
                let may_be = |piece: &Piece| piece.is_head || matches!(piece.lies, Lies::Bytes(..)) || piece.at.is_exact() && !matches!(piece.lies, Lies::Value(one) if one == Sets::marks(ZERO));
                // Only if somebody has really written a head there
                let has_head = how.is_head && self.all[room as usize].lies.iter().any(|piece| may_be(piece) && piece.at.meets(piece.size, off, size) != Meets::Never);
                for at in 0.. {
                    let Some(piece) = self.all[room as usize].lies.get(at).copied() else { break };
                    let meets = piece.at.meets(piece.size, off, size);
                    // Nobody changes a head. But if somebody has written right there and hasn't said that it's one, that counts as well
                    let is_zero = matches!(piece.lies, Lies::Value(one) if one == Sets::marks(ZERO));
                    if meets == Meets::Never || how.is_head && !may_be(&piece) && (has_head || is_zero) {
                        continue;
                    }
                    is_set = true;
                    if !matches!(piece.lies, Lies::Typed(_)) && !how.is_head {
                        is_mixed |= piece.is_torn || meets == Meets::Partly && piece.at.cuts(piece.size, off, size);
                    }
                    let one = match piece.lies {
                        Lies::Typed(_) if !is_address || size < 8 => Sets::marks(GIVEN),
                        Lies::Typed(one) => self.sets.with(one, self.sets.flags(one) & !(GIVEN | COUNTED)),
                        Lies::Value(one) if meets == Meets::Whole || piece.size > 8 && size >= 8 => one,
                        // Put together out of several, and small ones make a large one
                        Lies::Value(one) if piece.size < size && self.sets.has(one, SMALL) && !super::counts::without(16) => {
                            let one = self.sets.with(one, self.sets.flags(one) & !SMALL | COUNTED);
                            self.bits(one)
                        }
                        Lies::Value(one) => self.bits(one),
                        Lies::Bytes(from, there, was_late) => {
                            let there = there.and(off.minus(piece.at));
                            let how = How { is_late: was_late, ..how };
                            if self.is_own(from) { self.unknown(from, there, size, how) } else { self.lies_at(from, there, size, how) }
                        }
                    };
                    found = self.sets.and(found, one);
                }
                // Something only covers a part of it, whatever that is. So some of the bytes may come from there and the others from an address that lies there as well, and that's another address in the same
                // room, or nobody knows where
                if is_mixed && !super::counts::without(256) {
                    let mixed = self.worked_out(found);
                    let mixed = self.sets.and(mixed, Sets::marks(COUNTED));
                    found = self.sets.and(found, mixed);
                }
                // Nobody has written there, as far as anybody here has seen that
                if is_set { found } else { Sets::marks(STRANGE) }
            }
            Room::In(_) | Room::Behind(..) | Room::Each(..) | Room::Far(_) | Room::Answer(..) | Room::Thrown(_) | Room::Theirs => self.unknown(room, off, size, how),
            Room::Apart(a, b) => {
                let both = self.both(a, b);
                self.load(both, Off::START, size, how)
            }
        }
    }

    fn constant(&mut self, one: Glob, off: Off, size: u32, is_address: bool) -> Set {
        if let Some(known) = self.in_tables.get(&(one, off, size, is_address)) {
            return *known;
        }
        let all = &global(&self.units[one.0 as usize], one).parts;
        let (parts, is_sorted, is_open) = self.constants.get(&one).map_or((&[][..], false, false), |table| (&table.parts, table.is_sorted, table.is_open));
        let wide = |kind: &Kind| u32::try_from(kind.size()).unwrap_or(ANY_SIZE);
        let mut found = NEW;
        if let Some(at) = off.exact() {
            // Where nothing is said, there are zeros
            let mut is_whole = false;
            let from = if is_sorted { all.partition_point(|part| part.0 as i64 + part.2.size() as i64 <= at) } else { 0 };
            for (there, val, kind) in &all[from..] {
                if is_sorted && size != ANY_SIZE && *there as i64 >= at + size as i64 {
                    break;
                }
                let meets = Off::exactly(*there as i64).meets(wide(kind), off, size);
                if meets != Meets::Never {
                    let more = self.in_constant(one.0, *there, val, kind, off, size, is_open);
                    found = self.sets.and(found, more);
                    is_whole |= meets == Meets::Whole;
                }
            }
            found = if is_whole { found } else { self.sets.and(found, Sets::marks(ZERO)) };
        } else {
            for (there, val, kind) in parts.iter().map(|at| &all[*at as usize]) {
                if Off::exactly(*there as i64).meets(wide(kind), off, size) != Meets::Never {
                    let more = self.in_constant(one.0, *there, val, kind, off, size, is_open);
                    found = self.sets.and(found, more);
                }
            }
            found = self.sets.and(found, Sets::marks(ZERO | SMALL | if is_address { 0 } else { COUNTED }));
        }
        // Everything in a constant is known. So in Java and .NET, where a number is never an address, a table without a function has none, and nothing has got lost on the way (see `is_lost` in `run`)
        let marks = self.sets.flags(found);
        if is_address && self.program.numbers_stay_numbers && marks & (SMALL | COUNTED) != 0 {
            found = self.sets.with(found, marks & !(SMALL | COUNTED) | ZERO);
        }
        self.in_tables.insert((one, off, size, is_address), found);
        found
    }

    #[allow(clippy::too_many_arguments)]
    fn in_constant(&mut self, unit: u32, at: u64, val: &Val, kind: &Kind, off: Off, size: u32, is_open: bool) -> Set {
        match val {
            Val::Sym(name, plus) => {
                let one = self.symbol(unit, *name, *plus, is_open);
                let wide = u32::try_from(kind.size()).unwrap_or(ANY_SIZE);
                if size > 8 || Off::exactly(at as i64).meets(wide, off, size) == Meets::Whole { one } else { self.bits(one) }
            }
            Val::Many(all) => {
                let mut found = NEW;
                let each = |number: usize| if let Kind::Many(kinds, _) = kind { kinds.get(number).map(|one| (at + one.0, one.1.clone())) } else { None };
                for (number, one) in all.iter().enumerate() {
                    // Without the places, each of them may be the one
                    let (at, kind) = each(number).unwrap_or((at, kind.clone()));
                    let wide = u32::try_from(kind.size()).unwrap_or(ANY_SIZE);
                    if Off::exactly(at as i64).meets(wide, off, size) != Meets::Never {
                        let more = self.in_constant(unit, at, one, &kind, off, size, is_open);
                        found = self.sets.and(found, more);
                    }
                }
                found
            }
            Val::Unknown(..) | Val::Reg(_) => Sets::marks(STRANGE),
            Val::Num(one, _) => number(*one),
            Val::Float(one, _) => number(*one as u128),
            Val::Undefined(_) => Sets::marks(SMALL),
        }
    }

    /// Writes that at all of these addresses, or that much further.
    pub fn store(&mut self, to: Set, further: Off, size: u32, what: Set) {
        self.lay(to, Piece { at: further, size, lies: Lies::Value(what), fits: false, is_head: false, is_torn: false });
    }

    /// The head of an object, see `What::Store`.
    pub fn store_head(&mut self, to: Set, further: Off, size: u32, what: Set) {
        self.lay(to, Piece { at: further, size, lies: Lies::Value(what), fits: false, is_head: true, is_torn: false });
    }

    /// Somebody who isn't known here may write any of this to any of these addresses, and as much of it as there's room for. `is_typed`: see `Lies::Typed`.
    pub fn mix(&mut self, to: Set, what: Set, is_typed: bool) {
        self.make_one(to);
        self.lay(to, Piece { at: Off::ANY, size: ANY_SIZE, lies: if is_typed { Lies::Typed(what) } else { Lies::Value(what) }, fits: is_typed, is_head: false, is_torn: false });
    }

    /// Writes something there, or so much further as it says in the piece.
    pub fn lay(&mut self, to: Set, piece: Piece) {
        let (further, fits) = (piece.at, piece.fits);
        self.now.settle(&self.sets);
        let (mut anywhere, mut by_number): (Option<Off>, bool) = (None, false);
        // Whoever has one of these rooms gets to it
        let mut has = 0;
        for at in 0.. {
            let Some(atom) = self.sets.atom(to, at) else { break };
            let off = atom.off.and(further);
            by_number |= self.is_wild(atom.room);
            has = has.max(match self.room(atom.room) {
                // By the types of those, whoever goes by types puts nothing there that has functions in it
                Room::Numbers | Room::Steady if fits => 0,
                Room::World | Room::Numbers | Room::Steady => ANYBODY,
                // Nobody can write there
                Room::Constant(_) | Room::Code(..) | Room::Name(..) => 0,
                Room::Own(_) | Room::Made(..) => self.put(atom.room, Piece { at: off, ..piece }),
                Room::In(_) => {
                    self.put(atom.room, Piece { at: off, ..piece });
                    SOMEBODY
                }
                Room::Behind(..) | Room::Each(..) | Room::Far(_) | Room::Answer(..) | Room::Thrown(_) | Room::Theirs => {
                    self.put(atom.room, Piece { at: off, ..piece });
                    anywhere = Some(anywhere.map_or(off, |one| if one == off { off } else { Off::ANY }));
                    SOMEBODY
                }
                Room::Anywhere => {
                    anywhere = Some(Off::ANY);
                    ANYBODY
                }
                Room::Apart(a, b) => {
                    let both = self.both(a, b);
                    self.lay(both, Piece { at: Off::ANY, ..piece });
                    0
                }
            });
        }
        // Whoever has a body and writes there has taken it for an address, and maybe that was only a number for whoever has called him
        let counted = if super::counts::without(4) { 0 } else { COUNTED };
        if self.sets.has(to, if fits { STRANGE | MADE } else { STRANGE | GIVEN | PLAIN | STEADY | MADE | counted }) {
            let there = self.number(Room::Anywhere);
            self.put(there, piece);
            has = ANYBODY;
            by_number = true;
            anywhere = Some(anywhere.map_or(further, |one| if one == further { further } else { Off::ANY }));
        }
        if by_number && !self.program.numbers_stay_numbers {
            for room in self.in_reach() {
                has = has.max(self.put(room, Piece { at: Off::ANY, ..piece }));
            }
        }
        // Others have given back the address of something that they have got from here. An object is only ever known by its own address
        if let Some(off) = anywhere {
            let off = if self.program.numbers_stay_numbers { off } else { Off::ANY };
            for at in 0..self.now.out.len() {
                let room = self.now.out[at].0;
                if self.is_own(room) {
                    has = has.max(self.put(room, Piece { at: off, ..piece }));
                }
            }
        }
        if has > 0 {
            self.let_out_all(piece.lies, has);
        }
    }

    /// Somebody without a body has all of these, and puts anything that he has anywhere in there. So from now on, those of this function are one room, with everything in it that lies
    /// in any of them: nobody could tell apart what lies in which of them, and it would take forever to write it into each. An object of Java or .NET still says of which class it is.
    fn make_one(&mut self, all: Set) {
        if self.program.numbers_stay_numbers {
            return;
        }
        let mut rooms: Vec<u32> = vec![];
        for atom in self.sets.atoms(all) {
            // Nothing in an error of the library's own ever gets exchanged, and whoever calls it has to know that it's one
            if self.is_own(atom.room) && !Rooms::is_error(self.room(atom.room)) {
                rooms.push(self.same(atom.room));
            }
        }
        rooms.sort_unstable();
        rooms.dedup();
        let Some((first, others)) = rooms.split_first().filter(|one| !one.1.is_empty()) else { return };
        self.again |= rooms.iter().any(|one| self.all[*one as usize].read_in == self.pass);
        self.sets.merge(&rooms);
        self.now.settle(&self.sets);
        self.changes += 1;
        let mut lies = vec![];
        for one in others {
            let other = &mut self.all[*one as usize];
            let (is_local, is_taken, align, ends) = (other.is_local, other.is_taken, other.align, other.ends);
            lies.append(&mut other.lies);
            self.all[*first as usize].is_local &= is_local;
            self.all[*first as usize].is_taken |= is_taken;
            self.all[*first as usize].align = self.all[*first as usize].align.min(align);
            self.all[*first as usize].ends = self.all[*first as usize].ends.max(ends);
        }
        self.all[*first as usize].is_in_heap = true;
        self.blur(*first);
        for piece in lies {
            self.put(*first, piece);
        }
    }

    /// Something lies in this room from now on. It gives who has it, and whoever that is now has this as well.
    fn put(&mut self, room: u32, Piece { at, size, lies: what, fits, is_head, is_torn }: Piece) -> u8 {
        let room = self.same(room);
        let at = self.place(room, at);
        let is_first = self.all[room as usize].lies.is_empty();
        if is_first && !self.is_own(room) {
            self.left.push(room);
            self.again |= self.left_read_in == self.pass;
        }
        if matches!(what, Lies::Typed(_)) && at == Off::ANY && size == ANY_SIZE && !self.all[room as usize].is_in_heap {
            self.all[room as usize].is_in_heap = true;
            self.blur(room);
        }
        // Where nobody knows any more what lies where, what's smaller than an address may lie on any of them
        let is_torn = is_torn || self.all[room as usize].is_mixed && !is_head && size < 8 && !matches!(what, Lies::Typed(_)) && !super::counts::without(512);
        let (at, size, what) = match what {
            _ if !self.all[room as usize].is_mixed || is_head => (at, size, what),
            Lies::Value(_) | Lies::Typed(_) => (if at.is_bits() { at } else { Off::ANY }, ANY_SIZE, what),
            Lies::Bytes(from, there, is_late) => (if at.is_bits() { at } else { Off::ANY }, ANY_SIZE, Lies::Value(self.in_bytes(from, if there.is_bits() { there } else { Off::ANY }, is_late))),
        };
        self.sets.spend(1 + self.all[room as usize].lies.len());
        let place = &mut self.all[room as usize];
        let known = place.lies.iter_mut().find(|one| match (one.lies, what) {
            (Lies::Value(_), Lies::Value(_)) | (Lies::Typed(_), Lies::Typed(_)) => (one.at, one.size, one.fits, one.is_head, one.is_torn) == (at, size, fits, is_head, is_torn),
            (Lies::Bytes(..), Lies::Bytes(..)) => **one == Piece { at, size, lies: what, fits, is_head, is_torn },
            (Lies::Value(_), Lies::Bytes(..) | Lies::Typed(_)) | (Lies::Typed(_), Lies::Bytes(..) | Lies::Value(_)) | (Lies::Bytes(..), Lies::Value(_) | Lies::Typed(_)) => false,
        });
        let is_new = match (known, what) {
            (Some(Piece { lies: Lies::Value(old) | Lies::Typed(old), .. }), Lies::Value(more) | Lies::Typed(more)) => {
                let sum = self.sets.grow(*old, more);
                std::mem::replace(old, sum) != sum
            }
            (Some(_), _) => false,
            (None, _) => {
                place.lies.push(Piece { at, size, lies: what, fits, is_head, is_torn });
                true
            }
        };
        self.again |= is_new && place.read_in == self.pass;
        self.changes += is_new as u64;
        if place.lies.len() > MOST_PIECES && !place.is_mixed {
            self.blur(room);
        }
        if self.is_own(room) { self.now.of(room).0 } else { 0 }
    }

    /// From now on, any of it lies anywhere in there.
    fn blur(&mut self, room: u32) {
        let place = &mut self.all[room as usize];
        if std::mem::replace(&mut place.is_mixed, true) {
            return;
        }
        let all = std::mem::take(&mut place.lies);
        self.again |= place.read_in == self.pass;
        all.iter().for_each(|piece| _ = self.put(room, *piece));
    }

    /// So many bytes from one place to another, or to that much further. `then`: what others had done when they were read, if that isn't what they've done by now.
    /// `is_torn`: nobody knows how many bytes, and they may end in the middle of an address.
    pub fn copy(&mut self, to: Set, further: Off, from: Set, size: u32, then: Option<&mut Now>, fits: bool, is_torn: bool) {
        let pieces = match then {
            None => self.gather(from, size),
            Some(then) => {
                std::mem::swap(&mut self.now, then);
                let pieces = self.gather(from, size);
                std::mem::swap(&mut self.now, then);
                pieces
            }
        };
        for piece in pieces {
            self.lay(to, Piece { at: further.and(piece.at), fits: fits || piece.fits, is_torn: is_torn || piece.is_torn, ..piece });
        }
    }

    fn gather(&mut self, from: Set, size: u32) -> Vec<Piece> {
        let mut pieces: Vec<Piece> = vec![];
        let whole = |lies| Piece { at: Off::START, size, lies, fits: matches!(lies, Lies::Typed(_)), is_head: false, is_torn: false };
        if self.sets.flags(from) != 0 {
            let (number, address) = (self.led_by(from, false), self.led_by(from, true));
            let one = self.sets.and(number, address);
            pieces.push(whole(Lies::Value(one)));
        }
        for at in 0.. {
            let Some(Atom { room, off }) = self.sets.atom(from, at) else { break };
            let (room, off) = (self.same(room), self.place(self.same(room), off));
            match self.room(room) {
                Room::World | Room::Anywhere => pieces.push(whole(Lies::Value(Sets::marks(STRANGE)))),
                Room::Numbers => pieces.push(whole(Lies::Typed(Sets::marks(PLAIN)))),
                Room::Steady => pieces.push(whole(Lies::Value(Sets::marks(STEADY | GIVEN)))),
                Room::Code(..) | Room::Name(..) => pieces.push(whole(Lies::Value(Sets::marks(SMALL)))),
                Room::Constant(_) => pieces.push(whole(Lies::Bytes(room, off, false))),
                Room::In(_) | Room::Behind(..) | Room::Each(..) | Room::Far(_) | Room::Answer(..) | Room::Thrown(_) => pieces.push(whole(Lies::Bytes(room, off, self.now.is_late))),
                Room::Theirs => {
                    let theirs = self.theirs();
                    pieces.push(whole(Lies::Value(theirs)));
                }
                Room::Apart(a, b) => {
                    let both = self.both(a, b);
                    let one = self.load(both, Off::START, ANY_SIZE, How::NUMBER);
                    pieces.push(whole(Lies::Value(one)));
                }
                Room::Own(_) | Room::Made(..) => {
                    match self.written_by(room) {
                        0 => {}
                        SOMEBODY if self.is_in_heap(room) => {
                            let theirs = self.theirs();
                            pieces.push(whole(Lies::Value(theirs)));
                        }
                        SOMEBODY => pieces.push(whole(Lies::Bytes(room, off, true))),
                        _ => pieces.push(whole(Lies::Value(Sets::marks(STRANGE)))),
                    }
                    self.all[room as usize].read_in = self.pass;
                    self.sets.spend(self.all[room as usize].lies.len());
                    for number in 0.. {
                        let Some(piece) = self.all[room as usize].lies.get(number).copied() else { break };
                        self.cut_out(piece, off, size, &mut pieces);
                    }
                }
            }
        }
        // In rooms that somebody has mixed up, it's always the same
        let mut seen = FxHashSet::default();
        if self.sets.many(from) > 1 {
            pieces.retain(|one| seen.insert(*one));
        }
        pieces
    }

    /// What of this piece lies between there and so many bytes further.
    fn cut_out(&mut self, piece: Piece, from: Off, size: u32, into: &mut Vec<Piece>) {
        if piece.at.meets(piece.size, from, size) == Meets::Never {
            return;
        }
        let at = piece.at.minus(from);
        // Whoever copies it has it now, and maybe he doesn't go by types
        let fits = matches!(piece.lies, Lies::Typed(_));
        let most = if size == ANY_SIZE { i64::MAX } else { size as i64 };
        if let Some(at) = at.exact() {
            // Maybe only the end of it, or only the beginning
            let end = if piece.size == ANY_SIZE { i64::MAX } else { at + piece.size as i64 };
            let (left, right) = (at.max(0), end.min(most));
            let wide = if right == i64::MAX { ANY_SIZE } else { u32::try_from(right - left).unwrap_or(ANY_SIZE) };
            // More than 8 bytes are several addresses, one behind the other
            let is_all = wide == piece.size || piece.size > 8 && wide >= 8 && (left - at) % 8 == 0;
            let lies = match piece.lies {
                Lies::Value(one) => Lies::Value(if is_all { one } else { self.bits(one) }),
                Lies::Typed(one) => Lies::Typed(if is_all { one } else { self.bits(one) }),
                Lies::Bytes(room, there, is_late) => Lies::Bytes(room, there.plus(left - at), is_late),
            };
            into.push(Piece { at: Off::exactly(left), size: wide, lies, fits, ..piece });
            return;
        }
        if piece.size == ANY_SIZE || at.is_bits() {
            // It may begin before that, and then what comes first isn't the first of it
            let lies = match piece.lies {
                Lies::Value(_) | Lies::Typed(_) => piece.lies,
                Lies::Bytes(room, _, is_late) => Lies::Bytes(room, Off::ANY, is_late),
            };
            into.push(Piece { at: Off::ANY, size: ANY_SIZE, lies, fits, ..piece });
            return;
        }
        // Those that fit, and what sticks out at one of the ends
        let wide = piece.size as i64;
        if let Some(at) = at.between(0, most.saturating_sub(wide).saturating_add(1)) {
            into.push(Piece { at, fits, ..piece });
        }
        if at.between(1 - wide, 0).is_some() || at.between((most.saturating_sub(wide).saturating_add(1)).max(0), most).is_some() {
            let lies = match piece.lies {
                Lies::Value(one) => Lies::Value(self.bits(one)),
                Lies::Typed(one) => Lies::Typed(self.bits(one)),
                Lies::Bytes(room, _, is_late) => Lies::Bytes(room, Off::ANY, is_late),
            };
            into.push(Piece { at: Off::ANY, lies, fits, is_torn: true, ..piece });
        }
    }

    fn let_out_all(&mut self, what: Lies, to: u8) {
        match what {
            Lies::Value(one) | Lies::Typed(one) => self.let_out(one, to, 0),
            Lies::Bytes(room, off, is_late) => {
                let one = self.in_bytes(room, off, is_late);
                self.let_out(one, to, 0);
            }
        }
    }

    /// What may lie in another room from there on.
    fn in_bytes(&mut self, room: u32, off: Off, is_late: bool) -> Set {
        match self.room(room) {
            Room::Constant(one) => self.constant(one, Off::ANY, ANY_SIZE, true),
            _ if self.is_own(room) && self.is_in_heap(room) => self.theirs(),
            Room::World | Room::Numbers | Room::Steady | Room::Anywhere | Room::Code(..) | Room::Name(..) | Room::Own(_) | Room::Made(..) | Room::In(_) | Room::Behind(..) | Room::Each(..) | Room::Far(_) | Room::Answer(..) | Room::Thrown(_) | Room::Theirs | Room::Apart(..) => {
                let there = self.behind(room, if off.is_exact() { Off::ANY } else { off }, How { is_late, ..BEYOND });
                self.sets.one(there, self.anywhere())
            }
        }
    }

    /// From now on, others have these addresses, and so whatever lies there. `wrote`: who may have written there already.
    pub fn let_out(&mut self, what: Set, to: u8, wrote: u8) {
        self.now.settle(&self.sets);
        let mut todo = vec![what];
        while let Some(one) = todo.pop() {
            self.sets.spend(1 + self.sets.many(one));
            if self.is_over() {
                return;
            }
            for at in 0.. {
                let Some(Atom { room, .. }) = self.sets.atom(one, at) else { break };
                let room = self.same(room);
                match self.room(room) {
                    // They have that already, or nobody can change it
                    Room::World | Room::Numbers | Room::Steady | Room::Anywhere | Room::Code(..) | Room::Name(..) | Room::Constant(_) => {}
                    Room::In(_) | Room::Behind(..) | Room::Each(..) | Room::Far(_) | Room::Answer(..) | Room::Thrown(_) | Room::Theirs | Room::Apart(..) => {
                        // Whoever handed it over knows that somebody has it. It only matters if it's anybody
                        if to == ANYBODY && self.now.raise(room, to, wrote) {
                            self.now.is_late |= self.program.numbers_stay_numbers;
                        }
                    }
                    Room::Own(_) | Room::Made(..) => {
                        if !self.now.raise(room, to, wrote) {
                            continue;
                        }
                        self.all[room as usize].read_in = self.pass;
                        self.sets.spend(1 + self.all[room as usize].lies.len());
                        for number in 0.. {
                            let Some(piece) = self.all[room as usize].lies.get(number).copied() else { break };
                            todo.push(self.in_piece(piece));
                        }
                    }
                }
            }
        }
    }

    fn in_piece(&mut self, piece: Piece) -> Set {
        match piece.lies {
            Lies::Value(one) | Lies::Typed(one) => one,
            Lies::Bytes(from, off, is_late) => self.in_bytes(from, off, is_late),
        }
    }

    /// Somebody takes these numbers for addresses. See `Place::is_taken`.
    pub fn take(&mut self, one: Set) {
        if self.program.numbers_stay_numbers {
            return;
        }
        for at in 0.. {
            let Some(atom) = self.sets.atom(one, at) else { break };
            let room = self.same(atom.room);
            if let Room::Apart(a, b) = self.room(room) {
                self.take(a);
                self.take(b);
            } else if (self.is_own(room) || self.is_open(room)) && !std::mem::replace(&mut self.all[room as usize].is_taken, true) {
                self.again = true;
                self.changes += 1;
                self.taken.push(room);
            }
        }
    }

    /// May this lead to anything that's known?
    fn is_wild(&self, room: u32) -> bool {
        !self.program.numbers_stay_numbers && (self.all[self.same(room) as usize].is_taken || self.is_number(Atom { room, off: Off::START }))
    }

    /// Where a number may lead of which nobody knows where it comes from: to whatever of this function others have, or somebody has made a number of.
    fn in_reach(&self) -> Vec<u32> {
        let mut all: Vec<u32> = self.now.out.iter().map(|one| self.same(one.0)).filter(|one| self.is_own(*one)).collect();
        all.sort_unstable();
        all.dedup();
        all
    }

    /// Whoever calls this function has to hear which of his numbers get taken for addresses.
    pub fn is_taken(&self, room: u32) -> bool {
        self.all[self.same(room) as usize].is_taken
    }

    pub fn all_taken(&self) -> &[u32] {
        &self.taken
    }

    /// Others get to do something. What they have the address of may have anything in it then.
    pub fn turn(&mut self) {
        self.now.turn();
    }

    /// Something gets called that only a caller knows. That one also knows what it does, and to what.
    pub fn turn_of_somebody(&mut self) {
        self.now.is_late = true;
        self.now.out.iter_mut().for_each(|one| one.2 = one.2.max(SOMEBODY));
    }

    /// Whoever gets these addresses gets to all of these. He may also take a number that he finds for an address, so those are in there as well.
    pub fn reach(&mut self, from: Set) -> Set {
        self.reach_by(from, false)
    }

    /// `by_types`: he never takes a number that he finds for an address, see `Outside::by_types`. What he has been handed counts as it is.
    pub fn reach_by(&mut self, from: Set, by_types: bool) -> Set {
        let any = self.anywhere();
        let mut marks = 0;
        let mut found: Vec<Atom> = vec![];
        let (mut seen, mut todo): (FxHashSet<u32>, Vec<Set>) = (FxHashSet::default(), vec![from]);
        let mut is_first = true;
        while let Some(one) = todo.pop() {
            self.sets.spend(1 + self.sets.many(one));
            if self.is_over() {
                return one;
            }
            marks |= self.sets.flags(one);
            for at in 0.. {
                let Some(Atom { room, off }) = self.sets.atom(one, at) else { break };
                let room = self.same(room);
                if !seen.insert(room) {
                    continue;
                }
                if self.is_wild(room) {
                    let others: Vec<Atom> = self.in_reach().into_iter().map(|one| Atom { room: one, off: any }).collect();
                    let others = self.sets.of(0, others);
                    todo.push(others);
                }
                let is_open = match self.room(room) {
                    Room::World | Room::Anywhere => {
                        marks |= STRANGE;
                        found.push(Atom { room, off: any });
                        false
                    }
                    Room::Numbers => {
                        marks |= PLAIN | GIVEN;
                        found.push(Atom { room, off: any });
                        false
                    }
                    Room::Steady => {
                        marks |= STEADY | GIVEN;
                        found.push(Atom { room, off: any });
                        false
                    }
                    Room::Code(..) | Room::Name(..) => {
                        found.push(Atom { room, off });
                        false
                    }
                    Room::Constant(glob) => {
                        found.push(Atom { room, off: any });
                        todo.push(self.constant(glob, Off::ANY, ANY_SIZE, true));
                        false
                    }
                    Room::In(_) | Room::Behind(..) | Room::Each(..) | Room::Answer(..) | Room::Thrown(_) => {
                        let far = self.number(Room::Far(room));
                        found.push(Atom { room: far, off: any });
                        true
                    }
                    // A number that says how long something is
                    Room::Far(_) | Room::Theirs | Room::Apart(..) => {
                        found.push(Atom { room, off: if off.is_bits() { off } else { any } });
                        true
                    }
                    Room::Own(_) | Room::Made(..) => {
                        found.push(Atom { room, off: any });
                        let by = self.written_by(room);
                        if by == SOMEBODY {
                            found.push(Atom { room: self.number(Room::Theirs), off: any });
                        } else if by == ANYBODY {
                            marks |= STRANGE;
                        }
                        self.look_into(room, &mut todo, by_types);
                        by == SOMEBODY
                    }
                };
                // Whatever has been left behind an input may be there as well
                if is_open && std::mem::take(&mut is_first) {
                    self.left_read_in = self.pass;
                    for at in 0..self.left.len() {
                        self.look_into(self.left[at], &mut todo, by_types);
                    }
                }
            }
        }
        // What lies behind something that's in there as well needs no name of its own
        let all = self.sets.of(marks, found);
        let is_known: Vec<u32> = self.sets.atoms(all).iter().filter(|atom| if let Room::Far(from) = self.room(atom.room) { self.is_among_others(from, all) } else { false }).map(|atom| atom.room).collect();
        if is_known.is_empty() { all } else { self.sets.only(all, !0, |atom| !is_known.contains(&atom.room)) }
    }

    /// Does somebody who has all of these, and whatever lies behind them, have this one as well?
    pub fn is_among(&self, room: u32, all: Set) -> bool {
        self.sets.leads_to(all, room) || self.has(all, &Room::Far(room)) || self.is_among_others(room, all)
    }

    /// What somebody doesn't have yet who has all of these.
    pub fn beyond(&mut self, one: Set, all: Set) -> Set {
        let more: Vec<Atom> = self.sets.atoms(one).iter().copied().filter(|atom| !self.is_among(atom.room, all)).collect();
        self.sets.of(self.sets.flags(one) & !self.sets.flags(all), more)
    }

    /// The same, but it has to lie behind another one.
    fn is_among_others(&self, room: u32, all: Set) -> bool {
        let mut one = room;
        while let Room::Behind(from, _, _) | Room::Each(from, _) | Room::Far(from) = self.room(one) {
            one = from;
            if self.has(all, &Room::Far(one)) {
                return true;
            }
        }
        one != room && self.is_own(one) && self.has(all, &Room::Theirs)
    }

    fn has(&self, all: Set, room: &Room) -> bool {
        self.numbers.get(room).is_some_and(|one| self.sets.leads_to(all, *one))
    }

    fn is_in_heap(&self, room: u32) -> bool {
        self.all[self.same(room) as usize].is_in_heap
    }

    /// See `Room::Theirs`.
    pub fn theirs(&mut self) -> Set {
        let any = self.anywhere();
        self.address(Room::Theirs, any)
    }

    fn look_into(&mut self, room: u32, todo: &mut Vec<Set>, by_types: bool) {
        self.all[room as usize].read_in = self.pass;
        self.sets.spend(1 + self.all[room as usize].lies.len());
        for number in 0.. {
            let Some(piece) = self.all[room as usize].lies.get(number).copied() else { break };
            let one = self.in_piece(piece);
            todo.push(if by_types { self.only(one, |rooms, atom| !rooms.is_number(atom)) } else { one });
        }
    }

    /// Has this come as a number, or is there only a part of an address left in a number? Whoever goes by types doesn't take that for an address.
    pub fn is_number(&self, atom: Atom) -> bool {
        atom.off.is_bits()
            || match self.room(atom.room) {
                Room::Behind(_, _, how) => how.is_number,
                Room::In(slot) => self.numbers_in.get(slot as usize).is_some_and(|one| *one),
                Room::World | Room::Numbers | Room::Steady | Room::Anywhere | Room::Code(..) | Room::Name(..) | Room::Constant(_) | Room::Own(_) | Room::Made(..) => false,
                Room::Each(..) | Room::Far(_) | Room::Answer(..) | Room::Thrown(_) | Room::Theirs | Room::Apart(..) => false,
            }
    }

    /// Distances in there don't stay distances: otherwise there would be distances between distances, without an end.
    fn without_distances(&mut self, one: Set) -> Set {
        let mut all = self.sets.only(one, !0, |atom| !matches!(self.all[atom.room as usize].room, Room::Apart(..)));
        for at in 0.. {
            let Some(atom) = self.sets.atom(one, at) else { break };
            if let Room::Apart(a, b) = self.room(atom.room) {
                let both = self.sets.and(a, b);
                let both = self.bits(both);
                all = self.sets.and(all, both);
            }
        }
        all
    }

    /// Is one of these the address of something? A distance is none.
    pub fn leads_somewhere(&self, one: Set) -> bool {
        self.sets.atoms(one).iter().any(|atom| !matches!(self.room(atom.room), Room::Apart(..)))
    }

    /// The one room that all of these addresses lead into, if it's the same thing each time, and no part of any address is missing.
    fn only_room(&self, one: Set) -> Option<u32> {
        if self.sets.has(one, STRANGE | GIVEN | MADE | PLAIN | STEADY) {
            return None;
        }
        let mut all = self.sets.atoms(one).iter().map(|atom| (self.same(atom.room), atom.off.is_bits()));
        let (first, _) = all.next().filter(|one| !one.1)?;
        let is_one = match self.room(first) {
            Room::Own(_) | Room::Made(..) | Room::Constant(_) | Room::Numbers | Room::Steady | Room::Code(..) | Room::Name(..) | Room::In(_) => true,
            // What stood at one place when this function began
            Room::Behind(_, off, how) => off.is_exact() && !how.is_late,
            Room::World | Room::Anywhere | Room::Each(..) | Room::Far(_) | Room::Answer(..) | Room::Thrown(_) | Room::Theirs | Room::Apart(..) => false,
        };
        (is_one && all.all(|one| one == (first, false))).then_some(first)
    }

    /// Do both lead into the same room, and nowhere else?
    pub fn is_same_room(&self, a: Set, b: Set) -> bool {
        self.only_room(a).is_some_and(|one| self.only_room(b) == Some(one))
    }

    /// How far it is from the second one to the first one. If both are in the same room, that's a number that says nothing about where it is. In any other case, somebody may get from one to the other
    /// with it, so the addresses are still in there.
    pub fn distance(&mut self, a: Set, b: Set) -> Set {
        let (a, b) = (self.without_distances(a), self.without_distances(b));
        if self.is_same_room(a, b) {
            return Sets::marks(COUNTED);
        }
        let is_open = |one: Set| self.sets.atoms(one).iter().any(|atom| self.is_open(atom.room));
        if (is_open(a) || is_open(b)) && self.sets.many(a) > 0 && self.sets.many(b) > 0 {
            return self.address(Room::Apart(a, b), Off::BITS);
        }
        let both = self.sets.and(a, b);
        let both = self.sets.with(both, COUNTED);
        self.bits(both)
    }

    /// For whoever says what a function does: everything that has been written into this room. What it means depends on who has it, so nobody else may ask.
    pub fn told(&self, room: u32) -> &[Piece] {
        &self.all[self.same(room) as usize].lies
    }

    /// The same for those that don't belong to this function: something has been left there.
    pub fn left(&self) -> &[u32] {
        &self.left
    }
}
