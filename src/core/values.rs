//! What may a register hold, or a place in memory? For the search for needs: `follow.rs` works with it, and NOTES.md says why it's like this.
//!
//! A value is a set of what it may be: addresses in rooms, functions, and marks for everything else. It's never "nothing in particular". An empty set says that nobody has
//! been here yet, and if it's still empty at the end, somebody has forgotten to say something. Whoever calls that is open.

use rustc_hash::{FxHashMap, FxHasher};
use std::cell::Cell;
use std::hash::Hasher;

/// Null, or memory that has zeros in it from the beginning. It leads nowhere.
pub const ZERO: u8 = 1;
/// A number too small for an address, or one that nobody has ever set. It leads nowhere either.
pub const SMALL: u8 = 2;
/// Worked out here from other plain numbers. It's no address, unless somebody has put one together from the bits of another.
pub const COUNTED: u8 = 4;
/// A number that somebody outside has chosen, or that lies where others can change it.
pub const GIVEN: u8 = 8;
/// An address out of a global that has no functions in it, by its type. What lies there may be anything but that.
pub const PLAIN: u8 = 16;
/// Out of a global whose functions never get exchanged. The library that has it may call them, and nobody else.
pub const STEADY: u8 = 32;
/// An address that a function of the project has made of a number that was only `COUNTED`. Nobody knows what lies there.
pub const MADE: u8 = 64;
/// Anything at all: whatever others may have put there.
pub const STRANGE: u8 = 128;

/// So many bytes from the beginning of a room. Either exactly that many, or that many and some number times `step` more: up to some end, without one, or in both directions.
/// Or nobody knows.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Off {
    at: i32,
    /// 0: exactly there.
    step: u16,
    /// Less than so many bytes further. 0: in both directions, and `UP`: from there on.
    len: u16,
}

impl Off {
    /// Only for `between.rs`.
    pub fn raw(self) -> [u8; 8] {
        let Off { at, step, len } = self;
        ((at as u32 as u64) | (step as u64) << 32 | (len as u64) << 48).to_le_bytes()
    }

    pub fn of_raw(raw: [u8; 8]) -> Off {
        let all = u64::from_le_bytes(raw);
        Off { at: all as u32 as i32, step: (all >> 32) as u16, len: (all >> 48) as u16 }
    }
}

/// `16`, `16..%8` (from there on, every eighth), `16..48%8`, `4%8` (in both directions), or `bits`.
impl std::fmt::Debug for Off {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        if self.is_bits() {
            return f.write_str("bits");
        }
        write!(f, "{}", self.at)?;
        if self.is_exact() {
            return Ok(());
        }
        match self.ends() {
            (Some(_), Some(end)) => write!(f, "..{end}%{}", self.step),
            (Some(_), None) => write!(f, "..%{}", self.step),
            (None, _) => write!(f, "%{}", self.step),
        }
    }
}

/// How what's read lies to what has been written.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Meets {
    Never,
    /// It's the same bytes.
    Whole,
    /// Some of the bytes, or more than those.
    Partly,
}

const UP: u16 = u16::MAX;
/// This step says that it's no address any more, but some of its bits.
const NO_STEP: u16 = u16::MAX;
const MOST_STEP: u64 = 1 << 12;
const MOST: i64 = 1 << 30;
/// Room for so many bytes, or more: nobody knows how many.
pub const ANY_SIZE: u32 = u32::MAX;

pub fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

impl Off {
    pub const START: Off = Off { at: 0, step: 0, len: 0 };
    pub const ANY: Off = Off { at: 0, step: 1, len: 0 };
    pub const BITS: Off = Off { at: 0, step: NO_STEP, len: 0 };

    /// `end`: the first place that it can't be any more. `None`: there's none. And in both directions, it can also lie before `at`.
    fn new(at: i64, step: u64, end: Option<i64>, is_both: bool) -> Off {
        // what's too big for this only gets a smaller step, or none that anybody knows
        let step = if step >= MOST_STEP { gcd(step, MOST_STEP) } else { step };
        if !(-MOST..MOST).contains(&at) {
            return if is_both { Off::new(at.rem_euclid(step.max(1) as i64), step.max(1), None, true) } else { Off::ANY };
        }
        if step == 0 {
            return Off { at: at as i32, step: 0, len: 0 };
        }
        if is_both {
            return Off { at: at.rem_euclid(step as i64) as i32, step: step as u16, len: 0 };
        }
        let len = end.map_or(i64::MAX, |end| end - at);
        // Nothing but the first place is left
        if len <= step as i64 {
            return Off { at: at as i32, step: 0, len: 0 };
        }
        Off { at: at as i32, step: step as u16, len: if len >= UP as i64 { UP } else { len as u16 } }
    }

