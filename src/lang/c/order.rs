//! C doesn't say what comes first in `minus(next(), next())`, and the compiler only shows one way. So where one side changes what the other one
//! looks at, nobody knows what comes out. Without optimizing, a register never lives longer than its expression: whatever two registers of the same
//! step come from has no order. A struct goes through a room that's no variable, and what's put in there counts for whatever is taken out.
//! What leaves no register behind shows in the text: see `sequence.rs`. The text doesn't show what a macro does, and the registers do.

use super::build::TOO_FAR;
use super::calls::THERE;
use super::lives::{For, Room};
use super::sequence::{Op, Tokens, halves};
use crate::core::form::{Block, BlockId, End, Function, Is, Jump, Kind, MORE_INPUTS, Place as Line, Reg, Step, Text, Unit, Val, What, Who};
use crate::core::needs::{vals_of, written};
use crate::core::program::lets_others_write;
use crate::core::words::Needs;
use crate::lang::{Does, Outside};
use rustc_hash::{FxHashMap, FxHashSet};
use std::cell::OnceCell;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

/// Any place that others can get at, too.
const ANYWHERE: &str = "*";
/// In front of the number of an own variable. Of the first kind, others have the address. `=3.8` is only the byte at 8 of it.
const SHARED: char = '%';
const OWN: char = '=';

/// What a part of the program looks at and changes, by the names of the globals.
#[derive(Clone, Default, Debug, PartialEq)]
struct Touches {
    reads: FxHashSet<Text>,
    writes: FxHashSet<Text>,
    calls: FxHashSet<Called>,
    /// Which of its own inputs it calls.
    handed: BTreeSet<usize>,
    /// Maybe nobody comes back from there: `exit`, `abort`, `for (;;)`.
    may_end: bool,
    needs: Needs,
    /// What only a list says. It may need that, and nobody can count on it.
    maybe: Needs,
    /// It calls a function with limits by itself.
    asks: bool,
    /// Other threads get on there, and may write wherever they can get to.
    waits: bool,
}

/// A call, as far as it matters who gets called.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct Called {
    name: Text,
    gets_address: bool,
    /// Functions that it gets, and as which input.
    hands: Vec<(usize, Code)>,
}

/// Which function an address leads to.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum Code {
    Known(Text),
    /// The input with this number of the function around it.
    Input(usize),
}

/// Is there more now? With `ANYWHERE`, nothing else counts that others can reach.
fn add_names(to: &mut FxHashSet<Text>, more: &FxHashSet<Text>) -> bool {
    let is_new = more.iter().any(|one| !to.contains(one) && (!to.contains(ANYWHERE) || one.starts_with(OWN)));
    if is_new {
        to.extend(more.iter().cloned());
        if to.contains(ANYWHERE) {
            to.retain(|one| &**one == ANYWHERE || one.starts_with(OWN));
        }
    }
    is_new
}

/// Two sides of an expression without an order.
struct Sides {
    function: usize,
    /// Everything that happens on both of them, as blocks and steps. What goes wrong on one side can already come of the other one.
    at: Vec<(usize, usize)>,
    each: [Touches; 2],
    /// It's all inside of this macro, and these words are its inputs.
    within: Option<Vec<Text>>,
    /// The text has no word where the compiler says that it happens, or the line is so long that the compiler says nothing.
    is_lost: bool,
}

/// The compiler says at which column of a line something stands, and a place has no room for that. So until a file is finished, it goes into the upper bits.
const LINE_BITS: u32 = 20;
/// The same for long lines, with this bit set: a file that has those has fewer of them. Beyond 65,535, the compiler says nothing itself.
const IS_LONG: u32 = 1 << 31;
const LONG_LINE_BITS: u32 = 15;

/// `!DILocation(line: 3, column: 5, ..`
pub fn add_columns(ir: &str) -> String {
    const BEGIN: &str = "!DILocation(line: ";
    let (mut all, mut from) = (String::with_capacity(ir.len() + ir.len() / 16), 0);
    for at in memchr::memmem::find_iter(ir.as_bytes(), BEGIN) {
        let number = |from: usize| ir[from..].split(|one: char| !one.is_ascii_digit()).next().unwrap_or("");
        let line = number(at + BEGIN.len());
        let end = at + BEGIN.len() + line.len();
        let column = ir[end..].strip_prefix(", column: ").map_or("", |_| number(end + ", column: ".len()));
        let (Ok(line), Ok(column)) = (line.parse::<u32>(), column.parse::<u32>()) else { continue };
        let both = if line < 1 << LINE_BITS && column < IS_LONG >> LINE_BITS {
            line | column << LINE_BITS
        } else if line < 1 << LONG_LINE_BITS && column < IS_LONG >> LONG_LINE_BITS {
            line | column << LONG_LINE_BITS | IS_LONG
        } else {
            continue;
        };
        all += &ir[from..at + BEGIN.len()];
        all += &both.to_string();
        from = end;
    }
    all + &ir[from..]
}

/// Lines are lines again.
pub fn drop_columns(unit: &mut Unit) {
    let clean = |one: &mut Line| one.line = column_of(*one).0;
    for block in unit.functions.iter_mut().flat_map(|one| &mut one.blocks) {
        block.steps.iter_mut().for_each(|one| clean(&mut one.place));
        if let End::Crash(place, _) = &mut block.end {
            clean(place);
        }
    }
}

/// What's to know about one file.
pub struct Order {
    all: Vec<(Text, Touches)>,
    sides: Vec<Sides>,
    /// Calls that hand over the same thing twice, although one of the inputs is `restrict`: function, block and step.
    twice: Vec<(usize, usize, usize)>,
    /// How many steps each block of each function has. Whoever puts one in later moves those behind it, and then nobody knows any more which ones were meant.
    steps: Vec<Vec<u32>>,
}

impl Touches {
    fn add(&mut self, other: &Touches) -> bool {
        self.calls.extend(other.calls.iter().cloned());
        let count = self.handed.len();
        self.handed.extend(&other.handed);
        let is_new = self.handed.len() > count || other.may_end && !self.may_end || other.waits && !self.waits || !self.needs.has(other.needs) || !self.maybe.has(other.maybe);
        self.goes_on(other);
        is_new | add_names(&mut self.reads, &other.reads) | add_names(&mut self.writes, &other.writes)
    }

    /// As long as nobody has looked at what the calls do.
    fn may_disturb(&self, other: &Touches) -> bool {
        let has_calls = |one: &Touches| !one.calls.is_empty() || !one.handed.is_empty();
        has_calls(self) && *other != Touches::default() || has_calls(other) && *self != Touches::default() || self.disturbs(other)
    }

