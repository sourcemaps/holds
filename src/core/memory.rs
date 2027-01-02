//! What stands in memory on one path: numbers as terms, addresses as places in objects, and inputs that nobody has looked at yet.

use super::facts::{Facts, Found};
use super::form::{Access, Case, Field, Global, Kind, Shown, Text, Type, TypeId, Val};
use super::program::{Glob, Target};
use super::run::{Code, Leaf, Machine, Res, Stop, give_up, has_own, is_plain, leaves};
use super::terms::{Likely, Node, Op, Range, Term, Terms, mask};
use super::view::Here;
use super::work;
use rustc_hash::{FxHashMap, FxHashSet};
use std::rc::Rc;

/// An object: one that a path has made itself, or one of the globals, which belong to the whole program, and no path can change them. Each kind has a list
/// of its own, and the globals come behind all others.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Obj(u32);

/// Objects from here on are globals.
const GLOBAL: u32 = 1 << 31;

impl Obj {
    /// By its place in `Memory::objects`.
    pub(super) const fn own(at: usize) -> Self {
        Obj(at as u32)
    }

    /// By its place in `Machine::globals`.
    const fn global(at: usize) -> Self {
        Obj(GLOBAL + at as u32)
    }

    pub const fn is_global(self) -> bool {
        self.0 >= GLOBAL
    }

    /// The place in the list that it belongs to.
    pub const fn at(self) -> usize {
        (self.0 % GLOBAL) as usize
    }
}

/// Only the number: that's how it stands in everything that gets written down.
impl std::fmt::Debug for Obj {
    fn fmt(&self, into: &mut std::fmt::Formatter) -> std::fmt::Result {
        std::fmt::Debug::fmt(&self.0, into)
    }
}

const MOST_PIECES: u64 = 2048;
const MOST_PLACES: usize = 32;

pub const NEVER_SET: &str = "depends on something that was never set";

/// The smallest thing that a register or a piece of memory holds.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Atom {
    /// Also a decimal, as its bits, and an address that leads to no object.
    Num(Term),
    Ptr(Obj, Term),
    /// The address of a function: a place in `Machine::codes`.
    Code(u32),
    /// A function that came from outside.
    Handed(Source),
    /// Something of the source's type that nobody has looked into yet. Only in memory.
    Later(Source),
    /// It was never set. Moving it around is fine, relying on it isn't.
    Junk,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Value {
    One(Atom),
    Many(Rc<[Value]>),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Source(pub u32);

/// Where a value comes from that isn't known.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Way {
    Input(u32),
    /// Nobody knows, for example because it comes from the system. The number is only the how manieth it is on its path,
    /// and on another path that can be something else entirely. So the type (and its unit) belongs to the name.
    Unknown(u32, (u32, TypeId)),
    /// Which case, and which of its fields.
    Field(u32, u32),
    /// The element that begins so many bytes behind the first one.
    At(Term),
    Behind,
}

#[derive(Clone, Copy, Debug)]
pub struct About {
    /// The unit that has the type, and its number there.
    pub unit: u32,
    pub ty: TypeId,
    pub from: Option<Source>,
    pub way: Way,
    pub is_unknown: bool,
    /// The bytes of a text, which can't be just anything.
    pub in_text: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Piece {
    pub at: u64,
    pub size: u64,
    pub val: Atom,
}

impl Piece {
    pub fn end(&self) -> u64 {
        self.at.saturating_add(self.size)
    }
}

/// What stands wherever there's no piece.
#[derive(Clone, PartialEq, Debug)]
pub enum Rest {
    Unset,
    Zero,
    /// One after the other, as many as fit: the size of each, and whose elements.
    Every(u64, Source),
    Unknown,
    /// Nobody knows what it is, and from this place on, not even whether it was ever set. See `Unit::shows_unset`.
    Unclear(Term),
}

#[derive(Clone, Debug)]
pub struct Object {
    pub size: Term,
    pub align: u64,
    /// In order, and they don't overlap.
    pub pieces: Vec<Piece>,
    /// What may stand in here as well, some of its bytes somewhere from `at` on, although `pieces` says something else there or nothing: an earlier round of a loop
    /// has left it. See "What gets out of sight" in `NOTES.md`. Only what this path alone has needs that. Whoever wants to know what's in here asks
    /// `Memory::may_stand` for it.
    pub maybe: Vec<Piece>,
    pub rest: Rest,
    /// Who else can change it. Whatever this path has made belongs to it `Alone`, until it hands on the address.
    pub access: Access,
    origin: Origin,
    /// What stood in it at first. If others change it, something else of the same type stands there.
    seed: Option<Source>,
    /// How often others may have changed it.
    pub looks: u32,
    was_written: bool,
    /// The last thing written to a place that's only known as a term, for whoever looks there again. What it leads to is in `maybe` as well.
    recent: Option<(Term, u64, Vec<Piece>)>,
    /// Where its address came in, if nobody has checked that (`Unit::raw_addresses`), and whether the function itself has asked if it's null.
    came: Option<(Source, bool)>,
}

/// Where an object comes from. That says which ones can be the same.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Origin {
    /// This path has made it.
    Here,
    /// This one as well, by asking for room. So somebody may give it back.
    Asked,
    /// It was there before the function began.
    Before,
    /// So was this one, and it's a global or a start has made it: each in a room of its own.
    Kept,
    /// Its address came from somewhere later on, so it can be anything that others have the address of.
    Later,
}

/// An object's address as a number, for whoever calculates with it.
#[derive(Clone, Copy)]
pub struct Base {
    pub obj: Obj,
    align: u64,
    base: Term,
    var: u32,
}

#[derive(Clone, Default)]
pub struct Memory {
    /// What's gone only leaves what its address is a multiple of.
    objects: Rc<Vec<Result<Rc<Object>, u64>>>,
    pub facts: Rc<Facts>,
    opened: Rc<FxHashMap<Source, Rc<[Piece]>>>,
    /// Of those, the elements of lists, if they have something of their own that can change, and where they stand, if that's a number. Whatever is behind two of them
    /// whose places nobody can tell apart may be the same.
    elements: Rc<FxHashMap<Source, Vec<(Source, Option<u64>)>>>,
    /// The elements of lists of which a loop has changed some, and nobody can name them: what's behind those that nobody has looked into yet may not be what was there
    /// at the beginning.
    pub mixed_up: Rc<FxHashSet<Source>>,
    /// Which case something from outside is.
    pub picked: Rc<FxHashMap<Source, u32>>,
    /// How many things have come from outside so far. It gives them their names.
    pub unknowns: u32,
    /// So many had their names already when this path split. The step before that happens again, and gives them once more.
    pub named: u32,
    /// How often others may have changed what they hold. After that, whoever looks into it for the first time doesn't find what was there at the beginning.
    pub turns: u32,
    /// What somebody has found beside an input: where, in which turn, and what.
    beside: Rc<Vec<((Obj, Term, u32), Kind, Value)>>,
    /// Why nothing is proven on this path, although it goes on.
    pub doubt: Option<Text>,
}

#[derive(Clone, Debug)]
pub enum Choice {
    Is(Term),
    Pick(Source, u32),
}

impl Memory {
    /// Back to here, before a step that has split the path and will happen again.
    pub fn again(self, after: &Memory) -> Memory {
        Memory { named: after.unknowns, ..self }
    }

    /// For the tests, so it costs no work.
    fn mentions(&self, terms: &Terms, var: Term) -> bool {
        let numbers = self.objects.iter().flatten().flat_map(|one| one.pieces.iter().filter_map(|one| if let Atom::Num(bits) | Atom::Ptr(_, bits) = one.val { Some(bits) } else { None }).chain([one.size]));
        let all: Vec<Term> = numbers.chain(self.facts.all().iter().copied()).collect();
        let (Op::Var(var), (all, _)) = (terms.node(var).op, work::apart(u64::MAX, || work::quickly(u64::MAX, || terms.vars_of(&all)))) else { return false };
        all.is_some_and(|all| all.contains(&var))
    }
}

impl Object {
    pub fn new(size: Term, align: u64, rest: Rest) -> Self {
        Object { size, align, pieces: vec![], maybe: vec![], rest, access: Access::Alone, origin: Origin::Here, seed: None, looks: 0, was_written: false, recent: None, came: None }
    }

    /// Room that somebody has asked for.
    pub fn asked(size: Term, align: u64, rest: Rest) -> Self {
        Object { origin: Origin::Asked, ..Object::new(size, align, rest) }
    }

    /// Something at an address that nobody knows. It can be anything that others hold.
    pub fn elsewhere(size: Term) -> Self {
        Object { access: Access::Many, origin: Origin::Later, looks: 1, was_written: true, ..Object::new(size, 1, Rest::Unknown) }
    }

    /// Can both be the same thing? What only this path has the address of is nothing else. In an example, each input lies in a place of its own.
    pub fn may_be(&self, other: &Object, in_example: bool) -> bool {
        let is_known = match (self.origin, other.origin) {
            (Origin::Later, _) | (_, Origin::Later) => false,
            (Origin::Kept, Origin::Kept) => true,
            (Origin::Before | Origin::Kept, Origin::Before | Origin::Kept) => in_example,
            (Origin::Here | Origin::Asked, _) | (_, Origin::Here | Origin::Asked) => true,
        };
        !is_known && self.access != Access::Alone && other.access != Access::Alone
    }

    pub fn is_kept(&self) -> bool {
        self.origin == Origin::Kept
    }

    /// Nobody else has its address, and everything in it has a place that's known.
    pub fn is_settled(&self) -> bool {
        self.access == Access::Alone && self.recent.is_none() && self.maybe.is_empty()
    }

    /// Has only what's in it changed, and by this path itself?
    pub fn is_like(&self, old: &Object) -> bool {
        let has_same = old.recent.is_none() || self.recent == old.recent;
        has_same && (self.access, self.seed, &self.rest, self.size) == (old.access, old.seed, &old.rest, old.size)
    }

    /// Where it was last written, if nobody knows which place that is.
    pub fn last_place(&self) -> Option<Term> {
        Some(self.recent.as_ref()?.0)
    }

    /// Nobody has put anything in here, and nobody may have either: all that's in there came with it.
    pub fn is_as_it_came(&self) -> bool {
        !self.was_written && self.maybe.is_empty()
    }

    /// Somebody has put something in here.
    pub fn gets_written(&mut self) {
        (self.was_written, self.recent) = (true, None);
    }

    /// Something else stands there now, for sure, so what may have been there is really gone.
    fn is_set_anew(&mut self, from: u64, to: u64) {
        if self.maybe.iter().any(|one| one.at < to && from < one.end()) {
            let sides = |one: Piece| [(one.at, one.end().min(from)), (one.at.max(to), one.end())].into_iter().filter(|(low, high)| low < high).map(move |(low, high)| Piece { at: low, size: high - low, ..one });
            self.maybe = std::mem::take(&mut self.maybe).into_iter().flat_map(sides).collect();
        }
    }

    /// True if nobody knew that so far.
    pub fn may_have(&mut self, more: Piece) -> bool {
        let is_known = self.maybe.iter().any(|one| one.val == more.val && one.at <= more.at && more.end() <= one.end());
        if !is_known {
            self.maybe.push(more);
        }
        !is_known
    }

    /// The same for something that has come up in other places of this object before, a bit further on each time. That would go on until it comes to an end of the
    /// object, so it goes all the way at once.
    pub fn may_have_on(&mut self, more: Piece) -> bool {
        let ends = |all: &mut dyn Iterator<Item = &Piece>| all.filter(|one| one.val == more.val).map(|one| (one.at, one.end())).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)));
        let Some((low, high)) = ends(&mut self.maybe.iter()) else { return self.may_have(more) };
        let (from, to) = (if more.at < low { 0 } else { low }, if more.end() > high { u64::MAX } else { high });
        if !self.may_have(more) {
            return false;
        }
        self.maybe.retain(|one| one.val != more.val);
        self.may_have(Piece { at: from, size: to - from, ..more })
    }
}

impl Memory {
    pub fn add(&mut self, object: Object) -> Obj {
        Rc::make_mut(&mut self.objects).push(Ok(Rc::new(object)));
        Obj::own(self.objects.len() - 1)
    }

    pub fn free(&mut self, obj: Obj) {
        if !obj.is_global() {
            let one = &mut Rc::make_mut(&mut self.objects)[obj.at()];
            *one = Err(one.as_ref().map_or_else(|gone| *gone, |one| one.align));
        }
    }

    pub fn count(&self) -> usize {
        self.objects.len()
    }

    /// Those that this path has made itself, also if they're gone by now.
    pub fn all(&self) -> impl Iterator<Item = Obj> + use<> {
        (0..self.objects.len()).map(Obj::own)
    }

    /// Only for objects that this path made itself.
    pub fn change(&mut self, obj: Obj) -> Option<&mut Object> {
        if obj.is_global() { None } else { Rc::make_mut(&mut self.objects)[obj.at()].as_mut().ok().map(Rc::make_mut) }
    }

    pub fn peek(&self, obj: Obj) -> Option<&Rc<Object>> {
        if obj.is_global() { None } else { self.objects.get(obj.at())?.as_ref().ok() }
    }

    /// Everything that may stand in an object somewhere between these two places. That can be noted in five places, and this is the only one that asks for it, so
    /// nobody can leave one of them out: what stands there for sure (`pieces`), what may have been left there or went to a place that nobody knows (`maybe`, and that has
    /// what's in `recent` as well), the elements of a list that came from outside, as far as somebody has looked into them (`rest`), and what somebody has found in
    /// any of those that came from outside (`opened`).
    pub fn may_stand(&self, object: &Object, from: u64, to: u64) -> Vec<Piece> {
        let is_near = |one: &Piece| one.at < to && from < one.end();
        let mut found = self.noted_in(object, from, to);
        self.elements_in(object).into_iter().filter(is_near).for_each(|one| self.look_into(one, false, &mut found));
        found
    }

    /// Only what this path has put there itself.
    fn noted_in(&self, object: &Object, from: u64, to: u64) -> Vec<Piece> {
        let is_near = |one: &Piece| one.at < to && from < one.end();
        let mut found = vec![];
        object.pieces.iter().filter(|one| is_near(one)).for_each(|one| self.look_into(*one, true, &mut found));
        found.retain(is_near);
        object.maybe.iter().filter(|one| is_near(one)).for_each(|one| self.look_into(*one, false, &mut found));
        found
    }

    /// The same for the whole of it: everything that somebody can get who has its address.
    pub fn content(&self, object: &Object) -> Vec<Piece> {
        self.may_stand(object, 0, u64::MAX)
    }

    /// The same for a value that nobody has put anywhere.
    pub fn in_these(&self, pieces: &[Piece]) -> Vec<Piece> {
        let mut found = vec![];
        pieces.iter().for_each(|one| self.look_into(*one, true, &mut found));
        found
    }