    pub fn exactly(at: i64) -> Off {
        Off::new(at, 0, None, false)
    }

    /// Some number times `step` behind the beginning, but less than `within`. 0: nobody says so, and it may also lie before it.
    pub fn many(step: u64, within: u64) -> Off {
        if step == 0 { Off::START } else { Off::new(0, step, Some(within.min(MOST as u64) as i64), within == 0) }
    }

    /// The same step again, as often as somebody likes.
    pub fn repeated(self) -> Off {
        if self.is_bits() || self == Off::START {
            return self;
        }
        Off::many(gcd(self.step as u64, self.at.unsigned_abs() as u64), if self.is_both() || self.at < 0 { 0 } else { u64::MAX })
    }

    pub fn is_bits(self) -> bool {
        self == Off::BITS
    }

    pub fn is_exact(self) -> bool {
        self.step == 0
    }

    pub fn exact(self) -> Option<i64> {
        self.is_exact().then_some(self.at as i64)
    }

    fn is_both(self) -> bool {
        self.step != 0 && self.len == 0
    }

    /// The first place, and the first one behind the last. `None`: there's no such place.
    fn ends(self) -> (Option<i64>, Option<i64>) {
        let at = self.at as i64;
        match (self.step, self.len) {
            (0, _) => (Some(at), Some(at + 1)),
            (_, 0) => (None, None),
            (_, UP) => (Some(at), None),
            (_, len) => (Some(at), Some(at + len as i64)),
        }
    }

    /// The last place, if there's one.
    fn last(self) -> Option<i64> {
        self.ends().1.map(|end| self.at as i64 + (end - 1 - self.at as i64) / self.step.max(1) as i64 * self.step as i64)
    }

    pub fn plus(self, by: i64) -> Off {
        if self.is_bits() || by == 0 { self } else { self.and(Off::exactly(by)) }
    }

    /// So far behind this one as the other one says.
    pub fn and(self, by: Off) -> Off {
        if self.is_bits() || by.is_bits() {
            return Off::BITS;
        }
        if by == Off::START {
            return self;
        }
        let ends = (self.ends().1, by.ends().1);
        let end = if let (Some(a), Some(b)) = ends { Some(a + b - 1) } else { None };
        Off::new(self.at as i64 + by.at as i64, gcd(self.step as u64, by.step as u64), end, self.is_both() || by.is_both())
    }

    /// Is each place of the other one also a place of this one?
    pub fn includes(self, other: Off) -> bool {
        if self == other || self.is_bits() || other.is_bits() || self.is_exact() {
            return self == other;
        }
        let step = self.step as i64;
        let ((from, to), other_from) = (self.ends(), other.ends().0);
        other.step as i64 % step == 0
            && (other.at as i64 - self.at as i64) % step == 0
            && from.is_none_or(|one| other_from.is_some_and(|other| other >= one))
            && to.is_none_or(|one| other.last().is_some_and(|other| other < one))
    }

    /// How far this one is behind the other.
    pub fn minus(self, from: Off) -> Off {
        if self.is_bits() || from.is_bits() {
            return Off::BITS;
        }
        match from.exact() {
            Some(at) => self.plus(-at),
            None => Off::new(self.at as i64 - from.at as i64, gcd(self.step as u64, from.step as u64), None, true),
        }
    }

    /// Where one of the two may be, and maybe also in between.
    fn or(self, other: Off) -> Off {
        if self == other {
            return self;
        }
        if self.is_bits() || other.is_bits() {
            return Off::BITS;
        }
        let step = gcd(gcd(self.step as u64, other.step as u64), self.at.abs_diff(other.at) as u64).max(1);
        let ((from, to), (other_from, other_to)) = (self.ends(), other.ends());
        let (Some(from), Some(other_from)) = (from, other_from) else { return Off::new(self.at as i64, step, None, true) };
        let end = if let (Some(a), Some(b)) = (to, other_to) { Some(a.max(b)) } else { None };
        Off::new(from.min(other_from), step, end, false)
    }