    fn anything() -> Touches {
        let all = || FxHashSet::from_iter([ANYWHERE.into()]);
        Touches { reads: all(), writes: all(), may_end: true, needs: Needs::ALL, waits: true, ..Touches::default() }
    }

    fn goes_on(&mut self, other: &Touches) {
        self.may_end |= other.may_end;
        self.waits |= other.waits;
        self.needs |= other.needs;
        self.maybe |= other.maybe;
    }

    /// If this ends the program, does nobody see any more what's wrong with the other one, or what that needs?
    fn hides(&self, other: &Touches) -> bool {
        self.may_end && (other.asks || !self.needs.has(other.needs | other.maybe))
    }

    fn disturbs(&self, other: &Touches) -> bool {
        let is_anywhere = |a: &FxHashSet<Text>, b: &FxHashSet<Text>| a.contains(ANYWHERE) && b.iter().any(|one| !one.starts_with(OWN));
        let is_part = |a: &FxHashSet<Text>, b: &FxHashSet<Text>| a.iter().filter(|one| one.starts_with([SHARED, OWN])).any(|one| one.split_once('.').is_some_and(|one| b.contains(one.0)));
        let meet = |a: &FxHashSet<Text>, b: &FxHashSet<Text>| is_anywhere(a, b) || is_anywhere(b, a) || a.iter().any(|one| b.contains(one)) || is_part(a, b) || is_part(b, a);
        self.hides(other) || other.hides(self) || meet(&self.writes, &other.reads) || meet(&self.writes, &other.writes) || meet(&self.reads, &other.writes)
    }

    /// Can another thread change something while this one waits, and does the other side look at that, or write it?
    fn lets_others_disturb(&self, other: &Touches) -> bool {
        self.waits && other.reads.iter().chain(&other.writes).any(|one| !one.starts_with(OWN))
    }
}

/// Where an address leads.
#[derive(Clone, PartialEq)]
enum Place {
    /// To a variable of this function that nobody else has the address of.
    Own(Reg),
    Named(Text),
    Anywhere,
}

/// What the value in a register or a room comes from: numbers of `each`.
type Origins = FxHashMap<Reg, Rc<Vec<usize>>>;

/// So many things may happen in one expression. In a sum of more parts, each would have all of those before it with it.
const MOST_ORIGINS: usize = 2000;

/// So often may a block hand on what lies in a room. Each of them has all rooms that were filled before it.
const MOST_HANDED: usize = 10_000_000;

struct Walk<'a> {
    unit: &'a Unit,
    /// The step that each register comes from.
    made: FxHashMap<Reg, &'a What>,
    places: FxHashMap<Reg, Place>,
    /// Functions in registers.
    codes: FxHashMap<Reg, Code>,
    given: FxHashSet<Reg>,
    from: Origins,
    /// The rooms that are no variables, and what lies in them now.
    nameless: FxHashSet<Reg>,
    inside: Origins,
    each: Vec<Touches>,
    /// Where each of them happens.
    steps: Vec<(usize, usize)>,
    /// Numbers of `each` that the text shows, and whether they put something somewhere.
    shown: Vec<(usize, bool, Line)>,
    /// What stands behind the `...` of the next call, and whether there's an address in it.
    more: (Vec<Rc<Vec<usize>>>, bool),
    /// Nobody goes through one of its expressions, so anything in this function may come in any order.
    is_too_long: bool,
}

impl Order {
    /// `rooms`: what they are there for at the beginning of each function.
    /// `apart`: the inputs of each function that are `restrict`.
    pub fn of(unit: &Unit, rooms: &[(u32, Vec<Room>)], texts: &Texts, apart: &FxHashMap<&str, Vec<usize>>) -> Order {
        let (mut order, mut rooms) = (Order { all: vec![], sides: vec![], twice: vec![], steps: unit.functions.iter().map(steps_of).collect() }, rooms.iter());
        for (at, one) in unit.functions.iter().enumerate() {
            let made = one.blocks.iter().flat_map(|one| &one.steps).filter_map(|one| Some((written(&one.what)?, &one.what))).collect();
            let mut walk = Walk { unit, made, places: FxHashMap::default(), codes: FxHashMap::default(), given: FxHashSet::default(), from: Origins::default(), nameless: FxHashSet::default(), inside: Origins::default(), each: vec![], steps: vec![], shown: vec![], more: Default::default(), is_too_long: false };
            walk.follow_addresses(one, rooms.next().map_or(&[], |one| &one.1));
            walk.follow_codes(one);
            order.twice.extend(walk.twice(one, apart).into_iter().map(|(block, step)| (at, block, step)));
            order.all.push((unit.name(one.symbol).clone(), walk.go(one, at, &mut order.sides)));
            if one.is_ours && walk.shown.len() > 1 {
                walk.as_shown(texts.of(one.place.file), one, at, &mut order.sides);
            }
        }
        order
    }
}

fn steps_of(function: &Function) -> Vec<u32> {
    function.blocks.iter().map(|one| one.steps.len() as u32).collect()
}

/// The words of each file, once somebody asks for them.
pub struct Texts<'a> {
    files: &'a [(PathBuf, OnceCell<String>)],
    all: Vec<OnceCell<Tokens<'a>>>,
}

impl<'a> Texts<'a> {
    /// `files`: as the unit names them, and still empty.
    pub fn new(files: &'a [(PathBuf, OnceCell<String>)]) -> Self {
        Texts { files, all: files.iter().map(|_| OnceCell::new()).collect() }
    }

    pub fn of(&self, file: u32) -> &Tokens<'a> {
        let (path, text) = &self.files[file as usize];
        self.all[file as usize].get_or_init(|| Tokens::of(text.get_or_init(|| String::from_utf8_lossy(&super::text_of(path).0).into_owned())))
    }
}

/// The word where this happens, as long as the columns are still there.
pub fn find(tokens: &Tokens, place: Line) -> Option<usize> {
    let (line, column) = column_of(place);
    tokens.find(line, column)
}

/// The line, and the column as long as it's still there.
pub fn column_of(place: Line) -> (u32, u32) {
    let (both, bits) = if place.line & IS_LONG == 0 { (place.line, LINE_BITS) } else { (place.line - IS_LONG, LONG_LINE_BITS) };
    (both & ((1 << bits) - 1), both >> bits)
}

pub fn jumps(end: &End) -> Vec<&Jump> {
    match end {
        End::Goto(jump) => vec![jump],
        End::If { yes, no, .. } => vec![yes, no],
        End::Switch { cases, other, .. } => cases.iter().map(|one| &one.1).chain([other]).collect(),
        _ => vec![],
    }
}