    /// `is_there`: it begins where the piece does. Otherwise it's somewhere in there.
    fn look_into(&self, one: Piece, is_there: bool, found: &mut Vec<Piece>) {
        let Atom::Later(source) = one.val else { return found.push(one) };
        let Some(parts) = self.opened.get(&source) else { return found.push(one) };
        for part in parts.iter() {
            let part = if is_there { Piece { at: one.at + part.at, ..*part } } else { Piece { val: part.val, ..one } };
            self.look_into(part, is_there, found);
        }
    }

    /// The elements of a list that somebody has looked into, unless something else has taken their place.
    fn elements_in(&self, object: &Object) -> Vec<Piece> {
        let Rest::Every(stride, list) = object.rest else { return vec![] };
        let is_there = |one: &Piece| {
            let first = object.pieces.partition_point(|piece| piece.end() <= one.at);
            let over = object.pieces[first..].iter().take_while(|piece| piece.at < one.end());
            over.map(|piece| piece.end().min(one.end()) - piece.at.max(one.at)).sum::<u64>() < one.size
        };
        let elements = self.elements.get(&list).into_iter().flatten();
        elements.map(|&(one, place)| Piece { at: place.unwrap_or(0), size: if place.is_some() { stride } else { u64::MAX }, val: Atom::Later(one) }).filter(is_there).collect()
    }

    pub fn is_open(&self, source: Source) -> bool {
        self.opened.contains_key(&source)
    }

    /// What somebody has found who has looked into that.
    pub fn found_in(&self, source: Source) -> Option<&Rc<[Piece]>> {
        self.opened.get(&source)
    }

    /// The addresses from outside behind which something has been written. Or others have them by now, and by their type they don't.
    pub fn changed_behind(&self, is_own: impl Fn(Source) -> bool) -> Vec<Source> {
        let is_changed = |source: Source, one: &Piece| matches!(one.val, Atom::Ptr(obj, _) if self.peek(obj).is_none_or(|one| !one.is_as_it_came() || one.access == Access::Many && is_own(source)));
        let mut found: Vec<Source> = self.opened.iter().filter(|all| all.1.iter().any(|one| is_changed(*all.0, one))).map(|one| *one.0).collect();
        found.sort();
        found
    }

    pub fn doubt(&mut self, why: &str) {
        self.doubt.get_or_insert_with(|| why.into());
    }
}

/// How many bytes a value of this kind really has, without what fills it up.
pub fn bytes_of(kind: &Kind) -> u64 {
    if let Kind::Num(bits) = kind { (*bits as u64).div_ceil(8) } else { kind.size() }
}

/// In steps that fit into numbers.
fn steps(at: u64, end: u64) -> impl Iterator<Item = (u64, u64)> {
    let mut next = at;
    std::iter::from_fn(move || {
        let most = 1u64 << next.trailing_zeros().min(3);
        let size = [8, 4, 2, 1].into_iter().find(|one| *one <= most && *one <= end.wrapping_sub(next))?;
        let at = next;
        next = next.wrapping_add(size);
        Some((at, size))
    })
}