    fn is_range(self) -> bool {
        !self.is_exact() && !self.is_bits()
    }

    /// These places were known before, and now it's those. If there are more of them in one direction, there will be more and more.
    fn grown(self, to: Off) -> Off {
        let ((from, end), (new_from, new_end)) = (self.ends(), to.ends());
        if from.is_some_and(|from| new_from.is_none_or(|new| new < from)) {
            Off::new(to.at as i64, to.step as u64, None, true)
        } else if end.is_some_and(|end| new_end.is_none_or(|new| new > end)) {
            Off::new(to.at as i64, to.step as u64, None, false)
        } else {
            to
        }
    }

    /// Does the other one say nothing more?
    pub fn has(self, other: Off) -> bool {
        if self == other {
            return true;
        }
        if self.is_bits() || other.is_bits() || self.is_exact() {
            return false;
        }
        let ((from, to), (other_from, other_to)) = (self.ends(), other.ends());
        let begins = from.is_none_or(|from| other_from.is_some_and(|other| from <= other));
        let ends = to.is_none_or(|to| other_to.is_some_and(|other| other <= to));
        let step = self.step as i64;
        begins && ends && other.step as i64 % step == 0 && (other.at as i64 - self.at as i64) % step == 0
    }

    /// Only the places from here to there, without the last one.
    pub fn between(self, from: i64, to: i64) -> Option<Off> {
        if self.is_bits() {
            return Some(self);
        }
        if let Some(at) = self.exact() {
            return (from..to).contains(&at).then_some(self);
        }
        let (first, last) = self.ends();
        let from = from.max(first.unwrap_or(i64::MIN));
        let to = to.min(last.unwrap_or(i64::MAX));
        // The first one from there on
        let step = self.step.max(1) as i64;
        let from = from.saturating_add((self.at as i64).wrapping_sub(from).rem_euclid(step));
        (from < to && first.is_none_or(|first| first <= from)).then(|| Off::new(from, self.step as u64, (to != i64::MAX).then_some(to), false))
    }

    /// This one was written, so many bytes from there on. The other one gets read.
    pub fn meets(self, size: u32, other: Off, wide: u32) -> Meets {
        if self.is_bits() || other.is_bits() {
            return Meets::Partly;
        }
        // Everything of one lies before the other one
        let is_before = |a: Off, size: u32, b: Off| matches!((a.last(), b.ends().0), (Some(last), Some(from)) if size != ANY_SIZE && last + size as i64 <= from);
        if is_before(self, size, other) || is_before(other, wide, self) {
            return Meets::Never;
        }
        let further = other.at as i64 - self.at as i64;
        let step = gcd(self.step as u64, other.step as u64) as i64;
        if step == 0 {
            return if further == 0 && size == wide { Meets::Whole } else { Meets::Partly };
        }
        // Nobody reads a part of one address together with a part of the next, so with the same size it's all of it, or nothing
        if step == 1 && size == wide {
            return Meets::Whole;
        }
        let further = further.rem_euclid(step);
        let is_apart = size != ANY_SIZE && wide != ANY_SIZE && further >= size as i64 && step - further >= wide as i64;
        if is_apart { Meets::Never } else if further == 0 && size == wide { Meets::Whole } else { Meets::Partly }
    }
}

impl Off {
    /// May only a part of what gets read there have been written with this one, so that the rest comes from somebody else? `size` and `wide` as in `meets`, which has said that they do meet. Something with
    /// `ANY_SIZE` goes on until the end. Nobody knows of some places how they lie to each other, and then what's large enough covers all of it.
    pub fn cuts(self, size: u32, other: Off, wide: u32) -> bool {
        let step = gcd(self.step as u64, other.step as u64) as i64;
        if self.is_bits() || other.is_bits() || step % 8 != 0 {
            return size < wide;
        }
        let (size, wide) = (if size == ANY_SIZE { i64::MAX / 4 } else { size as i64 }, wide.min(1 << 20) as i64);
        let mut further = other.at as i64 - self.at as i64;
        if step == 0 {
            return further < 0 && further + wide > 0 || further < size && further + wide > size;
        }
        further = further.rem_euclid(step);
        // The last one that begins in front of it, and the last one that still begins in it
        let (before, last) = (if further == 0 { -step } else { further - step }, size - 1 - (size - 1 - further).rem_euclid(step));
        before + wide > 0 || last >= 0 && last + wide > size
    }
}