/// All blocks that somebody gets to. Each one comes behind those that lead to it, apart from loops.
pub fn in_order(function: &Function) -> Vec<usize> {
    all_in_order(function, vec![0])
}

/// The same with all blocks that somebody gets to from one of these.
fn all_in_order(function: &Function, begin: Vec<usize>) -> Vec<usize> {
    let (mut seen, mut found) = (vec![false; function.blocks.len()], vec![]);
    let mut todo: Vec<(usize, bool)> = begin.into_iter().map(|one| (one, false)).collect();
    while let Some((block, is_done)) = todo.pop() {
        if is_done {
            found.push(block);
        } else if !std::mem::replace(&mut seen[block], true) {
            todo.push((block, true));
            todo.extend(jumps(&function.blocks[block].end).iter().map(|one| (one.to.at(), false)));
        }
    }
    found.reverse();
    found
}

/// Which blocks each way to a block goes through.
pub struct Ways {
    /// When a walk through the tree of those gets to each block, and when it has been everywhere behind it. Nothing if nobody gets there.
    spans: Vec<Option<(usize, usize)>>,
}

impl Ways {
    pub fn of(function: &Function) -> Ways {
        const NONE: usize = usize::MAX;
        let order = in_order(function);
        let place: FxHashMap<usize, usize> = order.iter().enumerate().map(|one| (*one.1, one.0)).collect();
        let mut from = vec![vec![]; order.len()];
        for (at, one) in order.iter().enumerate() {
            jumps(&function.blocks[*one].end).iter().for_each(|one| from[place[&one.to.at()]].push(at));
        }
        // The nearest one that all ways go through. In `order`, it always stands in front
        let mut above = vec![NONE; order.len()];
        above[0] = 0;
        let mut has_more = true;
        while std::mem::take(&mut has_more) {
            for at in 1..order.len() {
                let meet = |mut a: usize, mut b: usize| {
                    while a != b {
                        (a, b) = if a > b { (above[a], b) } else { (a, above[b]) };
                    }
                    a
                };
                let new = from[at].iter().copied().filter(|one| above[*one] != NONE).reduce(meet).unwrap_or(NONE);
                has_more |= std::mem::replace(&mut above[at], new) != new;
            }
        }
        let mut below = vec![vec![]; order.len()];
        (1..order.len()).for_each(|at| below[above[at]].push(at));
        let (mut spans, mut now, mut todo) = (vec![None; function.blocks.len()], 0, vec![(0, false)]);
        while let Some((at, is_done)) = todo.pop() {
            if is_done {
                spans[order[at]] = spans[order[at]].map(|one: (usize, usize)| (one.0, now));
            } else {
                now += 1;
                spans[order[at]] = Some((now, now));
                todo.push((at, true));
                todo.extend(below[at].iter().map(|one| (*one, false)));
            }
        }
        Ways { spans }
    }

    /// Has every way to this step gone through that one? Both are a block and a place in there.
    pub fn comes_first(&self, one: (usize, usize), then: (usize, usize)) -> bool {
        match (self.spans[one.0], self.spans[then.0]) {
            _ if one.0 == then.0 => one.1 < then.1,
            (_, None) => true,
            (None, _) => false,
            (Some(one), Some(then)) => one.0 < then.0 && then.0 <= one.1,
        }
    }
}

fn join(a: &Rc<Vec<usize>>, b: &Rc<Vec<usize>>) -> Rc<Vec<usize>> {
    match (a.is_empty(), b.is_empty()) {
        (_, true) => a.clone(),
        (true, _) => b.clone(),
        _ => Rc::new(a.iter().chain(b.iter()).copied().collect::<BTreeSet<_>>().into_iter().collect()),
    }
}

fn add_origins(all: &mut Origins, reg: Reg, more: &Rc<Vec<usize>>) {
    let one = all.entry(reg).or_default();
    *one = join(one, more);
}