impl Machine<'_> {
    // --- where things come from

    pub fn source(&mut self, unit: u32, ty: TypeId, from: Option<Source>, way: Way) -> Source {
        work::spend(1);
        if let Some(&known) = self.known_sources.get(&(from, way)) {
            debug_assert!({ let was = self.about(known); (was.unit, was.ty) == (unit, ty) }, "{way:?} is known with another type");
            return known;
        }
        let above = from.map(|one| *self.about(one));
        let is_text = above.is_some_and(|one| one.in_text || matches!(self.eyes.here(one.unit).types()[one.ty.at()], Type::List { is_text: true, .. }));
        let is_unknown = matches!(way, Way::Unknown(..)) || above.is_some_and(|one| one.is_unknown);
        self.sources.push(About { unit, ty, from, way, is_unknown, in_text: is_text });
        let new = Source(self.sources.len() as u32 - 1);
        self.known_sources.insert((from, way), new);
        new
    }

    pub fn about(&self, one: Source) -> &About {
        &self.sources[one.0 as usize]
    }

    /// Something of this type that comes from outside.
    pub fn unknown(&mut self, memory: &mut Memory, unit: u32, ty: TypeId) -> Source {
        memory.unknowns += 1;
        self.source(unit, ty, None, Way::Unknown(memory.unknowns, (unit, ty)))
    }

    /// Any number at all, and no input can show which.
    pub fn anything(&mut self, memory: &mut Memory, width: u8) -> Term {
        self.anything_in(memory, width, Range::all(width))
    }

    pub fn anything_in(&mut self, memory: &mut Memory, width: u8, range: Range) -> Term {
        self.loose(memory, width, Some(range))
    }

    /// The next number that nobody knows. Paths that have split share the names from there on, so nothing that one of them has found out may get to another one:
    /// it would be about something else there.
    fn loose(&mut self, memory: &mut Memory, width: u8, range: Option<Range>) -> Term {
        memory.unknowns += 1;
        let key = (memory.unknowns, width, range.map(|one| (one.low, one.high)));
        if let Some(&known) = self.loose.get(&key) {
            debug_assert!(memory.unknowns <= memory.named || !memory.mentions(&self.terms, known), "something new is known already");
            return known;
        }
        let new = if let Some(range) = range { self.terms.var(width, range) } else { self.terms.never_set(width) };
        self.loose.insert(key, new);
        new
    }

    /// Something in memory of which nobody knows what it is, not even its type.
    fn any_bytes(&mut self, memory: &mut Memory, size: u64) -> Atom {
        let any = self.anything(memory, size as u8 * 8);
        self.untyped.insert(any, None);
        Atom::Num(any)
    }

    pub fn never_set(&mut self, memory: &mut Memory, width: u8) -> Term {
        self.loose(memory, width, None)
    }

    pub fn any_value(&mut self, memory: &mut Memory, kind: &Kind) -> Value {
        match kind {
            Kind::Nothing => Value::One(Atom::Junk),
            Kind::Num(bits) | Kind::Float(bits) => Value::One(Atom::Num(self.anything(memory, *bits))),
            Kind::Address => Value::One(Atom::Num(self.anything(memory, 64))),
            Kind::Many(all, _) => Value::Many(all.iter().map(|one| self.any_value(memory, &one.1)).collect()),
        }
    }

    /// A number that comes from there. While an example runs, it's known.
    fn leaf(&mut self, source: Source, part: u32, width: u8, range: Range) -> Term {
        let is_length = part > 0;
        let about = *self.about(source);
        let var = match self.leaves.get(&(source, part)) {
            Some(&var) => var,
            None => {
                let var = self.terms.var(width, range);
                self.leaves.insert((source, part), var);
                if is_length {
                    self.lengths.push(var);
                } else if about.in_text && width == 8 {
                    self.letters.push(var);
                }
                var
            }
        };
        let is_float = matches!(self.eyes.here(about.unit).types()[about.ty.at()], Type::Float { .. });
        let Some(example) = self.example.as_mut().filter(|_| !about.is_unknown) else { return var };
        let Op::Var(number) = self.terms.node(var).op else { return var };
        let first = if about.in_text && width == 8 { b'a' as u128 } else { range.low };
        let value = match (example.values.get(&number), example.guess) {
            (Some(&value), _) => value,
            // From the beginning, every other try only tries which cases there are: then a counter is at 1, as when it's just been made
            (None, Some(guess)) if !example.is_first || guess % 2 == 1 => {
                let kind = if is_length { Likely::Count } else if is_float { Likely::Decimal } else if about.in_text && width == 8 { Likely::Letter } else { Likely::Number };
                self.terms.likely(guess.wrapping_add(number as u64 * 0x9e37), kind, width, range)
            }
            _ => first,
        };
        example.used.insert((source, part), value);
        self.terms.number(value, width)
    }

    /// Looks into something that came from outside.
    pub fn open(&mut self, memory: &mut Memory, source: Source) -> Res<Rc<[Piece]>> {
        if let Some(known) = memory.opened.get(&source) {
            return Ok(known.clone());
        }
        let list = self.list_of(source);
        let same = if let Some((list, place)) = list { self.same_element(memory, list, place)? } else { None };
        let value = if let Some(same) = same {
            memory.opened[&same].clone()
        } else {
            let About { unit, ty, .. } = *self.about(source);
            let here = self.eyes.here(unit);
            let mut value = self.open_as(memory, source, unit, &here, ty)?;
            value.retain(|one| one.size > 0);
            value.sort_by_key(|one| one.at);
            if let Some((list, place)) = list {
                Rc::make_mut(&mut memory.elements).entry(list).or_default().push((source, self.terms.value(place).map(|one| one as u64)));
            }
            value.into()
        };
        Rc::make_mut(&mut memory.opened).insert(source, value.clone());
        Ok(value)
    }

    /// If this is an element of a list, and somebody can change what it alone leads to: the elements that it's one of, and its place.
    fn list_of(&self, source: Source) -> Option<(Source, Term)> {
        let About { way: Way::At(place), from: Some(list), .. } = *self.about(source) else { return None };
        let type_of = |one: Source| (self.eyes.here(self.about(one).unit), self.about(one).ty);
        let (here, ty) = type_of(list);
        let Type::List { item, .. } = here.types()[ty.at()] else { return None };
        if !has_own(&here, item) {
            return None;
        }
        // Whatever belongs to something that nobody can change, nobody can change either
        let mut one = list;
        while let Some(above) = self.about(one).from {
            let (here, ty) = type_of(above);
            match (self.about(one).way, &here.types()[ty.at()]) {
                (Way::Behind | Way::Unknown(..), Type::Address { access: Access::Fixed, .. } | Type::List { access: Access::Fixed, .. }) => return None,
                (Way::Behind | Way::Unknown(..), Type::Address { access: Access::Many | Access::Shared, .. } | Type::List { access: Access::Many | Access::Shared, .. }) => break,
                _ => one = above,
            }
        }
        Some((list, place))
    }

    /// Has somebody already looked into the element at this place, by another name for it? If nobody knows that, there's one path for each case. Otherwise whoever
    /// writes behind `list[k]` would leave what's behind `list[1]` as it was.
    fn same_element(&mut self, memory: &Memory, list: Source, place: Term) -> Res<Option<Source>> {
        let is_number = self.terms.value(place).is_some();
        for (other, there) in memory.elements.get(&list).cloned().unwrap_or_default() {
            work::spend(1);
            let Way::At(at) = self.about(other).way else { continue };
            if is_number && there.is_some() {
                continue; // or it would be the same source
            }
            let here = self.terms.equal(at, place);
            if let Some(is_here) = self.decided(memory, here) {
                if is_here {
                    return Ok(Some(other));
                }
                continue;
            }
            return self.either_way(here);
        }
        Ok(None)
    }

    /// Is it always so, or never? None: nobody knows.
    fn decided(&mut self, memory: &Memory, one: Term) -> Option<bool> {
        let not = self.terms.not(one);
        memory.facts.decide(&mut self.terms, one).or_else(|| if self.is_sure(memory, not) { Some(false) } else { self.is_sure(memory, one).then_some(true) })
    }

    /// One path where this is so, and one where it isn't.
    fn either_way<T>(&mut self, one: Term) -> Res<T> {
        if self.example.is_some() {
            return give_up("takes something from a place that isn't known");
        }
        Err(Stop::Fork(vec![Choice::Is(one), Choice::Is(self.terms.not(one))]))
    }

    fn open_as(&mut self, memory: &mut Memory, source: Source, unit: u32, here: &Here, ty: TypeId) -> Res<Vec<Piece>> {
        let whole = |size: u64, val: Atom| Ok(vec![Piece { at: 0, size, val }]);
        match &here.types()[ty.at()] {
            Type::Num { bits, only, signed, .. } => {
                let width = Kind::Num(*bits).size() as u8 * 8;
                let ranges = only.as_deref().unwrap_or(&[]);
                if only.is_some() && ranges.is_empty() {
                    return Err(Stop::Over);
                }
                let range = match (ranges.iter().map(|one| one.0).min(), ranges.iter().map(|one| one.1).max()) {
                    (Some(low), Some(high)) if *signed => Range::from_to_s(low, high, width),
                    // With 128 bits, the last number of all doesn't fit in there: `i128::MAX` stands for it
                    (Some(low), Some(high)) => Range::from_to(low as u128, if high == i128::MAX { mask(width) } else { high as u128 }, width),
                    _ if *bits < width => Range::from_to(0, mask(*bits), width),
                    _ => Range::all(width),
                };
                let var = self.leaf(source, 0, width, range);
                if ranges.len() > 1 {
                    let fits = self.fits(var, ranges, *signed);
                    self.know(memory, fits)?;
                }
                whole(width as u64 / 8, Atom::Num(var))
            }
            Type::Float { bits } => {
                let var = self.leaf(source, 0, *bits, Range::all(*bits));
                whole(*bits as u64 / 8, Atom::Num(var))
            }
            // It only lies somewhere, and nobody relies on it
            Type::Address { .. } if here.raw_addresses() && !matches!(self.about(source).way, Way::Input(_)) => {
                let any = self.anything(memory, 64);
                whole(8, Atom::Num(any))
            }
            Type::Address { to, may_be_null, access } => {
                if *may_be_null && self.pick(memory, source, 2, 0)? == 0 {
                    let null = self.terms.number(0, 64);
                    return whole(8, Atom::Num(null));
                }
                if *access != Access::Alone && let Some(same) = self.same_as(memory, source) {
                    return Ok(same);
                }
                let inner = self.source(unit, *to, Some(source), Way::Behind);
                let inner = self.found_now(memory, inner, *access);
                let size = here.size_of(*to);
                let size_term = self.terms.number(size as u128, 64);
                let mut object = Object::new(size_term, align_of(here, *to), Rest::Unset);
                (object.access, object.origin, object.seed) = (*access, self.origin_of(source), Some(inner));
                object.came = here.raw_addresses().then_some((source, false));
                if size > 0 {
                    object.pieces.push(Piece { at: 0, size, val: Atom::Later(inner) });
                }
                let zero = self.terms.number(0, 64);
                whole(8, Atom::Ptr(memory.add(object), zero))
            }
            Type::List { address_at, count_at, room_at, item, access, .. } => {
                let stride = here.size_of(*item);
                let most = (i64::MAX as u64).checked_div(stride).unwrap_or(u64::MAX) as u128;
                let count = self.leaf(source, 1, 64, Range::from_to(0, most, 64));
                let mut value = vec![Piece { at: *count_at, size: 8, val: Atom::Num(count) }];
                let mut room = count;
                if let Some(at) = room_at {
                    if stride > 0 && self.example.is_none() {
                        room = self.leaf(source, 2, 64, Range::from_to(0, most, 64));
                        // it's never longer than its room
                        let fits = self.terms.at_most(count, room, false);
                        self.know(memory, fits)?;
                    }
                    let shown = if stride == 0 { self.terms.number(0, 64) } else { room };
                    value.push(Piece { at: *at, size: 8, val: Atom::Num(shown) });
                }
                let stride_term = self.terms.number(stride as u128, 64);
                let bytes = self.terms.make(Op::Mul, 64, &[room, stride_term]);
                let elements = self.source(unit, ty, Some(source), Way::Behind);
                let elements = self.found_now(memory, elements, *access);
                let mut object = Object::new(bytes, align_of(here, *item), if stride == 0 { Rest::Unset } else { Rest::Every(stride, elements) });
                (object.access, object.origin, object.seed) = (*access, self.origin_of(source), Some(elements));
                let zero = self.terms.number(0, 64);
                value.push(Piece { at: *address_at, size: 8, val: Atom::Ptr(memory.add(object), zero) });
                Ok(value)
            }
            Type::Array { item, count } => {
                if *count > MOST_PIECES {
                    return give_up("has a very big array");
                }
                let stride = here.size_of(*item);
                Ok((0..*count).map(|at| {
                    let place = self.terms.number((at * stride) as u128, 64);
                    Piece { at: at * stride, size: stride, val: Atom::Later(self.source(unit, *item, Some(source), Way::At(place))) }
                }).collect())
            }
            Type::Struct { fields, .. } => Ok(self.open_fields(source, unit, here, fields, 0)),
            Type::Choice { tag_at, tag_bits, cases, .. } => self.open_choice(memory, source, unit, here, (*tag_at, *tag_bits), cases),
            Type::Code => whole(8, Atom::Handed(source)),
            Type::Unknown { size, .. } => {
                if size / 8 > MOST_PIECES {
                    return give_up("has a value that's very big");
                }
                Ok(steps(0, *size).map(|(at, size)| Piece { at, size, val: self.any_bytes(memory, size) }).collect())
            }
        }
    }

    /// In some examples, an address is the same as an earlier one.
    fn same_as(&mut self, memory: &Memory, source: Source) -> Option<Vec<Piece>> {
        let About { unit, ty, is_unknown, .. } = *self.about(source);
        self.example.as_ref().filter(|one| one.is_same && !is_unknown)?;
        let is_like = |one: &Source| matches!(self.about(*one), About { unit: a, ty: b, is_unknown: false, .. } if (*a, *b) == (unit, ty));
        let first = memory.opened.keys().copied().filter(is_like).min()?;
        self.example.as_mut()?.same.insert(source, first);
        Some(memory.opened[&first].to_vec())
    }

    fn open_fields(&mut self, source: Source, unit: u32, here: &Here, fields: &[Field], case: u32) -> Vec<Piece> {
        let mut found = vec![];
        for (at, field) in fields.iter().enumerate() {
            let child = self.source(unit, field.ty, Some(source), Way::Field(case, at as u32));
            found.push(Piece { at: field.at, size: here.size_of(field.ty), val: Atom::Later(child) });
        }
        found
    }

    /// An address or a function that somebody handed over is asked about as a number. So it matters now whether it's null: 0, or nothing.
    pub fn null(&mut self, memory: &mut Memory, one: Atom) -> Res<Option<Term>> {
        let (source, at) = match one {
            Atom::Handed(source) if self.eyes.here(self.about(source).unit).raw_addresses() => (source, self.terms.number(0, 64)),
            Atom::Ptr(obj, at) if let Some((source, _)) = memory.peek(obj).and_then(|one| one.came) => (source, at),
            Atom::Num(_) | Atom::Ptr(..) | Atom::Code(_) | Atom::Handed(_) | Atom::Later(_) | Atom::Junk => return Ok(None),
        };
        Ok((self.pick(memory, source, 2, 0)? == 0).then_some(at))
    }

    /// Whoever asks itself whether it's null has to do the right thing then.
    pub fn asks(&mut self, memory: &mut Memory, a: Atom, b: Atom) {
        for (one, other) in [(a, b), (b, a)] {
            if let (Atom::Ptr(obj, _), Atom::Num(other)) = (one, other)
                && self.terms.value(other) == Some(0)
                && memory.peek(obj).is_some_and(|one| matches!(one.came, Some((_, false))))
                && let Some(Object { came: Some((_, is_asked)), .. }) = memory.change(obj)
            {
                *is_asked = true;
            }
        }
    }

    /// Is that a number, or an address just as this function got it, with nothing gone behind it?
    pub fn is_as_handed(&self, memory: &Memory, one: Atom, is_address: bool) -> bool {
        match one {
            Atom::Num(one) => self.terms.is_set(one) && !is_address,
            Atom::Ptr(obj, _) => memory.peek(obj).is_some_and(|one| one.came.is_some() && !one.pieces.iter().any(|one| self.is_junk(one))),
            Atom::Code(_) | Atom::Handed(_) | Atom::Later(_) => true,
            Atom::Junk => false,
        }
    }

    /// Somebody calls it, so it isn't null, unless this path has just found out that it is.
    pub fn is_called(&mut self, memory: &mut Memory, source: Source) -> Res<()> {
        if self.eyes.here(self.about(source).unit).raw_addresses() && self.is_null(memory, source) {
            return Err(Stop::Undefined("calls null".into()));
        }
        Ok(())
    }

    /// Has this path found out that it's null? If nobody has asked so far, it isn't.
    fn is_null(&self, memory: &mut Memory, source: Source) -> bool {
        *Rc::make_mut(&mut memory.picked).entry(source).or_insert(1) == 0
    }

    /// Which one of several is it, on this path?
    fn pick(&mut self, memory: &mut Memory, source: Source, many: u32, first: u32) -> Res<u32> {
        let is_unknown = self.about(source).is_unknown;
        let picked = match (memory.picked.get(&source), &self.example) {
            (Some(&one), _) => one,
            (None, Some(example)) if !is_unknown => example.picked.get(&source).copied().unwrap_or(example.guess.map_or(first, |guess| {
                // The simplest one more often, or a list of lists would never end
                if guess.wrapping_add(source.0 as u64).is_multiple_of(3) { first } else { ((guess >> 7).wrapping_add(source.0 as u64) % many as u64) as u32 }
            })),
            _ => return Err(Stop::Fork((0..many).map(|one| Choice::Pick(source, one)).collect())),
        };
        if let Some(example) = self.example.as_mut().filter(|_| !is_unknown) {
            example.used_picks.insert(source, picked);
        }
        Rc::make_mut(&mut memory.picked).insert(source, picked);
        Ok(picked)
    }

    fn open_choice(&mut self, memory: &mut Memory, source: Source, unit: u32, here: &Here, (tag_at, tag_bits): (u64, u8), cases: &[Case]) -> Res<Vec<Piece>> {
        if cases.is_empty() {
            return Err(Stop::Over);
        }
        let size_in = |one: &Case| one.fields.iter().map(|one| here.size_of(one.ty)).sum::<u64>();
        let tags: Vec<Option<u128>> = cases.iter().map(|one| one.tag).collect();
        if cases.iter().all(|one| size_in(one) == 0 && one.tag.is_some()) {
            // Only a number, so there's no need to go through one after the other
            let mut tags: Vec<u128> = tags.into_iter().flatten().collect();
            tags.sort_unstable();
            let var = self.leaf(source, 0, tag_bits, Range::from_to(tags[0], tags[tags.len() - 1], tag_bits));
            let ranges: Vec<(i128, i128)> = tags.iter().map(|one| (*one as i128, *one as i128)).collect();
            let fits = self.fits(var, &ranges, false);
            self.know(memory, fits)?;
            return Ok(vec![Piece { at: tag_at, size: tag_bits as u64 / 8, val: Atom::Num(var) }]);
        }
        let simplest = (0..cases.len()).min_by_key(|at| size_in(&cases[*at])).unwrap_or(0) as u32;
        let picked = self.pick(memory, source, cases.len() as u32, simplest)?;
        let mut value = self.open_fields(source, unit, here, &cases[picked as usize].fields, picked);
        let tag_size = tag_bits as u64 / 8;
        if let Some(tag) = tags[picked as usize] {
            let tag = self.terms.number(tag, tag_bits);
            value.retain(|one| one.at + one.size <= tag_at || one.at >= tag_at + tag_size);
            value.push(Piece { at: tag_at, size: tag_size, val: Atom::Num(tag) });
            return Ok(value);
        }
        // What stands there belongs to this case, so it's none of the numbers that mean another one
        let mut inside = vec![];
        for piece in value.clone() {
            self.cut(memory, piece, tag_at, tag_at + tag_size, &mut inside)?;
        }
        if let Atom::Num(there) = self.atom(memory, inside, tag_size)? {
            for tag in tags.into_iter().flatten() {
                let is_other = self.terms.is(there, tag);
                let is_none = self.terms.not(is_other);
                self.know(memory, is_none)?;
            }
        }
        Ok(value)
    }

    // --- what's true

    /// Is the number in one of these ranges?
    pub fn fits(&mut self, one: Term, ranges: &[(i128, i128)], signed: bool) -> Term {
        let width = self.terms.width(one);
        let all = Range::all(width);
        let mut fits = self.terms.no();
        for &(low, high) in ranges {
            let (least, most) = if signed { (all.low_s, all.high_s) } else { (0, i128::try_from(all.high).unwrap_or(i128::MAX)) };
            if high < least || low > most || low > high {
                continue;
            }
            let mut is_in = self.terms.yes();
            if low > least {
                let low = self.terms.number(low as u128, width);
                is_in = self.terms.at_most(low, one, signed);
            }
            // without a sign, 128 bits go further than any line can say
            if high < most || !signed && all.high > i128::MAX as u128 && high < i128::MAX {
                let high = self.terms.number(high as u128, width);
                let is_below = self.terms.at_most(one, high, signed);
                is_in = self.terms.and(is_in, is_below);
            }
            fits = self.terms.or(fits, is_in);
        }
        fits
    }

    /// This is so. If it can't be, the path ends.
    pub fn know(&mut self, memory: &mut Memory, one: Term) -> Res<()> {
        work::spend(1 + memory.facts.size() / 16);
        if self.terms.value(one) == Some(1) || Rc::make_mut(&mut memory.facts).add(&mut self.terms, one) { Ok(()) } else { Err(Stop::Impossible) }
    }

    /// Can what's known about this path be true at all? Whoever finds out that something can't be has either found that out, or got something wrong.
    pub fn is_possible(&mut self, memory: &Memory) -> bool {
        let yes = self.terms.yes();
        matches!(memory.facts.can_be(&mut self.terms, yes, false), Found::Yes(_))
    }

    /// Is it so? If it can be both, the path splits.
    pub fn ask(&mut self, memory: &Memory, one: Term) -> Res<bool> {
        if !self.terms.is_set(one) {
            return give_up(NEVER_SET);
        }
        match memory.facts.decide(&mut self.terms, one) {
            Some(said) => Ok(said),
            None => Err(Stop::Fork(vec![Choice::Is(one), Choice::Is(self.terms.not(one))])),
        }
    }

    /// It has to be so, or the program isn't allowed to do what it does. Then nobody can say anything about it.
    pub fn need(&mut self, memory: &mut Memory, one: Term, why: &str) -> Res<()> {
        if !self.terms.is_set(one) {
            return give_up(NEVER_SET);
        }
        match memory.facts.decide(&mut self.terms, one) {
            Some(true) => return Ok(()),
            Some(false) => return Err(Stop::Undefined(why.into())),
            None => {}
        }
        let not = self.terms.not(one);
        match self.can_be(memory, not) {
            Found::No => {}
            // In an example, all inputs are known. So this depends on something else, and nobody has shown that it can be
            Found::Yes(_) if memory.doubt.is_none() && self.example.is_none() => {
                self.undefined.push((memory.clone(), not, why.into()));
                memory.doubt(why);
            }
            // any other: ends as unsure
            _ => memory.doubt(why),
        }
        self.know(memory, one)
    }

    pub fn can_be(&mut self, memory: &Memory, one: Term) -> Found {
        memory.facts.can_be(&mut self.terms, one, false)
    }

    /// The same, but if it can be, then with values that make a good example: short lists, plain letters, and elements with their real places.
    /// The second answer is whether that worked.
    pub fn good_example(&mut self, memory: &Memory, one: Term) -> (Found, bool) {
        let mut found = self.can_be(memory, one);
        let Found::Yes(values) = &found else { return (found, true) };
        let has_more = |all: &[Term], than: u128| all.iter().any(|term| matches!(self.terms.node(*term).op, Op::Var(var) if values.get(&var).is_some_and(|one| *one > than)));
        let mut is_good = !has_more(&self.lengths, 16) && !has_more(&self.letters, 127);
        for most in [16, 300] {
            if is_good {
                break;
            }
            let mut all = one;
            for (terms, most) in [(self.lengths.clone(), most), (self.letters.clone(), 127)] {
                for term in terms {
                    let most = self.terms.number(most, self.terms.width(term));
                    let is_short = self.terms.at_most(term, most, false);
                    all = self.terms.and(all, is_short);
                }
            }
            if let better @ Found::Yes(_) = self.can_be(memory, all) {
                (found, is_good) = (better, true);
            }
        }
        let Found::Yes(mut values) = found else { unreachable!() };
        let mut leaves: Vec<((Source, u32), Term)> = self.leaves.iter().map(|(key, var)| (*key, *var)).collect();
        work::spend(4 * leaves.len());
        leaves.sort_by_key(|one| one.0);
        let mut known = FxHashMap::default();
        leaves.sort_by_key(|one| self.is_another(one.0.0)); // what was really there counts more
        for ((source, part), var) in leaves {
            let node = *self.terms.node(var);
            let Op::Var(number) = node.op else { continue };
            let Some(&value) = values.get(&number) else { continue };
            let real = self.at_its_place(source, &values, &mut known);
            if real != source {
                let var = *self.leaves.entry((real, part)).or_insert_with(|| self.terms.var(node.width, Range::all(node.width)));
                if let Op::Var(number) = self.terms.node(var).op
                    && !(self.is_another(source) && values.contains_key(&number))
                {
                    values.insert(number, value);
                }
            }
        }
        (Found::Yes(values), is_good)
    }

    /// The same source, with numbers for the places that depend on something.
    pub fn at_its_place(&mut self, source: Source, values: &FxHashMap<u32, u128>, known: &mut FxHashMap<Term, u128>) -> Source {
        work::spend(1);
        if work::is_out() {
            return source;
        }
        if let Some(&first) = self.instead_of.get(&source) {
            return self.at_its_place(first, values, known);
        }
        let About { unit, ty, from, way, .. } = *self.about(source);
        let Some(above) = from else { return source };
        let above = self.at_its_place(above, values, known);
        let way = match way {
            Way::At(place) => Way::At({
                let place = self.terms.evaluate(place, &|var| values.get(&var).copied().unwrap_or(0), known);
                self.terms.number(place, 64)
            }),
            other @ (Way::Input(_) | Way::Unknown(..) | Way::Field(..) | Way::Behind) => other,
        };
        self.source(unit, ty, Some(above), way)
    }

    /// Is it something that others may have put there?
    fn is_another(&self, mut one: Source) -> bool {
        loop {
            if self.instead_of.contains_key(&one) {
                return true;
            }
            let Some(above) = self.about(one).from else { return false };
            one = above;
        }
    }

    /// Which cases the inputs have to be, for these values.
    pub fn good_picks(&mut self, memory: &Memory, values: &FxHashMap<u32, u128>) -> FxHashMap<Source, u32> {
        let mut found = (*memory.picked).clone();
        let (mut all, mut known) = (memory.picked.iter().map(|one| (*one.0, *one.1)).collect::<Vec<_>>(), FxHashMap::default());
        all.sort_unstable();
        for (source, case) in all {
            let real = self.at_its_place(source, values, &mut known);
            found.entry(real).or_insert(case);
        }
        found
    }

    // --- objects

    pub fn object<'m>(&'m self, memory: &'m Memory, obj: Obj) -> Res<&'m Object> {
        if obj.is_global() {
            return Ok(&self.globals[obj.at()]);
        }
        match memory.objects[obj.at()].as_deref() {
            Ok(object) => Ok(object),
            Err(_) => Err(Stop::Undefined("uses memory that's already gone".into())),
        }
    }

    /// The memory before anything has happened. Only a run from the beginning has globals in there, and it only knows which ones once it has been at them.
    pub fn new_memory(&mut self) -> Memory {
        let mut memory = Memory::default();
        self.needing.retain(|one, _| one.is_global());
        let is_first = self.example.as_ref().is_some_and(|one| one.is_first);
        if is_first || !self.eyes.unwritten.is_empty() {
            let all = if is_first { self.firsts.clone() } else { self.eyes.unwritten.clone() };
            for &one in &all {
                let object = self.global_object(one);
                let obj = memory.add(Object { rest: if self.eyes.is_outer(one) { Rest::Unknown } else { Rest::Zero }, ..object });
                self.by_global.insert((one, None), obj);
                self.may_need(one, obj);
            }
            for (obj, &one) in all.iter().enumerate() {
                let pieces = self.pieces_of(one);
                let object = memory.change(Obj::own(obj)).unwrap();
                object.pieces = pieces;
                if !is_first {
                    object.access = Access::Many; // whatever nobody looks into may write there
                }
            }
        }
        for one in if is_first { vec![] } else { self.staying.clone() } {
            let object = Object { access: Access::Many, origin: Origin::Kept, ..self.global_object(one) };
            let obj = memory.add(object);
            self.by_global.insert((one, None), obj);
            self.may_need(one, obj);
        }
        memory
    }

    /// As much room as it has, with nothing in it that anybody knows.
    fn global_object(&mut self, one: Glob) -> Object {
        let global = self.eyes.global(one);
        let Global { size, align, .. } = &*global;
        let size = match size {
            0 if self.eyes.is_outer(one) => self.terms.var(64, Range::from_to(0, i64::MAX as u128, 64)),
            _ => self.terms.number(*size as u128, 64),
        };
        Object::new(size, (*align).max(1), Rest::Unknown)
    }

    fn may_need(&mut self, one: Glob, obj: Obj) {
        if self.eyes.is_outer(one) && let Some(known) = self.eyes.view.outside(self.eyes.global(one).name()) {
            self.needing.insert(obj, known.needs);
        }
    }

    /// Something that lies in memory as long as the program runs. If it can change, nobody knows what's in it.
    pub fn global(&mut self, one: Glob) -> Atom {
        let zero = self.terms.number(0, 64);
        let naming = self.naming;
        if self.staying.contains(&one) {
            self.hands_out(one);
        }
        if let Some(&obj) = self.by_global.get(&(one, naming)) {
            return Atom::Ptr(obj, zero);
        }
        let content = self.eyes.global(one);
        if naming.is_some() {
            // Whoever names a table with functions in it answers for them, just as if it had named them itself
            self.naming = None;
            let Atom::Ptr(first, _) = self.global(one) else { return Atom::Junk };
            self.naming = naming;
            if !content.is_constant || !self.eyes.leads_to_limits(one) {
                self.by_global.insert((one, naming), first);
                return Atom::Ptr(first, zero);
            }
            self.same.insert(Obj::global(self.globals.len()), first);
        }
        let is_constant = content.is_constant;
        if !is_constant && self.example.as_ref().is_some_and(|one| one.is_first) {
            self.missing = Some(one).filter(|one| !self.eyes.is_set_up(*one));
            return Atom::Junk;
        }
        let mut object = self.global_object(one);
        if is_constant {
            object.rest = Rest::Zero;
        }
        (object.access, object.origin) = (if is_constant { Access::Fixed } else { Access::Shared }, if self.eyes.is_kept(one) { Origin::Kept } else { Origin::Before });
        let obj = Obj::global(self.globals.len());
        self.globals.push(object);
        self.may_need(one, obj);
        self.by_global.insert((one, naming), obj); // one may lead to another and back
        if is_constant {
            self.globals[obj.at()].pieces = self.pieces_of(one);
        } else {
            self.hands_out(one);
        }
        Atom::Ptr(obj, zero)
    }

    /// Whoever takes a function out of it, nobody sees that. But none has room in a small number.
    fn hands_out(&mut self, one: Glob) {
        let global = self.eyes.global(one);
        let is_small = self.eyes.view.numbers_stay_numbers() && !global.may_get_code && (1..8).contains(&global.size);
        if !is_small && !self.checks.away.contains(&Target::Glob(one)) {
            self.checks.away.push(Target::Glob(one));
        }
    }

    /// The same address, no matter who has named it.
    pub fn first_of(&self, one: Atom) -> Atom {
        match one {
            Atom::Ptr(obj, at) if obj.is_global() => Atom::Ptr(self.same.get(&obj).copied().unwrap_or(obj), at),
            Atom::Num(_) | Atom::Ptr(..) | Atom::Code(_) | Atom::Handed(_) | Atom::Later(_) | Atom::Junk => one,
        }
    }

    /// What it begins with.
    pub fn pieces_of(&mut self, one: Glob) -> Vec<Piece> {
        let mut pieces = vec![];
        for (at, from, kind) in &self.eyes.global(one).parts {
            let val = match self.constant(one.0, from) {
                Value::One(val) => val,
                Value::Many(_) => Atom::Junk,
            };
            // A function that can't be told from what's in there any more. The next try finds the same object, so this has to outlast one
            if val == Atom::Junk && matches!(from, Val::Sym(..) | Val::Many(_)) && !self.checks.away.contains(&Target::Glob(one)) {
                self.checks.away.push(Target::Glob(one));
            }
            pieces.push(Piece { at: *at, size: bytes_of(kind), val });
        }
        pieces.sort_by_key(|one| one.at);
        pieces
    }

    /// A value that needs no register.
    pub fn constant(&mut self, unit: u32, val: &Val) -> Value {
        Value::One(match val {
            Val::Num(value, bits) => Atom::Num(self.terms.number(*value, *bits)),
            Val::Float(value, bits) => Atom::Num(self.terms.number(*value as u128, *bits)),
            Val::Sym(name, far) => {
                let mut target = self.eyes.target(unit, *name);
                if matches!(target, Target::Glob(one) if self.eyes.is_outer(one))
                    && let Some(found) = self.eyes.fetch(&self.eyes.here(unit).name(*name).clone())
                {
                    target = found;
                }
                let atom = match target {
                    Target::Glob(one) => self.global(one),
                    Target::Fun(_) | Target::Outside => {
                        let name = self.eyes.here(unit).name(*name).clone();
                        Atom::Code(self.code(target, name))
                    }
                };
                match atom {
                    Atom::Ptr(obj, at) => Atom::Ptr(obj, self.terms.plus_number(at, *far as u128)),
                    other if *far == 0 => other,
                    // any other: everything that it leads to is lost, and nobody can work with it
                    other => {
                        self.lose(&Memory::default(), &[Piece { at: 0, size: 8, val: other }]);
                        Atom::Junk
                    }
                }
            }
            Val::Many(all) => return Value::Many(all.iter().map(|one| self.constant(unit, one)).collect()),
            Val::Undefined(kind) => return junk(kind),
            Val::Reg(_) | Val::Unknown(..) => Atom::Junk,
        })
    }

    // --- reading

    /// All of `size` bytes from here on have to belong to the object.
    pub fn within(&mut self, memory: &mut Memory, obj: Obj, at: Term, size: u64) -> Res<()> {
        const WHY: &str = "may go past the end of something";
        let end = self.object(memory, obj)?.size;
        if let (Some(at), Some(end)) = (self.terms.value(at), self.terms.value(end)) {
            return if at.checked_add(size as u128).is_some_and(|one| one <= end) { Ok(()) } else { Err(Stop::Undefined("goes past the end of something".into())) };
        }
        // One of n elements, or a part of it: then it's enough that its number is below n
        let by = self.terms.scale(end).max(self.terms.scale(at));
        let node = *self.terms.node(at);
        let more = if node.op == Op::Add && by > 1 { self.terms.value(node.args[1]) } else { None }.map_or(0, |one| one % by);
        let start = self.terms.plus_number(at, more.wrapping_neg());
        if more + size as u128 <= by
            && let (Some(number), Some(count)) = (memory.facts.divided(&mut self.terms, start, by), self.terms.divided(end, by))
        {
            let fits = self.terms.less(number, count, false);
            return self.need(memory, fits, WHY);
        }
        let size = self.terms.number(size as u128, 64);
        self.has_room(memory, at, size, end)
    }

    /// The room that begins at this address, for whoever gives it back.
    pub fn given_back(&mut self, memory: &mut Memory, at: Atom) -> Res<Option<Obj>> {
        const WHY: &str = "gives back something that isn't the beginning of a room";
        let nothing = self.terms.number(0, 64);
        let Some((obj, start)) = self.place(memory, at, nothing, false)? else { return Ok(None) };
        let is_start = self.terms.is(start, 0);
        let origin = self.object(memory, obj)?.origin;
        match origin {
            Origin::Asked => self.need(memory, is_start, WHY)?,
            Origin::Here | Origin::Kept => return Err(Stop::Undefined(WHY.into())),
            _ if obj.is_global() => return Err(Stop::Undefined(WHY.into())),
            // It was there before, and nobody knows whether this is its beginning
            _ if !self.is_sure(memory, is_start) => memory.doubt(WHY),
            Origin::Before | Origin::Later => {}
        }
        Ok(Some(obj))
    }

    /// The same content in as much room as this. What's behind the old end or the new one was never set.
    pub fn resized(&mut self, memory: &mut Memory, old: Obj, size: Term) -> Res<Obj> {
        let mut object = self.object(memory, old)?.clone();
        let (is_more, is_less) = (self.terms.at_most(object.size, size, false), self.terms.at_most(size, object.size, false));
        if object.rest != Rest::Unset && !self.is_sure(memory, is_less) {
            if let Some(known) = self.terms.value(object.size).filter(|known| object.rest == Rest::Zero && *known <= MOST_PIECES as u128) {
                object.pieces = self.read(memory, old, 0, known as u64)?;
            }
            object.maybe.extend(memory.elements_in(&object));
            object.rest = if self.shows_unset { Rest::Unclear(self.set_to(&object)) } else { Rest::Unknown };
        }
        if !self.is_sure(memory, is_more) {
            self.cut_off(memory, &mut object, size)?;
            object.recent = None;
        }
        (object.size, object.origin) = (size, Origin::Asked);
        let new = memory.add(object);
        memory.free(old);
        Ok(new)
    }

    /// Only what lies before this place stays. What may lie behind it can be anything then, see also `Unit::shows_unset`.
    fn cut_off(&mut self, memory: &mut Memory, object: &mut Object, end: Term) -> Res<()> {
        let ends_at = |one: &Piece| one.at + one.size;
        // If one of them may lie behind it, then the next ones as well
        let sure = object.pieces.partition_point(|one| {
            let last = self.terms.number(ends_at(one) as u128, 64);
            let is_in = self.terms.at_most(last, end, false);
            self.is_sure(memory, is_in)
        });
        let range = memory.facts.range(&mut self.terms, end);
        for one in object.pieces.split_off(sure) {
            let least = (range.low.min(ends_at(&one) as u128) as u64).max(one.at);
            let mut parts = vec![];
            self.cut(memory, one, one.at, least, &mut parts)?;
            object.pieces.extend(parts.into_iter().map(|part| Piece { at: one.at + part.at, ..part }));
            if range.low == range.high {
                continue;
            }
            // It's still there if the end lies behind it
            object.maybe.extend(Some(Piece { at: least, size: ends_at(&one) - least, ..one }).filter(|one| self.leads_on(one.val)));
            if one.size / 8 > MOST_PIECES {
                return give_up("moves a lot of memory at once");
            }
            for (at, size) in steps(least, ends_at(&one)) {
                let val = if self.shows_unset { Atom::Num(self.never_set(memory, size as u8 * 8)) } else { self.any_bytes(memory, size) };
                object.pieces.push(Piece { at, size, val });
            }
        }
        Ok(())
    }

    /// `at + size <= end`, without wrapping.
    pub fn has_room(&mut self, memory: &mut Memory, at: Term, size: Term, end: Term) -> Res<()> {
        const WHY: &str = "may go past the end of something";
        let last = self.terms.make(Op::Sub, 64, &[end, size]);
        let (has_room, fits) = (self.terms.at_most(size, end, false), self.terms.at_most(at, last, false));
        self.need(memory, has_room, WHY)?;
        self.need(memory, fits, WHY)
    }

    /// A name without a body here is taken for a function. If somebody looks into it, it may be something else that the library has.
    fn found_outside(&mut self, at: Atom) -> Atom {
        let Atom::Code(code) = at else { return at };
        let Code { target: Target::Outside, name, .. } = &self.codes[code as usize] else { return at };
        let Some(Target::Glob(one)) = self.eyes.fetch(&name.clone()) else { return at };
        self.global(one)
    }

    /// An address as an object and a place in it, for whoever wants to look at so many bytes. None: nobody knows where that is, and it's only good for more
    /// numbers that nobody knows.
    pub fn place(&mut self, memory: &mut Memory, at: Atom, size: Term, null_crashes: bool) -> Res<Option<(Obj, Term)>> {
        let one = match self.found_outside(at) {
            // Otherwise the path would split into all places that it may be, and any of them could look like a mistake
            Atom::Ptr(_, at) if !self.terms.is_set(at) => return give_up(NEVER_SET),
            Atom::Ptr(obj, at) => {
                let Some((end, (source, is_asked))) = memory.peek(obj).and_then(|one| Some((one.size, one.came?))) else { return Ok(Some((obj, at))) };
                if self.is_null(memory, source) {
                    // If only some other function has asked, this one relies on it
                    return Err(if is_asked { Stop::Undefined("follows an address that leads nowhere".into()) } else { Stop::Over });
                }
                // It may be one of many, and then something lies beside it
                let nothing = self.terms.number(0, 64);
                let last = self.terms.make(Op::Sub, 64, &[end, size]);
                let (has_room, fits) = (self.terms.at_most(size, end, false), self.terms.at_most(at, last, false));
                let is_in = self.terms.and(has_room, fits);
                if self.is_sure(memory, is_in) {
                    return Ok(Some((obj, at)));
                }
                const WHY: &str = "looks beside what an address leads to, and nobody knows what lies there";
                memory.doubt(WHY);
                // An example goes on as if that were something else. But that can't be if it's also about the thing itself
                let far = self.terms.make(Op::Sub, 64, &[nothing, size]);
                let (is_behind, is_before_all) = (self.terms.at_most(end, at, false), self.terms.at_most(at, far, false));
                let is_beside = self.terms.and(is_behind, is_before_all);
                return if self.example.is_some() && self.terms.value(is_beside) != Some(1) { give_up(WHY) } else { Ok(None) };
            }
            Atom::Num(one) => one,
            Atom::Junk => return Err(Stop::Undefined("follows an address that was never set".into())),
            // any other: ends as unknown
            _ => return give_up("reads the code of a function"),
        };
        if let Some(value) = self.terms.value(one) {
            if value >= 4096 {
                // In C, the registers of a machine lie at places like that. Nobody knows what's there
                memory.doubt("follows an address that nobody knows");
                return Ok(None);
            }
            return if null_crashes { Err(Stop::Crash) } else { Err(Stop::Undefined("follows an address that leads nowhere".into())) };
        }
        // It may have been an object's address before somebody calculated with it
        for Base { obj, base, var, .. } in self.bases.clone() {
            if let Some(far) = self.terms.difference(&[one], &[base]) {
                return Ok(Some((obj, self.terms.number(far, 64))));
            }
            if self.terms.vars_of(&[one]).contains(&var) {
                return give_up("calculates with addresses");
            }
        }
        if null_crashes {
            let is_null = self.terms.is(one, 0);
            if self.ask(memory, is_null)? {
                return Err(Stop::Crash);
            }
        }
        memory.doubt("follows an address that nobody knows");
        Ok(None)
    }

    pub fn load(&mut self, memory: &mut Memory, from: Atom, kind: &Kind, null_crashes: bool) -> Res<Value> {
        if let Kind::Many(all, _) = kind {
            let mut found = Vec::with_capacity(all.len());
            for (at, kind) in all.iter() {
                let from = self.further(memory, from, *at)?;
                found.push(self.load(memory, from, kind, null_crashes)?);
            }
            return Ok(Value::Many(found.into()));
        }
        let size = bytes_of(kind);
        if size == 0 {
            return Ok(Value::One(Atom::Junk));
        }
        let doubt = memory.doubt.clone();
        let bytes = self.terms.number(size as u128, 64);
        let Some((obj, at)) = self.place(memory, from, bytes, null_crashes)? else {
            if null_crashes {
                memory.doubt = doubt; // where a bad address ends in a crash, there's something good behind all others. Only nobody knows what
            } else if let (Atom::Ptr(obj, at), None) = (from, &self.example) {
                // `Answer::points` says that there's something good beside an input as well, and it stays the same until somebody writes. An example would have
                // to know what it is
                memory.doubt = doubt;
                let place = (obj, at, memory.turns);
                if let Some(known) = memory.beside.iter().find(|one| one.0 == place && one.1 == *kind) {
                    return Ok(known.2.clone());
                }
                let value = self.any_value(memory, kind);
                if memory.beside.len() < 64 {
                    Rc::make_mut(&mut memory.beside).push((place, kind.clone(), value.clone()));
                }
                return Ok(value);
            }
            return Ok(self.any_value(memory, kind));
        };
        let atom = self.load_atom(memory, obj, at, size)?;
        if let Atom::Num(byte) = atom
            && let Some(taken) = self.untyped.get_mut(&byte)
            && *taken.get_or_insert_with(|| kind.clone()) != *kind
            && (*kind == Kind::Num(1) || *taken == Some(Kind::Num(1)))
        {
            // Then the look as a `bool` says nothing about it
            memory.doubt("takes the same byte for a `bool` and for a number");
        }
        if let (Kind::Num(1), Atom::Num(byte)) = (kind, atom)
            && self.terms.width(byte) == 8
            && self.terms.is_set(byte)
        {
            const WHY: &str = "takes something for a `bool` that's neither 0 nor 1";
            let one = self.terms.number(1, 8);
            let is_bool = self.terms.at_most(byte, one, false);
            let whole = match self.terms.node(byte) { Node { op: Op::Cut(_), args, .. } => args[0], _ => byte };
            if self.untyped.contains_key(&whole) && memory.facts.range(&mut self.terms, byte) == Range::all(8) {
                // This look is all that says of which type it is, and nobody has found out anything else about it
                self.know(memory, is_bool).or(Err(Stop::Undefined(WHY.into())))?;
            } else {
                self.need(memory, is_bool, WHY)?;
            }
        }
        Ok(Value::One(self.shaped(atom, kind)))
    }

    /// The right number of bits: one bit comes as a whole byte from memory.
    fn shaped(&mut self, atom: Atom, kind: &Kind) -> Atom {
        match (atom, kind) {
            (Atom::Num(one), Kind::Num(bits)) if self.terms.width(one) != *bits => Atom::Num(self.terms.resize(one, *bits, false)),
            _ => atom,
        }
    }

    /// The number or address that stands there. `at` can be any term.
    pub fn load_atom(&mut self, memory: &mut Memory, obj: Obj, at: Term, size: u64) -> Res<Atom> {
        self.within(memory, obj, at, size)?;
        let object = self.object(memory, obj)?;
        if object.access == Access::Shared && !(self.example.is_some() && !obj.is_global()) {
            // The first look at an input is a look at the input
            let is_first = object.looks == 0 && memory.turns == 0 && !obj.is_global() && object.pieces.len() == 1;
            if is_first && self.terms.value(at) == Some(0) && self.terms.value(object.size) == Some(size as u128) {
                let pieces = object.pieces.clone();
                memory.change(obj).unwrap().looks = 1;
                let atom = self.atom(memory, pieces, size)?;
                self.hold(memory, &[Piece { at: 0, size, val: atom }])?;
                return Ok(atom);
            }
            return Ok(self.any_bytes(memory, size));
        }
        let is_held = object.access == Access::Many;
        let atom = match self.terms.value(at) {
            Some(at) => {
                let pieces = self.read(memory, obj, at as u64, size)?;
                self.atom(memory, pieces, size)?
            }
            None => self.load_somewhere(memory, obj, at, size)?,
        };
        // A register has no room for what else it may be
        if !self.object(memory, obj)?.maybe.is_empty() {
            let range = memory.facts.range(&mut self.terms, at);
            self.lose_maybe(memory, obj, range.low as u64, (range.high as u64).saturating_add(size))?;
        }
        // Whoever holds this can also get to what it leads to
        let leads_on = match atom {
            Atom::Ptr(..) => true,
            Atom::Num(_) | Atom::Code(_) | Atom::Handed(_) | Atom::Later(_) | Atom::Junk => false,
        };
        if is_held && leads_on {
            self.hold(memory, &[Piece { at: 0, size, val: atom }])?;
        }
        Ok(atom)
    }

    /// The pieces between here and there, counted from `at`. What's missing was never set. Whoever takes them has to do something about what else may be there,
    /// see `lose_maybe` and `may_have`.
    pub fn read(&mut self, memory: &mut Memory, obj: Obj, at: u64, size: u64) -> Res<Vec<Piece>> {
        let mut found = vec![];
        let (mut next, end) = (at, at + size);
        let object = self.object(memory, obj)?;
        let first = object.pieces.partition_point(|one| one.at + one.size <= at);
        let inside: Vec<Piece> = object.pieces[first..].iter().take_while(|one| one.at < end).copied().collect();
        for piece in inside {
            if piece.at > next {
                self.read_rest(memory, obj, next, piece.at, at, &mut found)?;
            }
            next = piece.at + piece.size;
            self.cut(memory, piece, at, end, &mut found)?;
        }
        if next < end {
            self.read_rest(memory, obj, next, end, at, &mut found)?;
        }
        Ok(found)
    }

    /// Somebody takes what stands between here and there, and can't say what else it may be.
    fn lose_maybe(&mut self, memory: &mut Memory, obj: Obj, from: u64, to: u64) -> Res<()> {
        let (lost, rest): (Vec<Piece>, Vec<Piece>) = self.object(memory, obj)?.maybe.iter().partition(|one| one.at < to && from < one.end());
        if !lost.is_empty() {
            self.hold(memory, &lost)?;
            if let Some(object) = memory.change(obj) {
                object.maybe = rest;
            }
        }
        Ok(())
    }

    /// These may be in there as well.
    fn may_have(&mut self, memory: &mut Memory, obj: Obj, more: Vec<Piece>) -> Res<()> {
        if more.is_empty() {
            return Ok(());
        }
        match self.object(memory, obj)?.access {
            Access::Alone => {
                let object = memory.change(obj).unwrap();
                more.into_iter().for_each(|one| _ = object.may_have(one));
            }
            Access::Many => _ = self.hold(memory, &more)?,
            Access::Shared | Access::Fixed => _ = self.let_go(memory, &more)?,
        }
        Ok(())
    }

    /// From here on, nobody says any more what stands behind this place, but nothing has taken its place for sure. Whoever takes something out of the `pieces` of an
    /// object without setting that place, or changes its `rest`, has to come by here.
    fn may_still_be(&mut self, memory: &mut Memory, obj: Obj, from: u64) -> Res<()> {
        let object = self.object(memory, obj)?;
        if object.access != Access::Alone {
            return Ok(()); // others have it already
        }
        let more = memory.may_stand(object, from, u64::MAX).into_iter().filter(|one| self.leads_on(one.val)).collect();
        self.may_have(memory, obj, more)
    }

    /// Is there anything that somebody can get to who has this? Not if it's only a number.
    pub fn leads_on(&self, one: Atom) -> bool {
        match one {
            Atom::Num(_) => !self.objects_in(one).is_empty() || self.codes_in(one).next().is_some(),
            Atom::Later(source) => !is_plain(&self.eyes.here(self.about(source).unit), self.about(source).ty, false, &mut vec![]),
            Atom::Junk => false,
            Atom::Ptr(..) | Atom::Code(_) | Atom::Handed(_) => true,
        }
    }

    /// Somebody takes something out of here from a place that isn't known, and what comes out doesn't say where it's from. So all that it can be gets out of sight.
    /// The object itself stays as it is. `is_number`: by the type of the list, it's no address.
    pub fn takes_any(&mut self, memory: &mut Memory, obj: Obj, (from, to): (u64, u64), is_number: bool) -> Res<()> {
        let object = self.object(memory, obj)?;
        let is_fixed = object.access == Access::Fixed;
        if matches!(object.access, Access::Many | Access::Shared) {
            return Ok(()); // others have all that already
        }
        let mut all = if is_number { memory.noted_in(object, from, to) } else { memory.may_stand(object, from, to) };
        all.retain(|one| self.leads_on(one.val));
        // Nobody can name the elements that nobody has looked into yet. So whoever has one may have any, also later on
        if !is_number
            && let Rest::Every(_, list) = object.rest
            && let About { unit, ty, .. } = *self.about(list)
            && let Type::List { item, .. } = self.eyes.here(unit).types()[ty.at()]
            && has_own(&self.eyes.here(unit), item)
        {
            all.push(Piece { at: 0, size: 8, val: Atom::Ptr(obj, self.terms.number(0, 64)) });
        }
        if is_fixed {
            self.lose(memory, &all); // nobody can change what such a thing leads to
        } else if !all.is_empty() {
            self.hold(memory, &all)?;
        }
        Ok(())
    }

    /// The part of a piece that lies between `from` and `to`, counted from `from`.
    fn cut(&mut self, memory: &mut Memory, piece: Piece, from: u64, to: u64, found: &mut Vec<Piece>) -> Res<()> {
        if piece.at >= to || piece.at + piece.size <= from {
            return Ok(());
        }
        if piece.at >= from && piece.at + piece.size <= to {
            found.push(Piece { at: piece.at - from, ..piece });
            return Ok(());
        }
        let (start, end) = (piece.at.max(from), (piece.at + piece.size).min(to));
        match piece.val {
            Atom::Num(bits) => {
                let part = self.terms.make(Op::Cut(((start - piece.at) * 8) as u8), ((end - start) * 8) as u8, &[bits]);
                found.push(Piece { at: start - from, size: end - start, val: Atom::Num(part) });
            }
            Atom::Later(source) => {
                for one in self.open(memory, source)?.iter() {
                    self.cut(memory, Piece { at: piece.at + one.at, ..*one }, from, to, found)?;
                }
            }
            Atom::Junk => {}
            // any other: ends as unknown
            _ => return give_up("takes an address apart"),
        }
        Ok(())
    }

    fn read_rest(&mut self, memory: &mut Memory, obj: Obj, at: u64, end: u64, from: u64, found: &mut Vec<Piece>) -> Res<()> {
        if (end - at) / 8 > MOST_PIECES {
            return give_up("moves a lot of memory at once");
        }
        match self.object(memory, obj)?.rest.clone() {
            Rest::Unset => {}
            Rest::Zero => found.extend(steps(at, end).map(|(at, size)| Piece { at: at - from, size, val: Atom::Num(self.terms.number(0, size as u8 * 8)) })),
            rest @ (Rest::Unknown | Rest::Unclear(_)) => {
                let last = self.terms.number(end as u128, 64);
                let is_set = if let Rest::Unclear(set) = rest { self.terms.at_most(last, set, false) } else { self.terms.yes() };
                if !self.is_sure(memory, is_set) {
                    found.extend(steps(at, end).map(|(at, size)| Piece { at: at - from, size, val: Atom::Num(self.never_set(memory, size as u8 * 8)) }));
                    return Ok(());
                }
                let new: Vec<Piece> = steps(at, end).map(|(at, size)| Piece { at, size, val: self.any_bytes(memory, size) }).collect();
                // Nobody knows what it is, but the next look finds the same
                if let Some(object) = memory.change(obj).filter(|one| one.access != Access::Shared) {
                    let place = object.pieces.partition_point(|one| one.at < at);
                    object.pieces.splice(place..place, new.iter().copied());
                }
                found.extend(new.into_iter().map(|one| Piece { at: one.at - from, ..one }));
            }
            Rest::Every(stride, source) => {
                let (first, last) = (at / stride, (end - 1) / stride);
                if last - first > MOST_PIECES {
                    return give_up("moves a lot of memory at once");
                }
                for number in first..=last {
                    let element = self.element_at(source, number * stride);
                    let mut one = vec![];
                    self.cut(memory, Piece { at: number * stride, size: stride, val: Atom::Later(element) }, at, end, &mut one)?;
                    found.extend(one.into_iter().map(|one| Piece { at: one.at + at - from, ..one }));
                }
            }
        }
        Ok(())
    }

    pub fn element_at(&mut self, elements: Source, place: u64) -> Source {
        let place = self.terms.number(place as u128, 64);
        self.element(elements, place)
    }

    fn element(&mut self, elements: Source, place: Term) -> Source {
        let About { unit, ty, .. } = *self.about(elements);
        let Type::List { item, .. } = self.eyes.here(unit).types()[ty.at()] else { return elements };
        self.source(unit, item, Some(elements), Way::At(place))
    }

    /// The places that a term can stand for, if there are only a few.
    pub fn places(&mut self, memory: &Memory, at: Term, most: usize) -> Option<Vec<u64>> {
        let mut found = self.values_of(memory, at, most)?;
        found.sort_unstable();
        found.dedup();
        found.retain(|&place| {
            let here = self.terms.is(at, place);
            memory.facts.decide(&mut self.terms, here) != Some(false)
        });
        (found.len() <= most).then(|| found.into_iter().map(|one| one as u64).collect())
    }

    fn values_of(&mut self, memory: &Memory, one: Term, most: usize) -> Option<Vec<u128>> {
        let node = *self.terms.node(one);
        let all = mask(node.width);
        match (node.op, if node.op.count() > 1 { self.terms.value(node.args[1]) } else { None }) {
            (Op::Add, Some(more)) => return Some(self.values_of(memory, node.args[0], most)?.into_iter().map(|one| one.wrapping_add(more) & all).collect()),
            (Op::Mul, Some(by)) => return Some(self.values_of(memory, node.args[0], most)?.into_iter().map(|one| one.wrapping_mul(by) & all).collect()),
            (Op::Shl, Some(by)) if by < node.width as u128 => return Some(self.values_of(memory, node.args[0], most)?.into_iter().map(|one| one << by & all).collect()),
            (Op::WiderU, _) => return self.values_of(memory, node.args[0], most),
            (Op::If, _) => {
                let mut found = self.values_of(memory, node.args[1], most)?;
                found.extend(self.values_of(memory, node.args[2], most)?);
                return Some(found);
            }
            _ => {}
        }
        let range = memory.facts.range(&mut self.terms, one);
        (range.high - range.low <= most as u128 * 4).then(|| (range.low..=range.high).collect())
    }

    /// The term is always a multiple of this.
    pub fn step_of(&self, one: Term) -> u64 {
        let node = self.terms.node(one);
        let common = |mut a: u64, mut b: u64| {
            while b != 0 {
                (a, b) = (b, a % b);
            }
            a
        };
        match node.op {
            Op::Const(0) => 1 << 32,
            Op::Const(value) => value as u64,
            Op::Add | Op::Sub => {
                let (a, b) = (self.step_of(node.args[0]), self.step_of(node.args[1]));
                // sums wrap at a power of two, and only its divisors stay
                let all = common(a, b);
                if self.never_wraps(one) { all } else { 1 << all.trailing_zeros() }
            }
            Op::Mul => match self.terms.value(node.args[1]) {
                Some(by) if self.never_wraps(one) => (by as u64).max(1),
                Some(by) => 1 << by.trailing_zeros().min(32),
                None => 1,
            },
            Op::Shl => self.terms.value(node.args[1]).map_or(1, |by| 1 << by.min(32)),
            Op::WiderU => self.step_of(node.args[0]).max(1),
            // any other: nothing is known about its steps
            _ => 1,
        }
        .max(1)
    }

    fn never_wraps(&self, one: Term) -> bool {
        let node = self.terms.node(one);
        let (a, b) = (self.terms.everywhere(node.args[0]), self.terms.everywhere(node.args[1]));
        match node.op {
            Op::Add => a.high.checked_add(b.high).is_some_and(|sum| sum <= mask(node.width)),
            Op::Mul => a.high.checked_mul(b.high).is_some_and(|all| all <= mask(node.width)),
            Op::Sub => a.low >= b.high,
            // any other: then nobody relies on it
            _ => false,
        }
    }

    fn load_somewhere(&mut self, memory: &mut Memory, obj: Obj, at: Term, size: u64) -> Res<Atom> {
        let object = self.object(memory, obj)?.clone();
        if let Some((place, length, value)) = &object.recent
            && (*place, *length) == (at, size)
        {
            return self.atom(memory, value.clone(), size);
        }
        // Tables may be longer: one look at them costs nothing but a term
        let most = if object.access == Access::Fixed && obj.is_global() { 256 } else { MOST_PLACES };
        if let Some(places) = self.places(memory, at, most) {
            if let [place] = places[..] {
                let pieces = self.read(memory, obj, place, size)?;
                return self.atom(memory, pieces, size);
            }
            let mut all: Vec<(u64, Term)> = vec![];
            for &place in &places {
                let pieces = self.read(memory, obj, place, size)?;
                let Atom::Num(bits) = self.atom(memory, pieces, size)? else { break };
                all.push((place, bits));
            }
            if all.len() == places.len() && let Some((_, mut value)) = all.pop() {
                while let Some((place, bits)) = all.pop() {
                    let is_here = self.terms.is(at, place as u128);
                    value = self.terms.make(Op::If, size as u8 * 8, &[is_here, bits, value]);
                }
                return Ok(Atom::Num(value));
            }
            return Err(Stop::Fork(places.iter().map(|&place| Choice::Is(self.terms.is(at, place as u128))).collect()));
        }
        let range = memory.facts.range(&mut self.terms, at);
        let (from, to) = (range.low as u64, (range.high as u64).saturating_add(size));
        let pieces: Vec<Piece> = object.pieces.iter().filter(|one| one.at < to && from < one.end()).copied().collect();
        let mut is_number = false;
        if let Rest::Every(stride, source) = object.rest {
            // one of the elements, or a part of it
            let node = *self.terms.node(at);
            let more = if node.op == Op::Add { self.terms.value(node.args[1]) } else { None }.unwrap_or(0) as u64 % stride;
            let start = self.terms.plus_number(at, (more as u128).wrapping_neg());
            if more + size <= stride && self.step_of(start) % stride == 0 {
                is_number = !self.has_address_at(source, more, size);
                let mut written: Vec<u64> = pieces.iter().flat_map(|one| one.at / stride..=(one.end() - 1) / stride).collect();
                written.dedup();
                let mut is_apart = true;
                for number in written {
                    let here = self.terms.is(start, (number * stride) as u128);
                    // It's not worth a path of its own for what's only a number
                    let is_here = if is_number { memory.facts.decide(&mut self.terms, here) } else { self.decided(memory, here) };
                    match is_here {
                        Some(true) => {
                            let pieces = self.read(memory, obj, number * stride + more, size)?;
                            return self.atom(memory, pieces, size);
                        }
                        Some(false) => {}
                        None if is_number => is_apart = false,
                        None => return self.either_way(here),
                    }
                }
                if is_apart {
                    let element = self.element(source, start);
                    let mut found = vec![];
                    self.cut(memory, Piece { at: 0, size: stride, val: Atom::Later(element) }, more, more + size, &mut found)?;
                    return self.atom(memory, found, size);
                }
            }
        }
        if pieces.iter().any(|one| matches!(one.val, Atom::Ptr(..) | Atom::Code(_) | Atom::Handed(_))) {
            return give_up("takes something from a place that isn't known");
        }
        self.takes_any(memory, obj, (from, to), is_number)?;
        if let Rest::Unclear(set) = self.rest_of(memory, obj)? {
            let last = self.terms.plus_number(at, size as u128);
            let is_set = self.terms.at_most(last, set, false);
            if !self.is_sure(memory, is_set) {
                return Ok(Atom::Num(self.never_set(memory, size as u8 * 8)));
            }
        }
        Ok(self.any_bytes(memory, size))
    }

    /// By its type, is there an address or a function in an element of this list, so many bytes from its beginning on?
    fn has_address_at(&self, list: Source, at: u64, size: u64) -> bool {
        let About { unit, ty, .. } = *self.about(list);
        let here = self.eyes.here(unit);
        let Type::List { item, .. } = here.types()[ty.at()] else { return true };
        let mut is_any = false;
        leaves(&here, item, (at, at + size), true, &mut |leaf, _| is_any |= matches!(leaf, Leaf::Address | Leaf::Code));
        is_any
    }

    // --- what was never set

    /// Is it always so? This asks the solver, too.
    pub fn is_sure(&mut self, memory: &Memory, one: Term) -> bool {
        let not = self.terms.not(one);
        self.holds(memory, one) || matches!(self.can_be(memory, not), Found::No)
    }

    pub fn is_junk(&self, one: &Piece) -> bool {
        one.val == Atom::Junk || matches!(one.val, Atom::Num(bits) if !self.terms.is_set(bits))
    }

    /// Up to here, somebody has set everything in there. It may be more than that.
    pub fn set_to(&mut self, object: &Object) -> Term {
        let rest = match object.rest {
            Rest::Unset => Some(0),
            Rest::Unclear(set) => self.terms.value(set).map(|one| one as u64),
            Rest::Zero | Rest::Every(..) | Rest::Unknown => Some(u64::MAX),
        };
        let Some(mut set) = rest else {
            let Rest::Unclear(set) = object.rest else { unreachable!() };
            return if object.pieces.iter().any(|one| self.is_junk(one)) { self.terms.number(0, 64) } else { set };
        };
        for one in &object.pieces {
            if one.at > set || self.is_junk(one) {
                set = set.min(one.at);
                break;
            }
            set = set.max(one.at + one.size);
        }
        if set == u64::MAX { object.size } else { self.terms.number(set as u128, 64) }
    }

    /// What stands in there if nobody knows any more what was written where.
    pub fn rest_of(&mut self, memory: &Memory, obj: Obj) -> Res<Rest> {
        if !self.shows_unset {
            return Ok(Rest::Unknown);
        }
        let object = self.object(memory, obj)?.clone();
        let set = self.set_to(&object);
        Ok(if set == object.size { Rest::Unknown } else { Rest::Unclear(set) })
    }

    /// The same after so many bytes were written from `at` on, and only if `is_set` were they set themselves.
    fn rest_with(&mut self, memory: &Memory, obj: Obj, at: Term, size: Term, is_set: bool) -> Res<Rest> {
        let end = self.object(memory, obj)?.size;
        let old = match self.rest_of(memory, obj)? {
            Rest::Unclear(old) => old,
            Rest::Unset => self.terms.number(0, 64),
            Rest::Zero | Rest::Every(..) | Rest::Unknown if is_set || !self.shows_unset => return Ok(Rest::Unknown),
            Rest::Zero | Rest::Every(..) | Rest::Unknown => end,
        };
        let last = self.terms.plus(at, size);
        let (reaches, is_more, is_behind) = (self.terms.at_most(at, old, false), self.terms.at_most(old, last, false), self.terms.at_most(old, at, false));
        let set = match is_set {
            true if self.is_sure(memory, reaches) && self.is_sure(memory, is_more) => last,
            true => old,
            false if self.is_sure(memory, reaches) => at,
            false if self.is_sure(memory, is_behind) => old,
            false => self.terms.number(0, 64),
        };
        Ok(if set == end { Rest::Unknown } else { Rest::Unclear(set) })
    }

    /// Up to here, everything in there is set, but nobody knows what it is.
    pub fn set_up_to(&mut self, memory: &mut Memory, obj: Obj, set: Term) {
        if let Some(object) = memory.change(obj).filter(|one| matches!(one.rest, Rest::Unknown | Rest::Unclear(_))) {
            object.rest = if set == object.size { Rest::Unknown } else { Rest::Unclear(set) };
        }
    }

    /// Somebody who can't be seen has got this. If they were to fill it, they have.
    pub fn counts_as_set(&mut self, memory: &mut Memory, obj: Obj) {
        if let Some(object) = memory.change(obj).filter(|one| matches!(one.rest, Rest::Unclear(_))) {
            object.rest = Rest::Unknown;
        }
    }

    /// Pieces as one number or address.
    pub fn atom(&mut self, memory: &mut Memory, mut pieces: Vec<Piece>, size: u64) -> Res<Atom> {
        while let Some(at) = pieces.iter().position(|one| matches!(one.val, Atom::Later(_))) {
            let one = pieces[at];
            let Atom::Later(source) = one.val else { unreachable!() };
            let inner = self.open(memory, source)?;
            pieces.splice(at..=at, inner.iter().map(|inner| Piece { at: one.at + inner.at, ..*inner }));
        }
        if let [Piece { at: 0, size: all, val }] = pieces[..]
            && all == size
        {
            return Ok(val);
        }
        if pieces.iter().all(|one| one.val == Atom::Junk) {
            return Ok(Atom::Junk);
        }
        let mut result: Option<Term> = None;
        let mut next = 0;
        for one in pieces.iter().copied().chain([Piece { at: size, size: 0, val: Atom::Junk }]) {
            let gap = (one.at > next).then(|| ((one.at - next) * 8) as u8);
            let parts = match one.val {
                Atom::Num(bits) => [gap.map(|gap| self.never_set(memory, gap)), Some(bits)],
                Atom::Junk if one.at + one.size > next => [Some(self.never_set(memory, ((one.at + one.size - next) * 8) as u8)), None],
                Atom::Junk => continue,
                // any other: ends as unknown
                _ => return give_up("takes an address apart"),
            };
            next = one.at + one.size;
            for part in parts.into_iter().flatten() {
                result = Some(match result {
                    None => part,
                    Some(lower) => self.terms.make(Op::Join, self.terms.width(lower) + self.terms.width(part), &[part, lower]),
                });
            }
        }
        Ok(result.map_or(Atom::Junk, Atom::Num))
    }

    // --- writing

    pub fn store(&mut self, memory: &mut Memory, to: Atom, kind: &Kind, value: &Value, null_crashes: bool) -> Res<()> {
        let one = match (kind, value) {
            (Kind::Many(kinds, _), Value::Many(all)) => {
                for ((at, kind), one) in std::iter::zip(kinds.iter(), all.iter()) {
                    let to = self.further(memory, to, *at)?;
                    self.store(memory, to, kind, one, null_crashes)?;
                }
                return Ok(());
            }
            (_, Value::One(one)) => *one,
            _ => return give_up("stores something odd"),
        };
        let size = bytes_of(kind);
        if size == 0 {
            return Ok(());
        }
        let one = match one {
            Atom::Num(bits) if self.terms.width(bits) as u64 != size * 8 => Atom::Num(self.terms.resize(bits, size as u8 * 8, false)),
            one @ (Atom::Num(_) | Atom::Ptr(..) | Atom::Code(_) | Atom::Handed(_) | Atom::Later(_) | Atom::Junk) => one,
        };
        let pieces = if one == Atom::Junk { vec![] } else { vec![Piece { at: 0, size, val: one }] };
        let bytes = self.terms.number(size as u128, 64);
        let Some((obj, at)) = self.place(memory, to, bytes, null_crashes)? else {
            self.let_go(memory, &pieces)?;
            return Ok(());
        };
        self.within(memory, obj, at, size)?;
        self.write(memory, obj, at, size, pieces)
    }

    /// May somebody write there? None: it's done, because nobody can see what's in there anyway.
    fn is_open_for(&mut self, memory: &mut Memory, obj: Obj, pieces: &[Piece]) -> Res<bool> {
        let object = self.object(memory, obj)?;
        let access = object.access;
        match access {
            Access::Alone => return Ok(true),
            Access::Fixed => return Err(Stop::Undefined("writes to something that never changes".into())),
            Access::Many | Access::Shared => {}
        }
        // It may have another name, too
        self.others_change(memory, Some(obj))?;
        if access == Access::Shared && !(self.example.is_some() && !obj.is_global()) {
            self.let_go(memory, pieces)?;
            if let Some(object) = memory.change(obj) {
                object.looks += 1;
            }
            return Ok(false);
        }
        self.hold(memory, pieces)?;
        Ok(true)
    }

    pub fn write(&mut self, memory: &mut Memory, obj: Obj, at: Term, size: u64, pieces: Vec<Piece>) -> Res<()> {
        if !self.is_open_for(memory, obj, &pieces)? {
            return Ok(());
        }
        if let Some(at) = self.terms.value(at) {
            return self.write_at(memory, obj, at as u64, size, pieces);
        }
        let is_plain = |all: &[Piece]| all.iter().all(|one| matches!(one.val, Atom::Num(_) | Atom::Later(_) | Atom::Junk));
        let Some(places) = self.places(memory, at, MOST_PLACES / 2) else {
            // It can be anywhere, so nothing in there is known any more
            if !is_plain(&self.object(memory, obj)?.pieces) || !is_plain(&pieces) {
                return give_up("writes to a place that isn't known");
            }
            let is_set = pieces.iter().map(|one| one.size).sum::<u64>() == size && !pieces.iter().any(|one| self.is_junk(one));
            let far = self.terms.number(size as u128, 64);
            let rest = self.rest_with(memory, obj, at, far, is_set)?;
            let range = memory.facts.range(&mut self.terms, at);
            let reach = (range.high - range.low) as u64;
            self.may_still_be(memory, obj, 0)?;
            if self.object(memory, obj)?.access == Access::Alone {
                let new = pieces.iter().filter(|one| self.leads_on(one.val)).map(|one| Piece { at: (range.low as u64).saturating_add(one.at), size: one.size.saturating_add(reach), ..*one });
                self.may_have(memory, obj, new.collect())?;
            }
            let object = memory.change(obj).unwrap();
            object.pieces.clear();
            (object.rest, object.was_written, object.recent) = (rest, true, Some((at, size, pieces)));
            return Ok(());
        };
        if let [place] = places[..] {
            return self.write_at(memory, obj, place, size, pieces);
        }
        let fork = |machine: &mut Self| Err(Stop::Fork(places.iter().map(|&place| Choice::Is(machine.terms.is(at, place as u128))).collect()));
        let (true, Atom::Num(new)) = (size <= 8 && is_plain(&pieces), self.atom(memory, pieces, size)?) else { return fork(self) };
        for &place in &places {
            let old = self.read(memory, obj, place, size)?;
            let Atom::Num(_) = self.atom(memory, old, size)? else { return fork(self) };
        }
        let maybe = self.object(memory, obj)?.maybe.clone();
        for &place in &places {
            // The places can overlap, so this reads what the last turn has left there
            let old = self.read(memory, obj, place, size)?;
            let Atom::Num(old) = self.atom(memory, old, size)? else { return give_up("writes to a place that isn't known") };
            let is_here = self.terms.is(at, place as u128);
            let mixed = self.terms.make(Op::If, size as u8 * 8, &[is_here, new, old]);
            self.write_at(memory, obj, place, size, vec![Piece { at: 0, size, val: Atom::Num(mixed) }])?;
        }
        memory.change(obj).unwrap().maybe = maybe; // only one of them has something else now
        Ok(())
    }

    pub fn write_at(&mut self, memory: &mut Memory, obj: Obj, at: u64, size: u64, pieces: Vec<Piece>) -> Res<()> {
        let end = at + size;
        let object = self.object(memory, obj)?;
        let first = object.pieces.partition_point(|one| one.at + one.size <= at);
        let last = first + object.pieces[first..].partition_point(|one| one.at < end);
        // What stands out on both sides stays
        let mut around: Vec<Piece> = vec![];
        for piece in object.pieces[first..last].to_vec() {
            for (from, to) in [(piece.at, at), (end, piece.at + piece.size)] {
                if from < to {
                    let mut part = vec![];
                    self.cut(memory, piece, from, to, &mut part)?;
                    around.extend(part.into_iter().map(|one| Piece { at: one.at + from, ..one }));
                }
            }
        }
        // Where nothing gets set, nothing may shine through from below
        let is_whole = pieces.iter().map(|one| one.size).sum::<u64>() == size;
        if !is_whole && !matches!(self.object(memory, obj)?.rest, Rest::Unset) {
            let mut next = 0;
            for one in pieces.iter().copied().chain([Piece { at: size, size: 0, val: Atom::Junk }]) {
                if one.at > next {
                    around.push(Piece { at: at + next, size: one.at - next, val: Atom::Junk });
                }
                next = one.at + one.size;
            }
        }
        let object = memory.change(obj).unwrap();
        around.extend(pieces.into_iter().map(|one| Piece { at: one.at + at, ..one }));
        around.sort_by_key(|one| one.at);
        object.pieces.splice(first..last, around);
        object.is_set_anew(at, end);
        (object.was_written, object.recent) = (true, None);
        Ok(())
    }

    /// Do these two always lie in different places? Constants can share one, but not with a global that changes.
    pub fn are_apart(&mut self, memory: &Memory, one: Obj, other: Obj) -> Res<bool> {
        let (a, b) = (self.object(memory, one)?, self.object(memory, other)?);
        let is_global = |id: Obj, one: &Object| id.is_global() || one.is_kept();
        let is_constant = |one: &Object| one.access == Access::Fixed;
        if is_global(one, a) && is_global(other, b) && is_constant(a) != is_constant(b) {
            return Ok(true);
        }
        Ok((!one.is_global() || !other.is_global() || a.is_kept() && b.is_kept()) && !a.may_be(b, self.example.is_some()))
    }

    /// Moves so many bytes from one place to another. They may overlap, unless `is_apart`.
    pub fn copy(&mut self, memory: &mut Memory, to: Atom, from: Atom, size: Term, is_apart: bool) -> Res<()> {
        let range = memory.facts.range(&mut self.terms, size);
        if range.high == 0 {
            return Ok(());
        }
        let (from, to) = (self.place(memory, from, size, false)?, self.place(memory, to, size, false)?);
        let (Some((from, at)), Some((to, to_at))) = (from, to) else {
            // One of them isn't known. Whatever goes there or comes from there isn't known either
            if let Some((obj, _)) = from {
                let pieces = memory.content(self.object(memory, obj)?);
                self.let_go(memory, &pieces)?;
            }
            if let Some((obj, _)) = to {
                self.forget(memory, obj)?;
            }
            return Ok(());
        };
        if is_apart {
            self.is_far_enough(memory, (to, to_at), (from, at), size)?;
        }
        if range.low == range.high {
            let size = range.low as u64;
            if size > 1 << 20 {
                return give_up("moves a lot of memory at once");
            }
            self.within(memory, from, at, size)?;
            self.within(memory, to, to_at, size)?;
            let object = self.object(memory, from)?;
            let is_shared = object.access == Access::Shared && !(self.example.is_some() && !from.is_global());
            let is_held = object.access == Access::Many;
            let pieces = match self.terms.value(at) {
                _ if is_shared => steps(0, size).map(|(at, size)| Piece { at, size, val: self.any_bytes(memory, size) }).collect(),
                Some(at) => self.read(memory, from, at as u64, size)?,
                None => {
                    let mut pieces = vec![];
                    for (part, size) in steps(0, size) {
                        let at = self.terms.plus_number(at, part as u128);
                        pieces.push(Piece { at: part, size, val: self.load_somewhere(memory, from, at, size)? });
                    }
                    pieces
                }
            };
            if is_held {
                self.hold(memory, &pieces)?;
            }
            // What may be there goes along
            let maybe = self.maybe_moved(memory, (from, at), (to, to_at), size)?;
            self.write(memory, to, to_at, size, pieces)?;
            return self.may_have(memory, to, maybe);
        }
        let (from_size, to_size) = (self.object(memory, from)?.size, self.object(memory, to)?.size);
        self.has_room(memory, at, size, from_size)?;
        self.has_room(memory, to_at, size, to_size)?;
        let source = self.object(memory, from)?.clone();
        let places = memory.facts.range(&mut self.terms, at);
        let content = memory.may_stand(&source, places.low as u64, (places.high as u64).saturating_add(range.high as u64));
        if !self.is_open_for(memory, to, &content)? {
            return Ok(());
        }
        let is_whole = self.terms.value(at) == Some(0) && self.terms.value(to_at) == Some(0) && source.access != Access::Shared;
        let is_fresh = |one: &Object| one.is_as_it_came() && one.rest == Rest::Unset && one.pieces.is_empty();
        if is_whole && is_fresh(self.object(memory, to)?) && (!self.shows_unset || size == to_size) {
            // A fresh room for the same things
            let mut new = Object::clone(&source);
            let is_all = self.terms.at_most(source.size, size, false);
            if !self.is_sure(memory, is_all) {
                self.cut_off(memory, &mut new, size)?;
                if size != to_size && new.rest != Rest::Unset {
                    new.rest = Rest::Unknown;
                }
            }
            let object = memory.change(to).unwrap();
            (object.pieces, object.maybe, object.rest, object.was_written) = (new.pieces, new.maybe, new.rest, new.was_written);
            object.was_written |= object.size != source.size && !object.pieces.is_empty();
            return Ok(());
        }
        self.let_go(memory, &content)?;
        let is_set = match self.rest_of(memory, from)? {
            Rest::Unclear(set) => {
                let last = self.terms.plus(at, size);
                let is_set = self.terms.at_most(last, set, false);
                self.is_sure(memory, is_set)
            }
            Rest::Unset => false,
            Rest::Zero | Rest::Every(..) | Rest::Unknown => true,
        };
        let rest = self.rest_with(memory, to, to_at, size, is_set)?;
        self.forget_from(memory, to, to_at, range.low as u64, rest)?;
        if from != to && matches!(range.low, 1..0x1000) && self.terms.value(at).is_some() && self.terms.value(to_at).is_some() {
            // So much is sure
            let least = self.terms.number(range.low, 64);
            return self.copy(memory, Atom::Ptr(to, to_at), Atom::Ptr(from, at), least, false);
        }
        Ok(())
    }

    /// What else may stand between here and so many bytes further on, as it will be in another place.
    fn maybe_moved(&mut self, memory: &Memory, (from, at): (Obj, Term), (to, to_at): (Obj, Term), size: u64) -> Res<Vec<Piece>> {
        let maybe = self.object(memory, from)?.maybe.clone();
        if maybe.is_empty() {
            return Ok(maybe);
        }
        let (at, to_at) = (memory.facts.range(&mut self.terms, at), memory.facts.range(&mut self.terms, to_at));
        let ((low, high), (to_low, to_high)) = ((at.low as u64, at.high as u64), (to_at.low as u64, to_at.high as u64));
        let end = self.object(memory, to)?.size;
        let most = self.terms.value(end).map_or(u64::MAX, |one| one as u64);
        let there = maybe.into_iter().filter(|one| one.at < high.saturating_add(size) && low < one.end());
        Ok(there.map(|one| {
            let (first, last) = if low == high { (one.at.max(low) - low, one.end().min(low + size) - low) } else { (0, size) };
            let first = to_low.saturating_add(first);
            Piece { at: first, size: to_high.saturating_add(last).min(most).saturating_sub(first), ..one }
        }).collect())
    }

    /// Whoever copies something over a part of itself gets nonsense. Over itself as a whole is fine.
    fn is_far_enough(&mut self, memory: &mut Memory, (to, to_at): (Obj, Term), (from, at): (Obj, Term), size: Term) -> Res<()> {
        const WHY: &str = "may copy something over a part of itself";
        let (is_same, is_before) = (self.terms.equal(at, to_at), self.terms.less(at, to_at, false));
        let (up, down) = (self.terms.make(Op::Sub, 64, &[to_at, at]), self.terms.make(Op::Sub, 64, &[at, to_at]));
        let between = self.terms.make(Op::If, 64, &[is_before, up, down]);
        let is_far = self.terms.at_most(size, between, false);
        let is_fine = self.terms.or(is_same, is_far);
        if from == to {
            self.need(memory, is_fine, WHY)?;
        } else if !self.are_apart(memory, from, to)? {
            // If something that came in is also something else, then as a whole
            let has_come = [from, to].iter().any(|one| memory.peek(*one).is_some_and(|one| one.came.is_some()));
            if !has_come || !self.is_sure(memory, is_fine) {
                memory.doubt(WHY);
            }
        }
        Ok(())
    }

    pub fn fill(&mut self, memory: &mut Memory, at: Atom, byte: Atom, size: Term) -> Res<()> {
        let range = memory.facts.range(&mut self.terms, size);
        if range.high == 0 {
            return Ok(());
        }
        let Some((obj, at)) = self.place(memory, at, size, false)? else { return Ok(()) };
        let end = self.object(memory, obj)?.size;
        self.has_room(memory, at, size, end)?;
        if !self.is_open_for(memory, obj, &[])? {
            return Ok(());
        }
        let is_zero = matches!(byte, Atom::Num(one) if self.terms.value(one) == Some(0));
        if is_zero && self.terms.value(at) == Some(0) && size == end {
            let object = memory.change(obj).unwrap();
            object.pieces.clear();
            object.maybe.clear();
            (object.rest, object.was_written, object.recent) = (Rest::Zero, true, None);
            return Ok(());
        }
        if let (Some(start), true, Atom::Junk) = (self.terms.value(at), range.low == range.high, byte) {
            return self.write_at(memory, obj, start as u64, range.low as u64, vec![]);
        }
        let (Some(start), true, Atom::Num(byte)) = (self.terms.value(at), range.low == range.high && range.low < 1 << 14, byte) else {
            if self.leads_on(byte) {
                self.lose_one(memory, byte)?;
            }
            let is_set = matches!(byte, Atom::Num(bits) if self.terms.is_set(bits));
            let rest = self.rest_with(memory, obj, at, size, is_set)?;
            self.forget_from(memory, obj, at, range.low as u64, rest)?;
            if let (Some(_), 1..0x1000, Atom::Num(_)) = (self.terms.value(at), range.low, byte) {
                // So much is sure
                let least = self.terms.number(range.low, 64);
                return self.fill(memory, Atom::Ptr(obj, at), byte, least);
            }
            return Ok(());
        };
        let mut pieces = vec![];
        for (at, size) in steps(start as u64, start as u64 + range.low as u64) {
            let mut all = byte;
            for more in 2..=size {
                all = self.terms.make(Op::Join, more as u8 * 8, &[byte, all]);
            }
            pieces.push(Piece { at: at - start as u64, size, val: Atom::Num(all) });
        }
        self.write_at(memory, obj, start as u64, range.low as u64, pieces)
    }

    /// Something was written from here on, and nobody knows what or how much. Only so many bytes are sure.
    fn forget_from(&mut self, memory: &mut Memory, obj: Obj, at: Term, least: u64, rest: Rest) -> Res<()> {
        let known = self.terms.value(at).map(|one| one as u64);
        let start = known.unwrap_or(0);
        let is_plain = |one: &Piece| matches!(one.val, Atom::Num(_) | Atom::Later(_) | Atom::Junk);
        if self.object(memory, obj)?.pieces.iter().any(|one| one.at + one.size > start && !is_plain(one)) {
            return give_up("moves an unknown number of things");
        }
        self.may_still_be(memory, obj, start)?;
        let object = memory.change(obj).unwrap();
        if let Some(start) = known {
            object.is_set_anew(start, start.saturating_add(least));
        }
        object.pieces.retain(|one| one.at + one.size <= start);
        (object.rest, object.was_written, object.recent) = (rest, true, None);
        Ok(())
    }

    fn forget(&mut self, memory: &mut Memory, obj: Obj) -> Res<()> {
        let pieces = memory.content(self.object(memory, obj)?);
        self.let_go(memory, &pieces)?;
        if !self.is_open_for(memory, obj, &[])? {
            return Ok(());
        }
        let rest = self.rest_of(memory, obj)?;
        if let Some(object) = memory.change(obj) {
            object.pieces.clear();
            (object.rest, object.was_written, object.recent) = (rest, true, None);
        }
        Ok(())
    }

    /// Somebody else gets this value and can do anything with what it leads to, now and later on.
    pub fn let_go(&mut self, memory: &mut Memory, value: &[Piece]) -> Res<Vec<Obj>> {
        let held = self.hold(memory, value)?;
        memory.turns += 1;
        self.checks.touches = true;
        for &obj in &held {
            self.renew(memory, obj);
        }
        Ok(held)
    }

    /// Only numbers, and none of them was an address before.
    pub fn leads_nowhere(&mut self, value: &[Piece]) -> bool {
        value.iter().all(|one| matches!(one.val, Atom::Num(_)) && !self.leads_on(one.val))
    }

    /// The objects whose addresses are in there. An address that became a number still leads there, and somebody can have calculated one number out of
    /// several of them. The way from one object to another is a place in the first one.
    pub fn objects_in(&self, one: Atom) -> Vec<Obj> {
        let (mut found, bits) = match one {
            Atom::Ptr(obj, at) => (vec![obj], at),
            Atom::Num(bits) => (vec![], bits),
            Atom::Code(_) | Atom::Handed(_) | Atom::Later(_) | Atom::Junk => return vec![],
        };
        if !self.bases.is_empty() {
            let vars = self.terms.vars_of(&[bits]);
            found.extend(self.bases.iter().filter(|one| vars.contains(&one.var)).map(|one| one.obj));
        }
        found
    }

    /// The functions whose addresses this number was made of.
    pub fn codes_in(&self, one: Atom) -> impl Iterator<Item = u32> {
        let vars = match one {
            Atom::Num(bits) if !self.code_bases.is_empty() => self.terms.vars_of(&[bits]),
            Atom::Num(_) | Atom::Ptr(..) | Atom::Code(_) | Atom::Handed(_) | Atom::Later(_) | Atom::Junk => Default::default(),
        };
        self.code_bases.iter().filter(move |one| vars.contains(&one.0)).map(|one| one.1)
    }

    /// Others have the address of all that this leads to. That changes nothing yet.
    pub fn hold(&mut self, memory: &mut Memory, value: &[Piece]) -> Res<Vec<Obj>> {
        self.lose(memory, value);
        // Whatever belongs to something that nobody can change, nobody can change either
        let mut todo: Vec<(Piece, bool)> = value.iter().map(|one| (*one, false)).collect();
        let mut seen = FxHashSet::default();
        let mut held = vec![];
        while let Some((one, is_fixed)) = todo.pop() {
            work::spend(1);
            let leads_to = match one.val {
                Atom::Ptr(..) | Atom::Num(_) => self.objects_in(one.val),
                // Addresses that nobody has looked at yet are held as well from now on
                Atom::Later(source) => {
                    let About { unit, ty, .. } = *self.about(source);
                    if !is_plain(&self.eyes.here(unit), ty, is_fixed, &mut vec![]) {
                        todo.extend(self.open(memory, source)?.iter().map(|one| (*one, is_fixed)));
                    }
                    continue;
                }
                // What's in the functions themselves, nobody changes
                Atom::Code(_) | Atom::Handed(_) | Atom::Junk => continue,
            };
            for obj in leads_to {
                let Some(object) = memory.peek(obj).filter(|_| !obj.is_global()) else { continue };
                let is_fixed = object.access == Access::Fixed || is_fixed && object.access == Access::Alone;
                if !seen.insert((obj, is_fixed)) {
                    continue;
                }
                todo.extend(memory.content(object).into_iter().map(|one| (one, is_fixed)));
                if is_fixed {
                    continue;
                }
                held.push(obj);
                if object.access == Access::Alone {
                    memory.change(obj).unwrap().access = Access::Many;
                }
            }
        }
        held.sort_unstable();
        Ok(held)
    }

    /// Others may have changed everything that they hold: all of it, or only what can be the same as this one.
    pub fn others_change(&mut self, memory: &mut Memory, only: Option<Obj>) -> Res<()> {
        self.checks.touches = true;
        let in_example = self.example.is_some();
        let one = match only {
            Some(obj) => Some(self.object(memory, obj)?.clone()),
            None => None,
        };
        // What was there before the function began, and gets looked at later on
        let was_there = Object { origin: Origin::Before, ..Object::elsewhere(self.terms.number(0, 64)) };
        memory.turns += one.as_ref().is_none_or(|one| one.may_be(&was_there, in_example)) as u32;
        for obj in memory.all() {
            let Some(object) = memory.peek(obj).filter(|object| object.access == Access::Many && Some(obj) != only) else { continue };
            if one.as_ref().is_none_or(|one| one.may_be(object, in_example)) {
                self.renew(memory, obj);
            }
        }
        Ok(())
    }

    /// Something else stands in there now, but of the same type.
    fn renew(&mut self, memory: &mut Memory, obj: Obj) {
        work::spend(4);
        let Some(seed) = memory.peek(obj).map(|one| one.seed) else { return };
        let Ok(unknown) = self.rest_of(memory, obj) else { return };
        let seed = seed.map(|seed| self.another(memory, seed));
        let size = seed.map_or(0, |seed| self.eyes.here(self.about(seed).unit).size_of(self.about(seed).ty));
        let object = memory.change(obj).unwrap();
        object.looks += 1;
        (object.seed, object.was_written, object.recent) = (seed, true, None);
        object.pieces.clear();
        if object.access != Access::Alone {
            object.maybe.clear(); // others have all that anyway
        }
        match (seed, &mut object.rest) {
            (Some(seed), Rest::Every(_, elements)) => (*elements, object.was_written) = (seed, false),
            (Some(seed), Rest::Unset) if size > 0 => object.pieces.push(Piece { at: 0, size, val: Atom::Later(seed) }),
            (_, rest) => *rest = unknown,
        }
    }

    /// A loop changes it in a way that nobody follows. Whoever has it alone still does.
    pub fn blur(&mut self, memory: &mut Memory, obj: Obj) {
        let object = memory.change(obj).unwrap();
        if object.access != Access::Many {
            object.seed = None;
        }
        self.renew(memory, obj);
    }

    /// What somebody finds there who looks for the first time: if others had a turn, it isn't what was there at the beginning.
    fn found_now(&mut self, memory: &mut Memory, one: Source, access: Access) -> Source {
        if access == Access::Many && memory.turns > 0 || self.is_mixed_up(memory, one) { self.another(memory, one) } else { one }
    }

    fn is_mixed_up(&self, memory: &Memory, mut one: Source) -> bool {
        while let Some(above) = self.about(one).from.filter(|_| !memory.mixed_up.is_empty()) {
            if memory.mixed_up.contains(&above) {
                return true;
            }
            one = above;
        }
        false
    }

    /// Something else of the same type, at the same place. In an example it can be the same.
    fn another(&mut self, memory: &mut Memory, one: Source) -> Source {
        let About { unit, ty, from, .. } = *self.about(one);
        memory.unknowns += 1;
        let new = self.source(unit, ty, from, Way::Unknown(memory.unknowns, (unit, ty)));
        // After a fork, the step before it happens again with the same names. Then this one may be there already, and stands for nothing earlier
        if !matches!(self.about(one).way, Way::Unknown(number, _) if number >= memory.unknowns) {
            self.instead_of.insert(new, one);
        }
        new
    }

    fn origin_of(&self, source: Source) -> Origin {
        if self.about(source).is_unknown { Origin::Later } else { Origin::Before }
    }

    /// An address that many bytes further on.
    pub fn further(&mut self, memory: &mut Memory, from: Atom, more: u64) -> Res<Atom> {
        let more = self.terms.number(more as u128, 64);
        self.further_by(memory, from, more)
    }

    pub fn further_by(&mut self, memory: &mut Memory, from: Atom, more: Term) -> Res<Atom> {
        if self.terms.value(more) == Some(0) {
            return Ok(from);
        }
        Ok(match self.found_outside(from) {
            Atom::Ptr(obj, at) => Atom::Ptr(obj, self.terms.plus(at, more)),
            Atom::Num(at) => Atom::Num(self.terms.plus(at, more)),
            // Whoever goes back just as far has the function again
            Atom::Code(_) | Atom::Handed(_) | Atom::Later(_) | Atom::Junk => {
                self.lose_one(memory, from)?;
                Atom::Junk
            }
        })
    }

    /// Is one place in an object before the other one, or the same? Inside of it and at its end, that's up to how far they are from its beginning.
    /// A place before that or far behind it can be anywhere among the numbers, and then it matters whether these have a sign.
    pub fn is_before(&mut self, memory: &mut Memory, obj: Obj, a: Term, b: Term, or_same: bool, signed: bool) -> Res<Term> {
        let size = self.object(memory, obj)?.size;
        let has_order = !signed || self.terms.everywhere(size).high < 1 << 62; // no object begins behind 2^47
        let by_place = if or_same { self.terms.at_most(a, b, false) } else { self.terms.less(a, b, false) };
        let (a_is_in, b_is_in) = (self.is_in(memory, obj, a)?, self.is_in(memory, obj, b)?);
        let are_in = self.terms.and(a_is_in, b_is_in);
        if has_order && memory.facts.decide(&mut self.terms, are_in) == Some(true) {
            return Ok(by_place);
        }
        let base = self.base(memory, obj)?;
        let (a, b) = (self.terms.plus(base, a), self.terms.plus(base, b));
        let by_number = if or_same { self.terms.at_most(a, b, signed) } else { self.terms.less(a, b, signed) };
        Ok(if has_order { self.terms.make(Op::If, 1, &[are_in, by_place, by_number]) } else { by_number })
    }

    /// A place in the object, or its end.
    pub fn is_in(&mut self, memory: &Memory, obj: Obj, at: Term) -> Res<Term> {
        let size = self.object(memory, obj)?.size;
        Ok(self.terms.at_most(at, size, false))
    }

    /// Something without a size doesn't have to lie anywhere, so its address can be any number but 0.
    pub fn has_size(&self, memory: &Memory, obj: Obj) -> Res<bool> {
        Ok(self.terms.everywhere(self.object(memory, obj)?.size).low > 0)
    }

    /// Its room was given back, or the function that had it has ended.
    pub fn is_gone(&self, memory: &Memory, obj: Obj) -> bool {
        !obj.is_global() && memory.peek(obj).is_none()
    }

    /// The address is a multiple of this, also if there's nothing any more.
    pub fn align(&self, memory: &Memory, obj: Obj) -> u64 {
        let align = if obj.is_global() { self.globals[obj.at()].align } else { memory.objects[obj.at()].as_ref().map_or_else(|gone| *gone, |one| one.align) };
        align & align.wrapping_neg() // only as far as that's a power of two
    }

    /// The address of an object, as a number. Nobody knows it, except that it isn't 0. What's gone has left it behind.
    pub fn base(&mut self, memory: &mut Memory, obj: Obj) -> Res<Term> {
        let obj = self.same.get(&obj).copied().unwrap_or(obj);
        let align = self.align(memory, obj).max(1);
        if let Some(known) = self.bases.iter().find(|one| (one.obj, one.align) == (obj, align)) {
            return Ok(known.base);
        }
        // a multiple of its alignment: the lower bits are 0
        let least = if !self.is_gone(memory, obj) && self.has_size(memory, obj)? { 4096 / align.min(4096) } else { 1 };
        let count = self.terms.var(64, Range::from_to(least as u128, (1 << 47) / align as u128, 64));
        let Op::Var(var) = self.terms.node(count).op else { return give_up("has an odd address") };
        let by = self.terms.number(align as u128, 64);
        let base = self.terms.make(Op::Mul, 64, &[count, by]);
        self.bases.push(Base { obj, align, base, var });
        Ok(base)
    }
}