/// An address in a room, or a function, which is a room that nobody looks into. What the rooms are, only `rooms.rs` knows.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Atom {
    pub room: u32,
    pub off: Off,
}

/// A place in `Sets`.
pub type Set = u32;

/// All values of one function, each of them once. So two are the same if their numbers are.
pub struct Sets {
    atoms: Vec<Atom>,
    /// Where they begin, how many there are, and the marks.
    all: Vec<(u32, u32, u8)>,
    /// Where each one is in `all`, by what's in it.
    table: Vec<Set>,
    sums: FxHashMap<(Set, Set), Set>,
    scratch: Vec<Atom>,
    /// Rooms that are one by now, as nobody can tell apart any more what lies in which of them. By room: the number of the one that stands for all of them, plus one.
    same: Vec<u32>,
    /// How often that has happened.
    pub merges: u32,
    /// How much has been done so far for this function, in here and by whoever works with these: about one for each value that somebody looked at. So it's the same each time, on any machine.
    work: Cell<u64>,
    /// With more than that, whoever is at work here gets out at once, wherever he is, see `up_to`.
    most: Cell<u64>,
}

/// What comes along when somebody gets out like that.
struct Enough;

/// Nobody has been here yet.
pub const NEW: Set = 0;
const ONLY_MARKS: usize = 256;
/// So many places in one room stay apart, and then it's one that says from where to where.
const MOST_PLACES: usize = 3;

/// Nothing: it took more than `Sets::limit`. Then whatever it has left behind half done has to be cleared. Anybody else's panic goes on.
pub fn up_to_limit<R>(work: impl FnOnce() -> R) -> Option<R> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)) {
        Ok(found) => Some(found),
        Err(why) if why.is::<Enough>() => None,
        Err(why) => std::panic::resume_unwind(why),
    }
}

impl Default for Sets {
    fn default() -> Sets {
        let mut sets = Sets { atoms: vec![], all: vec![], table: vec![], sums: FxHashMap::default(), scratch: vec![], same: vec![], merges: 0, work: Cell::new(0), most: Cell::new(u64::MAX) };
        sets.clear();
        sets
    }
}

fn hash(flags: u8, atoms: &[Atom]) -> usize {
    let mut hasher = FxHasher::default();
    hasher.write_u8(flags);
    atoms.iter().for_each(|one| {
        hasher.write_u64((one.room as u64) << 32 | one.off.at as u32 as u64);
        hasher.write_u32((one.off.step as u32) << 16 | one.off.len as u32);
    });
    let all = hasher.finish();
    (all ^ all >> 29) as usize
}

impl Sets {
    pub fn clear(&mut self) {
        self.atoms.clear();
        // The number of what has only marks is the marks themselves
        self.all.truncate(ONLY_MARKS);
        (self.all.len()..ONLY_MARKS).for_each(|marks| self.all.push((0, 0, marks as u8)));
        self.sums.clear();
        self.table.clear();
        self.table.resize(1 << 8, NEW);
        self.same.clear();
        self.merges = 0;
        self.work.set(0);
    }

    /// From now on, all of these are one room, and it's the first of them. Whoever has the address of one of them may have that of any place in any of them.
    pub fn merge(&mut self, rooms: &[u32]) {
        let Some(first) = rooms.iter().copied().min() else { return };
        self.same.resize(self.same.len().max(rooms.iter().copied().max().unwrap_or(0) as usize + 1), 0);
        rooms.iter().for_each(|one| self.same[*one as usize] = first + 1);
        self.same.iter_mut().filter(|one| **one != 0 && rooms.contains(&(**one - 1))).for_each(|one| *one = first + 1);
        self.sums.clear();
        self.merges += 1;
    }

    /// Which room stands for this one?
    pub fn same(&self, room: u32) -> u32 {
        match self.same.get(room as usize) {
            None | Some(0) => room,
            Some(one) => *one - 1,
        }
    }

    /// The same address, now that some rooms have become one.
    pub fn settled(&self, one: Atom) -> Atom {
        match self.same.get(one.room as usize) {
            None | Some(0) => one,
            Some(room) => Atom { room: *room - 1, off: if one.off.is_bits() { one.off } else { Off::ANY } },
        }
    }