impl Walk<'_> {
    fn place(&self, val: &Val) -> Place {
        match val {
            Val::Sym(name, _) => Place::Named(self.unit.name(*name).clone()),
            Val::Reg(one) => self.places.get(one).cloned().unwrap_or(Place::Anywhere),
            _ => Place::Anywhere,
        }
    }

    fn follow_addresses(&mut self, function: &Function, rooms: &[Room]) {
        let first = function.blocks[0].steps.iter().map_while(|one| if let What::Room { to, .. } = one.what { Some(to) } else { None });
        let variables: FxHashSet<Reg> = std::iter::zip(first, rooms).filter(|one| matches!(one.1.is, For::Variable | For::Const)).map(|one| one.0).collect();
        let steps = || function.blocks.iter().flat_map(|one| &one.steps);
        let jumps = || function.blocks.iter().flat_map(|one| jumps(&one.end)).flat_map(|one| std::iter::zip(&function.blocks[one.to.at()].params, &one.with));
        // An address that goes through a loop still leads to the same variable, if all that come in there do. `later`: nobody knows yet
        let mut later: FxHashSet<Reg> = jumps().filter(|one| one.0.1 == Kind::Address).map(|one| one.0.0).chain(steps().filter_map(|one| if let What::Move { to, .. } | What::Turn { to, .. } | What::Math { to, .. } = one.what { Some(to) } else { None })).collect();
        let mut has_more = true;
        while std::mem::take(&mut has_more) {
            let moves = steps().filter_map(|one| match &one.what {
                What::Room { to, .. } => Some((*to, None)),
                // As a number, it's still the same address: whoever compares two of them does that with numbers, or asks whether it's a multiple of 4
                What::Math { to, a, b: Val::Num(..), .. } => Some((*to, Some(a))),
                What::Math { to, .. } => Some((*to, Some(&Val::Num(0, 1)))),
                What::Move { to, from, .. } | What::Turn { to, a: from, .. } => Some((*to, Some(from))),
                _ => None,
            });
            for (to, from) in moves.chain(jumps().filter(|one| one.0.1 == Kind::Address).map(|one| (one.0.0, Some(one.1)))) {
                if matches!(from, Some(Val::Reg(from)) if later.contains(from)) {
                    continue;
                }
                let new = from.map_or(Place::Own(to), |from| self.place(from));
                later.remove(&to);
                let is_other = self.places.get(&to).is_some_and(|old| *old != new && *old != Place::Anywhere);
                if is_other || !self.places.contains_key(&to) {
                    self.places.insert(to, if is_other { Place::Anywhere } else { new });
                    has_more = true;
                }
            }
        }
        for step in steps() {
            match &step.what {
                What::Room { to, size, .. } => {
                    if matches!(size, Val::Num(..)) && !variables.contains(to) {
                        self.nameless.insert(*to);
                    }
                }
                What::Move { by, .. } => by.iter().for_each(|one| self.give(&one.0)),
                What::Load { .. } | What::Fill { .. } | What::Copy { .. } | What::Compare { .. } | What::Turn { .. } | What::Math { b: Val::Num(..), .. } => {}
                What::Store { val, .. } => self.give(val),
                other => vals_of(other, &mut |val| self.give(val)),
            }
        }
        for block in &function.blocks {
            if let End::Give(Some(val)) = &block.end {
                self.give(val);
            }
        }
        for ((to, _), val) in jumps() {
            if self.place(&Val::Reg(*to)) != self.place(val) {
                self.give(val);
            }
        }
    }

    /// A variable that gets a value once, and that nobody else can reach, is as good as that value.
    fn follow_codes(&mut self, function: &Function) {
        let steps = || function.blocks.iter().flat_map(|one| &one.steps);
        let mut put: FxHashMap<Reg, Option<&Val>> = FxHashMap::default();
        for step in steps() {
            let (at, val) = match &step.what {
                What::Store { at, val, kind: Kind::Address, .. } => (at, Some(val)),
                What::Fill { byte: Val::Undefined(_), .. } => continue,
                What::Store { at, .. } | What::Fill { at, .. } | What::Copy { to: at, .. } => (at, None),
                _ => continue,
            };
            if let Place::Own(room) = self.place(at) {
                put.entry(room).and_modify(|one| *one = None).or_insert(val.filter(|_| *at == Val::Reg(room)));
            }
        }
        for (at, one) in function.params.iter().enumerate() {
            self.codes.insert(one.0, Code::Input(at));
        }
        for step in steps() {
            if let What::Load { to, kind: Kind::Address, at: Val::Reg(room), .. } = &step.what
                && !self.given.contains(room)
                && let Some(code) = put.get(room).copied().flatten().and_then(|one| self.code(one))
            {
                self.codes.insert(*to, code);
            }
        }
    }

    /// The calls that hand over the same thing twice, although one of the inputs is `restrict`.
    fn twice(&self, function: &Function, apart: &FxHashMap<&str, Vec<usize>>) -> Vec<(usize, usize)> {
        let is_twice = |what: &What| {
            let What::Call { who: Who::Known(name), args, .. } = what else { return false };
            let Some(apart) = apart.get(self.unit.name(*name).split('@').next().unwrap_or("")) else { return false };
            let begins: Vec<_> = args.iter().map(|one| self.begin(&one.0).filter(|_| one.1 == Kind::Address)).collect();
            apart.iter().any(|at| begins.get(*at).is_some_and(|one| one.is_some() && begins.iter().filter(|other| *other == one).count() > 1))
        };
        let steps = function.blocks.iter().enumerate().flat_map(|(at, one)| one.steps.iter().enumerate().map(move |one| ((at, one.0), &one.1.what)));
        steps.filter(|one| is_twice(one.1)).map(|one| one.0).collect()
    }

    /// What this address is made from, and whether that lies in there or is the place itself.
    fn begin(&self, val: &Val) -> Option<(Val, bool)> {
        match val {
            Val::Sym(name, _) => Some((Val::Sym(*name, 0), false)),
            Val::Reg(reg) => match self.made.get(reg) {
                Some(What::Move { from, .. }) => self.begin(from),
                Some(What::Turn { a, .. }) => self.begin(a),
                Some(What::Load { at, .. }) => Some((self.begin(at).filter(|one| !one.1)?.0, true)),
                _ => Some((val.clone(), false)),
            },
            _ => None,
        }
    }

    fn code(&self, val: &Val) -> Option<Code> {
        match val {
            Val::Reg(one) => self.codes.get(one).cloned(),
            Val::Sym(name, 0) if !matches!(self.unit.symbols[name.at()].is, Is::Global(_)) => Some(Code::Known(self.unit.name(*name).clone())),
            _ => None,
        }
    }

    fn give(&mut self, val: &Val) {
        if let Val::Many(all) = val {
            all.iter().for_each(|one| self.give(one));
        }
        if let Place::Own(one) = self.place(val) {
            self.given.insert(one);
        }
    }

    /// What lies there, with so many bytes. Nothing if it can't matter.
    fn names(&self, at: &Val, size: Option<u64>) -> Vec<Text> {
        match self.place(at) {
            Place::Own(one) if self.nameless.contains(&one) => vec![],
            Place::Own(one) => {
                let name = format!("{}{one:?}", if self.given.contains(&one) { SHARED } else { OWN });
                match (self.far(at), size) {
                    (Some(far), Some(size @ 0..=64)) => (far..far + size as i64).map(|one| format!("{name}.{one}").into()).collect(),
                    _ => vec![name.into()],
                }
            }
            Place::Named(name) => {
                let is_fixed = self.unit.globals.iter().any(|one| one.is_constant && *self.unit.name(one.symbol) == name);
                if is_fixed || matches!(&*name, "stdin" | "stdout" | "stderr") { vec![] } else { vec![name] }
            }
            Place::Anywhere => vec![ANYWHERE.into()],
        }
    }

    /// How far this address lies behind the beginning of its variable, if the text says it.
    fn far(&self, at: &Val) -> Option<i64> {
        let Val::Reg(reg) = at else { return None };
        match self.made.get(reg)? {
            What::Room { .. } => Some(0),
            What::Move { from, plus, by, .. } if by.is_empty() => self.far(from)?.checked_add(*plus),
            _ => None,
        }
    }

    fn behind(&self, val: &Val) -> Rc<Vec<usize>> {
        let none = Rc::default();
        match val {
            Val::Reg(reg) => {
                let inside = if let Place::Own(room) = self.place(val) { self.inside.get(&room) } else { None };
                join(self.from.get(reg).unwrap_or(&none), inside.unwrap_or(&none))
            }
            // A sum goes together with whether it was too big
            Val::Many(all) => all.iter().fold(none, |all, one| join(&all, &self.behind(one))),
            _ => none,
        }
    }

    /// Finds all sides, and says what the function touches as a whole.
    fn go(&mut self, function: &Function, at: usize, sides: &mut Vec<Sides>) -> Touches {
        let (blocks, mut order) = (&function.blocks, in_order(function));
        // Behind `(exit(0), 1)`, clang goes on in a block that nobody gets to, and that can be the other side of a `+`
        let count = order.len();
        order.extend(all_in_order(function, (0..blocks.len()).collect()).into_iter().filter(|one| !order.contains(one)).collect::<Vec<_>>());
        let is_reached: FxHashSet<usize> = order[..count].iter().copied().collect();
        // What happens on the way to `exit` makes no difference for whoever calls this, apart from that
        let mut comes_back = vec![false; blocks.len()];
        let mut has_more = true;
        while std::mem::take(&mut has_more) {
            for &one in order.iter().rev().filter(|one| matches!(blocks[**one].end, End::Give(_)) || !jumps(&blocks[**one].end).is_empty()) {
                let is_so = matches!(blocks[one].end, End::Give(_)) || jumps(&blocks[one].end).iter().any(|one| comes_back[one.to.at()]);
                has_more |= is_so && !std::mem::replace(&mut comes_back[one], is_so);
            }
        }
        // Where the first one stands that leads to each of them
        let place: FxHashMap<usize, usize> = order.iter().enumerate().map(|one| (*one.1, one.0)).collect();
        let mut first: Vec<usize> = (0..order.len()).collect();
        for (from, one) in order.iter().enumerate() {
            jumps(&blocks[*one].end).iter().for_each(|one| first[place[&one.to.at()]] = first[place[&one.to.at()]].min(from));
        }
        let mut whole = Touches { may_end: !comes_back[0] || is_reached.iter().any(|one| matches!(blocks[*one].end, End::Crash(..))), ..Touches::default() };
        let (mut inside, mut handed) = (vec![Origins::default(); order.len()], 0);
        for (now, &block) in order.iter().enumerate() {
            if self.is_too_long {
                break;
            }
            self.inside = std::mem::take(&mut inside[now]);
            if !blocks[block].params.is_empty() {
                // Whether `next()` runs at all in `next() && days(1)` says something as well. So what's asked on all ways counts, back to where they part
                let mut begin = first[now];
                for at in (0..now).rev() {
                    if at <= begin {
                        break;
                    }
                    begin = begin.min(first[at]);
                }
                let asked = order[begin..now].iter().filter_map(|one| if let End::If { when: on, .. } | End::Switch { on, .. } = &blocks[*one].end { Some(self.behind(on)) } else { None });
                let asked: Rc<Vec<usize>> = Rc::new(asked.flat_map(|one| one.iter().copied().collect::<Vec<_>>()).collect::<BTreeSet<_>>().into_iter().collect());
                self.is_too_long |= asked.len() > MOST_ORIGINS;
                blocks[block].params.iter().for_each(|one| add_origins(&mut self.from, one.0, &asked));
            }
            let before = self.each.len();
            for (step, one) in blocks[block].steps.iter().enumerate() {
                self.step(one, (block, step), |at_, each| sides.push(Sides { function: at, at: at_, each, within: None, is_lost: false }));
            }
            if matches!(blocks[block].end, End::Crash(..)) && let Some(last) = self.each[before..].iter_mut().rfind(|one| !one.calls.is_empty()) {
                last.may_end = true;
            }
            if comes_back[block] && is_reached.contains(&block) {
                self.each[before..].iter().for_each(|one| _ = whole.add(one));
            }
            for jump in jumps(&blocks[block].end) {
                for ((reg, _), val) in std::iter::zip(&blocks[jump.to.at()].params, &jump.with) {
                    let new = self.behind(val);
                    add_origins(&mut self.from, *reg, &new);
                }
                self.inside.iter().for_each(|one| add_origins(&mut inside[place[&jump.to.at()]], *one.0, one.1));
                handed += self.inside.len();
            }
            self.is_too_long |= handed > MOST_HANDED;
        }
        if self.is_too_long {
            let begins = function.blocks.iter().enumerate().filter(|one| !one.1.steps.is_empty()).map(|one| (one.0, 0)).collect();
            sides.push(Sides { function: at, at: begins, each: [Touches::anything(), Touches::anything()], within: None, is_lost: false });
            return Touches::anything();
        }
        // Its variables are gone behind it
        [&mut whole.reads, &mut whole.writes].into_iter().for_each(|one| one.retain(|one| !one.starts_with([SHARED, OWN])));
        whole
    }

    /// Everything without an order that only the text shows.
    fn as_shown(&self, tokens: &Tokens, one: &Function, function: usize, sides: &mut Vec<Sides>) {
        // What a function gets goes into its variables before anything else happens, and only that has no place
        let inputs = self.shown.iter().take_while(|one| column_of(one.2) == (0, 0) && self.steps[one.0].0 == 0).count();
        let shown = &self.shown[inputs..];
        let mut put = |a: &[&Op<usize>], b: &[&Op<usize>], within: Option<Vec<Text>>, is_lost: bool| {
            let of = |all: &[&Op<usize>]| {
                let mut touches = Touches::default();
                all.iter().for_each(|one| _ = touches.add(&self.each[one.about]));
                touches
            };
            let each = [of(a), of(b)];
            if each[0].may_disturb(&each[1]) {
                sides.push(Sides { function, at: a.iter().chain(b).map(|one| self.steps[one.about]).collect(), each, within, is_lost });
            }
        };
        let word = |place: Line| find(tokens, place).filter(|_| place.file == one.place.file);
        let ops: Option<Vec<Op<usize>>> = shown.iter().map(|one| Some(Op { token: word(one.2)?, is_store: one.1, about: one.0 })).collect();
        let Some(mut ops) = ops else {
            // Where one of them should be, this text has no word. So it isn't what the compiler has seen, and anything may come first
            let ops: Vec<Op<usize>> = shown.iter().map(|one| Op { token: 0, is_store: one.1, about: one.0 }).collect();
            return halves(&ops.iter().collect::<Vec<_>>(), &mut |a, b| put(a, b, None, true));
        };
        ops.sort_by_key(|one| one.token);
        tokens.sides(&ops, &mut |a, b| put(a, b, None, false));
        // All that a macro does stands at its name
        for same in ops.chunk_by(|a, b| a.token == b.token).filter(|one| one.len() > 1) {
            let Some(name) = tokens.word(same[0].token) else { continue };
            let inputs = tokens.inputs(same[0].token);
            let within = (!tokens.is_quiet(inputs.clone())).then(|| std::iter::once(name).chain(inputs.filter_map(|at| tokens.word(at))).map(Into::into).collect::<Vec<Text>>());
            halves(&same.iter().collect::<Vec<_>>(), &mut |a, b| put(a, b, within.clone(), false));
        }
    }

    /// Finds the registers on the way from what lay at this place to this one, if it's made from that. Is it?
    fn made_from(&self, place: &Val, reg: Reg, found: &mut Vec<Reg>) -> bool {
        let Some(what) = self.made.get(&reg).filter(|_| !found.contains(&reg)) else { return false };
        let mut is_so = matches!(what, What::Load { at, .. } if at == place);
        if !matches!(what, What::Load { .. } | What::Call { .. }) {
            vals_of(what, &mut |val| {
                // A sum goes together with whether it was too big
                let all = if let Val::Many(all) = val { &all[..] } else { std::slice::from_ref(val) };
                all.iter().for_each(|val| is_so |= matches!(val, Val::Reg(one) if self.made_from(place, *one, found)));
            });
        }
        found.extend(is_so.then_some(reg));
        is_so
    }

    fn step(&mut self, step: &Step, here: (usize, usize), mut found: impl FnMut(Vec<(usize, usize)>, [Touches; 2])) {
        if self.is_too_long {
            return;
        }
        let (mut parts, mut has_address) = std::mem::take(&mut self.more);
        vals_of(&step.what, &mut |val| parts.push(self.behind(val)));
        parts.retain(|one| !one.is_empty());
        if let What::Call { who, args, .. } = &step.what {
            has_address |= args.iter().any(|one| one.1 == Kind::Address);
            if matches!(who, Who::Known(name) if self.unit.name(*name).starts_with(MORE_INPUTS)) {
                // They belong to the call right behind it
                self.more = (parts, has_address);
                return;
            }
        }
        for (at, one) in parts.iter().enumerate() {
            for other in &parts[..at] {
                let only = |all: &[usize], not: &[usize]| {
                    let mut touches = Touches::default();
                    all.iter().filter(|one| not.binary_search(one).is_err()).for_each(|one| _ = touches.add(&self.each[*one]));
                    touches
                };
                let both = [only(one, other), only(other, one)];
                if both.iter().all(|one| *one != Touches::default()) {
                    found(one.iter().chain(other.iter()).map(|one| self.steps[*one]).chain([here]).collect(), both);
                }
            }
        }
        if matches!(&step.what, What::Call { who: Who::Known(name), .. } if **self.unit.name(*name) == *THERE) {
            return;
        }
        let mut new = Touches::default();
        let known = |size: &Val| if let Val::Num(size, _) = size { u64::try_from(*size).ok() } else { None };
        match &step.what {
            What::Load { at, kind, .. } => new.reads.extend(self.names(at, Some(kind.size()))),
            What::Store { at, kind, .. } => new.writes.extend(self.names(at, Some(kind.size()))),
            What::Fill { at, size, .. } => new.writes.extend(self.names(at, known(size))),
            What::Copy { to, from, size, .. } => {
                new.reads.extend(self.names(from, known(size)));
                new.writes.extend(self.names(to, known(size)));
            }
            What::Call { who, args, .. } => {
                let who = match who {
                    Who::Known(name) => Some(Code::Known(self.unit.name(*name).clone())),
                    Who::Value(val) => self.code(val),
                };
                match who {
                    Some(Code::Known(name)) => {
                        let hands = args.iter().enumerate().filter(|one| one.1.1 == Kind::Address).filter_map(|one| Some((one.0, self.code(&one.1.0)?))).collect();
                        new.calls.insert(Called { name, gets_address: has_address, hands });
                    }
                    Some(Code::Input(at)) => _ = new.handed.insert(at),
                    None => new = Touches::anything(),
                }
            }
            What::Unknown { is_harmless: false, .. } => new = Touches::anything(),
            _ => {}
        }
        let mut all = parts.iter().fold(Rc::default(), |all, one| join(&all, one));
        if all.len() > MOST_ORIGINS {
            self.is_too_long = true;
            return;
        }
        if new != Touches::default() {
            all = join(&all, &Rc::new(vec![self.each.len()]));
            // What's added to a call stands at the same word, and isn't in the text. A variable that begins or ends isn't either
            let is_added = match &step.what {
                What::Call { who: Who::Known(name), .. } => self.unit.name(*name).starts_with("holds.") || self.unit.name(*name).starts_with("__holds_"),
                What::Fill { byte: Val::Undefined(_), .. } => true,
                _ => false,
            };
            if !is_added {
                self.shown.push((self.each.len(), matches!(step.what, What::Store { .. } | What::Fill { .. } | What::Copy { .. }), step.place));
            }
            self.each.push(new);
            self.steps.push(here);
        }
        let mut puts = |one: &Val| {
            if let Place::Own(room) = self.place(one)
                && self.nameless.contains(&room)
            {
                self.inside.insert(room, all.clone());
            }
        };
        match &step.what {
            What::Store { at, .. } | What::Copy { to: at, .. } => puts(at),
            What::Call { args, .. } => args.iter().for_each(|one| puts(&one.0)),
            _ => {}
        }
        if let What::Store { at, val: Val::Reg(one), .. } = &step.what {
            // `++n` as a part of something else. With `n++`, that's what it was before
            let mut before = vec![];
            self.made_from(at, *one, &mut before);
            before.iter().for_each(|one| add_origins(&mut self.from, *one, &all));
            // The address of a variable is the same register everywhere. With `p = &x`, only the text shows where it's what the `=` gives
            if !matches!(self.made.get(one), Some(What::Room { .. })) || column_of(step.place).1 == 0 {
                self.from.insert(*one, all);
            }
        } else if let Some(to) = written(&step.what) {
            self.from.insert(to, all);
        }
    }
}