pub fn junk(kind: &Kind) -> Value {
    match kind {
        Kind::Many(all, _) => Value::Many(all.iter().map(|one| junk(&one.1)).collect()),
        // any other: nobody can work with that
        _ => Value::One(Atom::Junk),
    }
}

/// An address of this type is a multiple of that.
fn align_of(here: &Here, ty: TypeId) -> u64 {
    match &here.types()[ty.at()] {
        Type::Num { bits, .. } => Kind::Num(*bits).size().min(16),
        Type::Float { bits } => *bits as u64 / 8,
        Type::Address { .. } | Type::Code | Type::List { .. } => 8,
        Type::Array { item, .. } => align_of(here, *item),
        Type::Struct { fields, .. } => fields.iter().map(|one| align_of(here, one.ty)).max().unwrap_or(1),
        Type::Choice { cases, tag_bits, .. } => cases.iter().flat_map(|one| &one.fields).map(|one| align_of(here, one.ty)).max().unwrap_or(1).max(*tag_bits as u64 / 8),
        Type::Unknown { .. } => 1,
    }
}

/// How a number is written for people.
pub fn shown(value: u128, bits: u8, signed: bool, how: Shown) -> String {
    match how {
        Shown::Bool => (value != 0).to_string(),
        Shown::Letter => char::from_u32(value as u32).map_or(value.to_string(), |one| format!("{one:?}")),
        Shown::Number if signed => super::terms::signed(value, bits).to_string(),
        Shown::Number => value.to_string(),
    }
}

/// A place before the beginning of something is a number just below 2^64. From there, it must not go on at 0.
#[test]
fn steps_end_where_they_should() {
    let below = |far: u64| 0u64.wrapping_sub(far);
    assert_eq!(steps(below(12), below(8)).take(9).collect::<Vec<_>>(), [(below(12), 4)]);
    assert_eq!(steps(below(8), below(4)).take(9).collect::<Vec<_>>(), [(below(8), 4)]);
    assert_eq!(steps(below(7), below(1)).take(9).collect::<Vec<_>>(), [(below(7), 1), (below(6), 2), (below(4), 2), (below(2), 1)]);
    assert_eq!(steps(below(4), 4).take(9).collect::<Vec<_>>(), [(below(4), 4), (0, 4)]);
    assert_eq!(steps(3, 17).collect::<Vec<_>>(), [(3, 1), (4, 4), (8, 8), (16, 1)]);
}