    /// See `work`.
    pub fn spend(&self, much: usize) {
        let work = self.work.get() + much as u64;
        self.work.set(work);
        if work > self.most.get() {
            self.gets_out();
        }
    }

    #[cold]
    fn gets_out(&self) {
        // Whoever tidies up on the way may count as well
        self.most.set(u64::MAX);
        std::panic::resume_unwind(Box::new(Enough));
    }

    /// From here on, nobody spends more than this. It counts from the last `clear` on.
    pub fn limit(&self, most: u64) {
        self.most.set(most);
    }

    pub fn spent(&self) -> u64 {
        self.work.get()
    }

    /// Is there an address in there that leads into this room?
    pub fn leads_to(&self, one: Set, room: u32) -> bool {
        let all = self.atoms(one);
        if self.merges == 0 {
            self.spend(1);
            return all.get(all.partition_point(|atom| atom.room < room)).is_some_and(|atom| atom.room == room);
        }
        // The old numbers aren't in order any more
        self.spend(1 + all.len());
        let room = self.same(room);
        all.iter().any(|atom| self.same(atom.room) == room)
    }

    /// What has only these marks.
    pub fn marks(marks: u8) -> Set {
        marks as Set
    }

    pub fn flags(&self, one: Set) -> u8 {
        self.all[one as usize].2
    }

    pub fn has(&self, one: Set, marks: u8) -> bool {
        self.flags(one) & marks != 0
    }

    pub fn atoms(&self, one: Set) -> &[Atom] {
        let (from, many, _) = self.all[one as usize];
        &self.atoms[from as usize..(from + many) as usize]
    }

    /// One of its addresses. That's faster than `atoms`, if something else changes in between.
    pub fn atom(&self, one: Set, at: usize) -> Option<Atom> {
        let (from, many, _) = self.all[one as usize];
        (at < many as usize).then(|| self.atoms[from as usize + at])
    }

    pub fn many(&self, one: Set) -> usize {
        self.all[one as usize].1 as usize
    }

    /// They have to be sorted, each one once.
    fn get(&mut self, flags: u8, atoms: &[Atom]) -> Set {
        if atoms.is_empty() {
            return flags as Set;
        }
        self.spend(1 + atoms.len());
        if (self.all.len() - ONLY_MARKS) * 2 > self.table.len() {
            self.table = vec![NEW; self.table.len() * 4];
            for one in ONLY_MARKS..self.all.len() {
                let (from, many, flags) = self.all[one];
                let mut at = hash(flags, &self.atoms[from as usize..(from + many) as usize]) & (self.table.len() - 1);
                while self.table[at] != NEW {
                    at = (at + 1) & (self.table.len() - 1);
                }
                self.table[at] = one as Set;
            }
        }
        let mut at = hash(flags, atoms) & (self.table.len() - 1);
        loop {
            let one = self.table[at];
            if one == NEW {
                break;
            }
            if self.flags(one) == flags && self.atoms(one) == atoms {
                return one;
            }
            at = (at + 1) & (self.table.len() - 1);
        }
        let one = self.all.len() as Set;
        self.all.push((self.atoms.len() as u32, atoms.len() as u32, flags));
        self.atoms.extend_from_slice(atoms);
        self.table[at] = one;
        one
    }

    /// In any order, and as often as anybody likes.
    pub fn of(&mut self, flags: u8, atoms: impl IntoIterator<Item = Atom>) -> Set {
        let mut all = std::mem::take(&mut self.scratch);
        all.clear();
        all.extend(atoms.into_iter().map(|one| self.settled(one)));
        if all.len() > 1 {
            all.sort_unstable();
            all.dedup();
            tidy(&mut all);
        }
        let one = self.get(flags, &all);
        self.scratch = all;
        one
    }

    pub fn one(&mut self, room: u32, off: Off) -> Set {
        let one = self.settled(Atom { room, off });
        self.get(0, &[one])
    }