/// `library.c` says what they do, and it's only reading.
const ONLY_READ: &str = "strlen strnlen strcmp strncmp strchr strrchr memchr strdup strndup __holds_looks __holds_looks_there";

/// What a call to the outside touches.
fn from_outside(name: &str, gets_address: bool, (outside, at_most): Known) -> Touches {
    let needs = outside.get(name).filter(|one| one.open.is_none()).map_or(Needs::ALL, |one| one.needs);
    let (reads, writes) = match outside.get(name) {
        None => (true, true),
        Some(one) if one.calls_handed() => (gets_address, gets_address),
        Some(one) => match one.does {
            Does::Anything if ONLY_READ.split_whitespace().any(|one| one == name) => (gets_address, false),
            Does::Anything | Does::Resizes { .. } | Does::Frees(_) => (gets_address, gets_address),
            Does::Answers | Does::ComparesBytes => (gets_address, false),
            _ => (false, false),
        },
    };
    let some = |is_so: bool| is_so.then(|| ANYWHERE.into()).into_iter().collect();
    let has = |is_so: &dyn Fn(&Outside) -> bool| outside.get(name).is_none_or(is_so);
    Touches { reads: some(reads), writes: some(writes), may_end: has(&|one| matches!(one.does, Does::Ends)), waits: has(&|one| lets_others_write(name, one)), needs, maybe: at_most.get(name).copied().unwrap_or_default(), ..Touches::default() }
}

/// What's known about the library, and what its functions could need by the list (`listed::at_most`).
type Known<'a> = (&'a FxHashMap<Text, Outside>, &'a FxHashMap<Text, Needs>);

/// What each function touches with everything below it.
struct Whole<'a> {
    /// The functions with limits.
    limited: &'a FxHashSet<&'a str>,
    numbers: FxHashMap<&'a Text, usize>,
    all: Vec<Touches>,
    outside: Known<'a>,
    /// Functions of the library that somebody calls here. One program may have its own `read`, and the other one beside it takes the library's.
    theirs: FxHashSet<Text>,
}

impl<'a> Whole<'a> {
    fn of(units: &[Arc<Unit>], orders: &'a [&Order], outside: Known<'a>, limited: &'a FxHashSet<&'a str>) -> Self {
        let named = units.iter().flat_map(|one| &one.symbols).filter(|one| one.is == Is::Elsewhere).filter_map(|one| one.name.split('@').next());
        let theirs = named.filter(|one| outside.0.contains_key(*one)).map(Text::from).collect();
        // What stays the same while this goes round: who calls whom, and what's handed on
        let mut calls: Vec<FxHashSet<Called>> = vec![];
        let mut whole = Whole { numbers: FxHashMap::default(), all: vec![], outside, limited, theirs };
        // Two of the same name can only be told apart by the linker, so both count
        for (name, touches) in orders.iter().flat_map(|one| &one.all) {
            let new = whole.all.len();
            let at = *whole.numbers.entry(name).or_insert(new);
            if at == new {
                whole.all.push(Touches::default());
            }
            whole.all[at].add(touches);
        }
        let mut callers = vec![vec![]; whole.all.len()];
        for at in 0..whole.all.len() {
            calls.push(std::mem::take(&mut whole.all[at].calls));
            for one in &calls[at] {
                let hands = one.hands.iter().filter_map(|one| if let Code::Known(name) = &one.1 { Some(name) } else { None });
                hands.chain([&one.name]).filter_map(|one| whole.numbers.get(one)).for_each(|below| callers[*below].push(at));
            }
        }
        let (mut todo, mut waits): (Vec<usize>, Vec<bool>) = ((0..whole.all.len()).collect(), vec![true; whole.all.len()]);
        while let Some(at) = todo.pop() {
            waits[at] = false;
            let mut new = Touches::default();
            calls[at].iter().for_each(|one| whole.call(one, &mut new));
            if whole.all[at].add(&new) {
                todo.extend(callers[at].iter().filter(|one| !std::mem::replace(&mut waits[**one], true)));
            }
        }
        whole
    }