    /// Whatever may be in one or in the other.
    pub fn and(&mut self, a: Set, b: Set) -> Set {
        if a == b || b == NEW {
            return a;
        }
        if a == NEW {
            return b;
        }
        let key = (a.min(b), a.max(b));
        if key.1 < ONLY_MARKS as Set {
            return a | b;
        }
        if let Some(known) = self.sums.get(&key) {
            return *known;
        }
        self.spend(self.many(a) + self.many(b));
        let flags = self.flags(a) | self.flags(b);
        let mut all = std::mem::take(&mut self.scratch);
        all.clear();
        all.extend_from_slice(self.atoms(a));
        all.extend_from_slice(self.atoms(b));
        if self.merges > 0 {
            all.iter_mut().for_each(|one| *one = self.settled(*one));
        }
        all.sort_unstable();
        all.dedup();
        tidy(&mut all);
        let sum = self.get(flags, &all);
        self.scratch = all;
        self.sums.insert(key, sum);
        sum
    }

    /// The same, for something that gets more and more each time that somebody goes around: `old` is what it was until now. That has to end at some time.
    pub fn grow(&mut self, old: Set, more: Set) -> Set {
        let sum = self.and(old, more);
        if sum == old || !self.atoms(old).iter().any(|one| one.off.is_range()) {
            return sum;
        }
        let known = |room: u32| self.atoms(old).iter().find(|one| one.room == room && one.off.is_range());
        let all: Vec<Atom> = self.atoms(sum).iter().map(|one| match known(one.room) {
            Some(before) if one.off.is_range() => Atom { off: before.off.grown(one.off), ..*one },
            _ => *one,
        }).collect();
        self.of(self.flags(sum), all)
    }

    /// The same with other marks.
    pub fn with(&mut self, one: Set, flags: u8) -> Set {
        if self.flags(one) == flags {
            return one;
        }
        let atoms: Vec<Atom> = self.atoms(one).to_vec();
        self.get(flags, &atoms)
    }

    /// Only those that fit.
    pub fn only(&mut self, one: Set, flags: u8, fits: impl Fn(Atom) -> bool) -> Set {
        let all: Vec<Atom> = self.atoms(one).iter().copied().filter(|one| fits(*one)).collect();
        let flags = flags & self.flags(one);
        self.get(flags, &all)
    }
}