    /// Adds what a call does. Its own inputs stay `handed`.
    fn call(&self, one: &Called, to: &mut Touches) {
        let below = self.numbers.get(&one.name);
        if below.is_none() || self.theirs.contains(&one.name) {
            to.add(&from_outside(&one.name, one.gets_address, self.outside));
        }
        let Some(&below) = below else { return };
        let below = &self.all[below];
        add_names(&mut to.reads, &below.reads);
        add_names(&mut to.writes, &below.writes);
        to.goes_on(below);
        for at in &below.handed {
            match one.hands.iter().find(|one| one.0 == *at).map(|one| &one.1) {
                Some(Code::Input(own)) => _ = to.handed.insert(*own),
                // What that one gets handed itself, nobody follows
                Some(Code::Known(name)) if let Some(&code) = self.numbers.get(name) && self.all[code].handed.is_empty() && !self.theirs.contains(name) => _ = to.add(&self.all[code]),
                Some(Code::Known(name)) if !self.numbers.contains_key(name) => _ = to.add(&from_outside(name, true, self.outside)),
                _ => _ = to.add(&Touches::anything()),
            }
        }
    }

    /// With what those touch that it calls.
    fn resolved(&self, one: &Touches) -> Touches {
        let mut found = one.clone();
        one.calls.iter().for_each(|one| self.call(one, &mut found));
        found.asks = one.calls.iter().any(|one| self.limited.contains(one.name.split('@').next().unwrap_or("")));
        // Nobody knows with what the function around it gets called
        if !found.handed.is_empty() {
            found.add(&Touches::anything());
        }
        found
    }
}

const TWICE: &str = "hands over the same thing twice, and with `restrict`, compilers count on nobody doing that";
const WHY: &str = "nobody knows what comes first here, and one changes what the other one looks at";
const LOST: &str = "nobody can find this in the text of its line, so nobody knows what comes first there";

/// What's wrong with a step. Of two, the first one of these counts.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Doubt {
    Order,
    Lost,
    Twice,
    /// Others get on around it, whoever comes first.
    Others,
}

/// Marks all places where the order makes a difference.
/// `limited`: the functions with limits. `quiet`: macros in which something leaves no value behind, and those that mix such things with others.
pub fn mark(units: &mut [Arc<Unit>], orders: &[&Order], outside: Known, quiet: &[FxHashSet<&str>; 2], limited: &FxHashSet<&str>) {
    if orders.iter().all(|one| one.sides.is_empty() && one.twice.is_empty()) {
        return;
    }
    let all = Whole::of(units, orders, outside, limited);
    for (unit, order) in std::iter::zip(units, orders) {
        let has_doubts = order.sides.iter().map(|one| one.function).chain(order.twice.iter().map(|one| one.0)).collect::<BTreeSet<usize>>();
        let has_moved: FxHashSet<usize> = has_doubts.into_iter().filter(|one| unit.functions.get(*one).is_none_or(|function| order.steps[*one] != steps_of(function))).collect();
        for function in &has_moved {
            Arc::make_mut(unit).functions.get_mut(*function).into_iter().for_each(|one| super::unknown_inside(one, WHY));
        }
        let doubt_of = |one: &Sides| {
            let is_one = one.within.as_ref().is_none_or(|all| quiet[1].contains(&*all[0]) || all[1..].iter().any(|one| quiet[0].contains(&**one)));
            let [a, b] = is_one.then(|| one.each.each_ref().map(|one| all.resolved(one)))?;
            if a.disturbs(&b) { Some(if one.is_lost { Doubt::Lost } else { Doubt::Order }) } else { (a.lets_others_disturb(&b) || b.lets_others_disturb(&a)).then_some(Doubt::Others) }
        };
        let of_sides = order.sides.iter().filter(|one| !has_moved.contains(&one.function)).filter_map(|one| Some((one, doubt_of(one)?)));
        let mut found: Vec<((usize, usize, usize), Doubt)> = of_sides.flat_map(|(one, what)| one.at.iter().map(move |at| ((one.function, at.0, at.1), what))).collect();
        // If nobody writes there, it can be the same one
        let writes = |name: &Text| all.numbers.get(name).is_some_and(|one| !all.resolved(&all.all[*one]).writes.is_empty());
        let is_changed = |one: &&(usize, usize, usize)| matches!(&unit.functions[one.0].blocks[one.1].steps[one.2].what, What::Call { who: Who::Known(name), .. } if writes(unit.name(*name)));
        found.extend(order.twice.iter().filter(|one| !has_moved.contains(&one.0)).filter(is_changed).map(|one| (*one, Doubt::Twice)));
        found.sort_unstable();
        found.dedup_by_key(|one| one.0);
        for ((function, block, step), what) in found.into_iter().rev() {
            let unit = Arc::make_mut(unit);
            match what {
                Doubt::Order | Doubt::Lost => {}
                Doubt::Twice => {
                    doubt(unit, function, block, step, TWICE);
                    continue;
                }
                Doubt::Others => {
                    let steps = &mut unit.functions[function].blocks[block].steps;
                    let others = Step { place: steps[step].place, what: What::Unknown { to: None, kind: Kind::Nothing, why: "waits for others".into(), is_harmless: true } };
                    steps.splice(step..step, [others.clone()]);
                    steps.insert(step + 2, others);
                    continue;
                }
            }
            let one = &unit.functions[function].blocks[block];
            let is_last = matches!(one.end, End::Crash(..)) && !one.steps[step + 1..].iter().any(|one| matches!(one.what, What::Call { .. }));
            if let What::Call { who: Who::Known(name), .. } = &one.steps[step].what
                && (is_last || all.numbers.get(unit.name(*name)).is_some_and(|one| all.all[*one].may_end))
            {
                maybe_not_yet(&mut unit.functions[function], block, step, is_last);
            }
            doubt(unit, function, block, step, if what == Doubt::Lost { LOST } else { WHY });
        }
    }
}

/// If nobody comes back from this call, the other side of the expression can still have been first. So there's also a way around it.
fn maybe_not_yet(function: &mut Function, block: usize, step: usize, is_last: bool) {
    let to = |to: usize, with| Jump { to: BlockId::new(to), with };
    let new = function.blocks.len();
    let one = &mut function.blocks[block];
    let rest = one.steps.split_off(step + 1);
    let mut call = one.steps.split_off(step);
    let end = std::mem::replace(&mut one.end, End::Never);
    if is_last {
        // clang goes on in a block that nobody gets to. Which of them it is makes no difference
        let is_unreached = |at: &usize| function.blocks.iter().all(|one| jumps(&one.end).iter().all(|one| one.to.at() != *at));
        let rest = (block + 1..new).filter(is_unreached).enumerate().map(|one| (one.0 as u128, to(one.1, vec![]))).collect();
        function.blocks.push(Block { params: vec![], steps: call, end });
        function.blocks[block].end = End::Switch { on: Val::Unknown(Kind::Num(32), WHY.into()), bits: 32, cases: rest, other: to(new, vec![]) };
        return;
    }
    let (mut params, mut with, mut without) = (vec![], vec![], vec![]);
    if let What::Call { to: Some(to), kind, .. } = &mut call[0].what {
        let new = Reg::after(function.registers);
        params.push((std::mem::replace(to, new), kind.clone()));
        with.push(Val::Reg(new));
        without.push(Val::Unknown(kind.clone(), WHY.into()));
        function.registers += 1;
    }
    function.blocks.push(Block { params: vec![], steps: call, end: End::Goto(to(new + 1, with)) });
    function.blocks.push(Block { params, steps: rest, end });
    function.blocks[block].end = End::If { when: Val::Unknown(Kind::Num(1), WHY.into()), yes: to(new, vec![]), no: to(new + 1, without) };
}

/// From this step on, nothing is proven.
pub fn nobody_knows(place: Line, why: &str) -> Step {
    Step { place, what: What::Assume { is_so: Val::Unknown(Kind::Num(1), why.into()) } }
}

fn doubt(unit: &mut Unit, function: usize, block: usize, step: usize, why: &str) {
    let function = &mut unit.functions[function];
    let steps = &mut function.blocks[block].steps;
    let place = steps.get(step).map_or(function.place, |one| one.place);
    steps.insert(step, nobody_knows(place, why));
}

/// Something in this line is undefined, and only the compiler's warning says so. Does it stand in a function?
pub fn doubt_line(unit: &mut Unit, file: &str, line: u32, why: &str, is_inside: bool) {
    let file = unit.files.iter().position(|one| **one == *file);
    let is_in = |one: Line| Some(one.file as usize) == file;
    let mut found = vec![];
    for (function, one) in unit.functions.iter().enumerate() {
        for (block, one) in one.blocks.iter().enumerate() {
            // Before all of the line: nobody knows whether anything else in it still happens
            found.extend(one.steps.iter().position(|one| is_in(one.place) && column_of(one.place).0 == line).map(|step| (function, block, step)));
        }
    }
    if found.is_empty() && is_inside {
        // Nothing has come of that line itself, so it's the function around it
        let before = unit.functions.iter().enumerate().filter(|one| is_in(one.1.place) && one.1.place.line <= line);
        found.extend(before.max_by_key(|one| one.1.place.line).map(|one| (one.0, 0, 0)));
    } else if found.is_empty() && why == TOO_FAR {
        // `static const int TOP = 1 << 40;`: gcc and clang have the same numbers for everything else that's odd there, and only one of them has 0 for this
        found.extend((0..unit.functions.len()).map(|one| (one, 0, 0)));
    }
    found.into_iter().for_each(|(function, block, step)| doubt(unit, function, block, step, why));
}

/// Nothing does that any more, so no program shows it. If something does it again, nobody knows which steps were meant.
#[test]
fn a_step_that_has_moved() {
    let place = Line::default();
    let quiet = Step { place, what: What::Unknown { to: None, kind: Kind::Nothing, why: "others".into(), is_harmless: true } };
    let marked = |steps: usize| {
        let mut unit = Unit::default();
        let symbol = unit.symbol("f");
        let blocks = vec![Block { params: vec![], steps: vec![quiet.clone(); steps], end: End::Give(None) }];
        unit.add_function(Function { symbol, place, is_ours: true, params: vec![], inputs: Ok(vec![]), answer: None, registers: 0, blocks: blocks.into(), looks: vec![] });
        let sides = Sides { function: 0, at: vec![(0, 0)], each: [Touches::default(), Touches::default()], within: None, is_lost: false };
        let order = Order { all: vec![], sides: vec![sides], twice: vec![], steps: vec![vec![1]] };
        let mut units = [Arc::new(unit)];
        mark(&mut units, &[&order], (&FxHashMap::default(), &FxHashMap::default()), &[FxHashSet::default(), FxHashSet::default()], &FxHashSet::default());
        units[0].functions[0].blocks[0].steps.iter().filter(|one| matches!(&one.what, What::Unknown { why, .. } if **why == *WHY)).count()
    };
    assert_eq!(marked(1), 0);
    assert!(marked(2) > 0);
}