/// Two places in the same room where one of them says it all, or too many of them. They're sorted, so all of a room come one after the other.
fn tidy(all: &mut Vec<Atom>) {
    let (mut from, mut done) = (0, 0);
    while from < all.len() {
        let room = all[from].room;
        let mut to = from + 1;
        while to < all.len() && all[to].room == room {
            to += 1;
        }
        let first = done;
        for at in from..to {
            let one = all[at];
            if to - from == 1 || !(from..to).any(|other| other != at && all[other].off.has(one.off)) {
                all[done] = one;
                done += 1;
            }
        }
        // The bits of an address say nothing about a place, so they stay apart from it
        let bits = all[first..done].iter().filter(|one| one.off.is_bits()).count();
        let ranges = all[first..done].iter().filter(|one| one.off.is_range()).count();
        if done - first - bits > MOST_PLACES || ranges > 0 && done - first - bits > 1 {
            let whole = all[first..done].iter().map(|one| one.off).filter(|one| !one.is_bits()).reduce(Off::or);
            all[first].off = whole.unwrap_or(Off::ANY);
            if bits > 0 {
                all[first + 1] = Atom { room, off: Off::BITS };
            }
            done = first + 1 + bits;
            all[first..done].sort_unstable();
        }
        from = to;
    }
    all.truncate(done);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The limit counts in the middle of a step as well, and only that: somebody else's panic is none of its business.
    #[test]
    fn whoever_counts_too_much_gets_out() {
        let sets = Sets::default();
        sets.limit(100);
        assert!(up_to_limit(|| loop { sets.spend(7) }).is_none());
        assert_eq!(sets.spent(), 105);
        assert_eq!(up_to_limit(|| { sets.spend(1000); 3 }), Some(3));
        assert!(std::panic::catch_unwind(|| up_to_limit(|| std::panic::resume_unwind(Box::new("another one")))).is_err());
    }

    #[test]
    fn places_meet() {
        let at = Off::exactly;
        assert_eq!(at(8).meets(8, at(8), 8), Meets::Whole);
        assert_eq!(at(8).meets(8, at(16), 8), Meets::Never);
        assert_eq!(at(8).meets(8, at(0), 8), Meets::Never);
        assert_eq!(at(8).meets(8, at(12), 4), Meets::Partly);
        assert_eq!(at(8).meets(ANY_SIZE, at(800), 8), Meets::Partly);
        assert_eq!(at(8).meets(ANY_SIZE, at(0), 8), Meets::Never);
        // the second field of each of many pairs
        let second = at(8).and(Off::many(16, 0));
        assert_eq!(second.meets(8, at(24), 8), Meets::Whole);
        assert_eq!(second.meets(8, at(16), 8), Meets::Never);
        assert_eq!(second.meets(8, Off::many(24, 0), 8), Meets::Whole);
        assert_eq!(second.meets(4, at(12), 4), Meets::Never);
        assert_eq!(second.meets(8, at(-8), 8), Meets::Whole);
        assert_eq!(second.meets(8, Off::ANY, 8), Meets::Whole);
        assert_eq!(second.meets(8, Off::ANY, 1), Meets::Partly);
        assert_eq!(Off::many(8, 0).meets(1, at(4), 4), Meets::Never);
        assert_eq!(Off::many(8, 0).meets(8, at(4), 8), Meets::Partly);
        assert!(Off::BITS.is_bits() && !Off::ANY.is_bits() && !Off::ANY.is_exact() && Off::START.is_exact());
        assert_eq!((at(1 << 40), at(-7).exact(), at(-7).plus(7)), (Off::ANY, Some(-7), Off::START));
        assert!(second.has(at(24)) && !second.has(at(16)) && Off::ANY.has(at(16)) && !at(8).has(at(16)) && !Off::ANY.has(Off::BITS));
    }

    #[test]
    fn places_have_ends() {
        let at = Off::exactly;
        // a text of 16 bytes at 8, and what comes behind it
        let text = at(8).and(Off::many(1, 16));
        assert_eq!((text.meets(1, at(24), 8), text.meets(1, at(0), 8), text.meets(1, at(16), 8)), (Meets::Never, Meets::Never, Meets::Partly));
        assert_eq!((text.ends(), text.plus(8).ends(), text.minus(at(8)).ends()), ((Some(8), Some(24)), (Some(16), Some(32)), (Some(0), Some(16))));
        assert!(text.has(at(23)) && !text.has(at(24)) && !text.has(at(7)));
        // the third field of 4 with 24 bytes each
        let third = at(16).and(Off::many(24, 96));
        assert_eq!((third.meets(8, at(88), 8), third.meets(8, at(112), 8), third.meets(8, at(80), 8)), (Meets::Whole, Meets::Never, Meets::Never));
        assert_eq!((Off::many(24, 24), Off::many(0, 0)), (Off::START, Off::START));
        // one of two, one of three, and then it goes on like that
        let two = at(8).or(at(24));
        assert_eq!((two.has(at(8)), two.has(at(24)), two.has(at(16)), two.has(at(40))), (true, true, false, false));
        assert_eq!(two.or(at(40)).ends(), (Some(8), Some(41)));
        let more = two.grown(two.or(at(40)));
        assert_eq!((more.has(at(4008)), more.has(at(-8)), more.ends()), (true, false, (Some(8), None)));
        assert_eq!((two.grown(two.or(at(-8))).ends(), more.grown(more.or(at(48))), two.grown(two)), ((None, None), more.or(at(48)), two));
        assert_eq!(at(8).minus(Off::many(24, 0)).between(0, 24), Some(at(8)));
        assert_eq!((Off::many(8, 0).between(3, 20).unwrap().ends(), Off::many(8, 0).between(1, 8), at(5).between(5, 6), at(5).between(6, 9)), ((Some(8), Some(20)), None, Some(at(5)), None));
        assert_eq!(more.between(10, i64::MAX).unwrap().ends(), (Some(24), None));
    }

    /// By trying out: each place of the one is asked for in the other.
    /// Every place that both can be, one by one: whoever reads something of which only a part has been written has to hear that.
    #[test]
    fn what_covers_a_part_is_seen() {
        let offs = || [0, 4, 8, 12].into_iter().flat_map(|at| [(0, 0), (8, 0), (8, 40), (16, 48), (24, 72)].map(|(step, within)| (at, if step == 0 { Off::exactly(at) } else { Off::exactly(at).and(Off::many(step, within)) })));
        let places = |(at, off): (i64, Off)| -> Vec<i64> { if off.is_exact() { vec![at] } else { (-10..30).map(|many| at + many * off.step as i64).filter(|at| off.includes(Off::exactly(*at))).collect() } };
        let mut many = 0;
        for (written, read) in offs().flat_map(|one| offs().map(move |other| (one, other))) {
            for (size, wide) in [1, 2, 4, 5, 8, 12, 16, ANY_SIZE].into_iter().flat_map(|size| [(size, 4), (size, 8)]) {
                let end = |at: i64| if size == ANY_SIZE { i64::MAX } else { at + size as i64 };
                let is_torn = |a: i64, b: i64| a < b + wide as i64 && b < end(a) && (b < a || b + wide as i64 > end(a));
                let is_so = places(written).iter().any(|a| places(read).iter().any(|b| is_torn(*a, *b)));
                let says = written.1.meets(size, read.1, wide) == Meets::Partly && written.1.cuts(size, read.1, wide);
                assert!(says || !is_so, "{written:?} with {size} bytes, and {read:?} with {wide}");
                many += is_so as u32;
            }
        }
        assert!(many > 1000, "{many}");
    }

    #[test]
    fn places_lie_in_others() {
        let places = |one: Off| (-200..200).filter(|at| one.meets(1, Off::exactly(*at), 1) != Meets::Never).collect::<Vec<i64>>();
        let mut all = vec![Off::START, Off::ANY, Off::exactly(8), Off::exactly(24)];
        for step in [1, 4, 8, 16] {
            for at in [0, 4, 8, 24] {
                all.extend([0, 40, u64::MAX].map(|within| Off::exactly(at).and(Off::many(step, within))));
            }
        }
        for one in &all {
            for other in &all {
                let (has, wanted) = (places(*one), places(*other));
                assert_eq!(one.includes(*other), wanted.iter().all(|at| has.contains(at)), "{one:?} {other:?}");
            }
        }
        assert!(Off::BITS.includes(Off::BITS) && !Off::BITS.includes(Off::START) && !Off::ANY.includes(Off::BITS));
    }

    #[test]
    fn sets_are_the_same() {
        let mut sets = Sets::default();
        let (a, b) = (sets.one(3, Off::START), sets.one(5, Off::exactly(8)));
        let both = sets.and(a, b);
        assert_eq!((both, sets.and(both, a)), (sets.and(b, a), both));
        assert_eq!(sets.atoms(both).len(), 2);
        assert_eq!(sets.and(Sets::marks(ZERO), Sets::marks(GIVEN)), Sets::marks(ZERO | GIVEN));
        let marked = sets.and(both, Sets::marks(STRANGE));
        assert!(sets.has(marked, STRANGE) && !sets.has(both, STRANGE) && marked != both);
        // anywhere in the room says more than one place
        let anywhere = sets.one(3, Off::ANY);
        assert_eq!(sets.and(a, anywhere), anywhere);
        // so many places become every eighth byte from here to there
        let (mut many, mut more, mut less) = (NEW, NEW, NEW);
        for at in 0..10 {
            let (one, back) = (sets.one(7, Off::exactly(8 * at)), sets.one(7, Off::exactly(-8 * at)));
            (many, more, less) = (sets.and(many, one), sets.grow(more, one), sets.grow(less, back));
        }
        let has = |one: Set, at: i64| sets.atoms(one).len() == 1 && sets.atoms(one)[0].off.has(Off::exactly(at));
        assert_eq!([72, 80, -8, 4].map(|at| has(many, at)), [true, false, false, false]);
        // and if it's about to go on like that, all of them
        assert_eq!([72, 800, -8, 4].map(|at| has(more, at)), [true, true, false, false]);
        assert_eq!([-72, -800, 4].map(|at| has(less, at)), [true, true, false]);
        // whoever has started further back has them all, and it doesn't matter who says so first
        let behind = sets.one(7, Off::many(8, u64::MAX).plus(8));
        assert_eq!((sets.grow(more, behind), sets.and(behind, more)), (more, more));
        let bits = sets.one(7, Off::BITS);
        let both = sets.and(many, bits);
        assert_eq!(sets.many(both), 2);
        for room in 0..5000 {
            let one = sets.one(room, Off::START);
            assert_eq!(sets.one(room, Off::START), one);
        }
        assert_eq!(sets.one(3, Off::START), a);
        sets.clear();
        assert_eq!(sets.one(9, Off::START), 256);
    }
}
