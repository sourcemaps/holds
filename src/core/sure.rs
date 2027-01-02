//! Which way a copy goes for sure.
//!
//! `within.rs` puts functions of the library into their callers. One of them says by a number that there's a text without any values (`Arguments::from_str`), hands that on in a pair and through a room of its own, and the next one
//! asks the number which way to go. Whoever goes both ways there follows the values of a text that has none, and finds the strangest things. So such numbers get followed in here, and where one of them decides, only that way is left.
//!
//! Only what this function does itself counts: exact numbers, the address of something with a name, and the address of a room that it has made, as long as nobody else can have that. Then nobody else can write there either, whoever
//! gets called in between. As soon as such an address gets used in any other way than by reading and writing at an exact place, or as soon as it's no longer clear where it is, the room has got out for good, with everything that lies
//! in there. Nothing in here goes by the marks of `values.rs`: those say what may be there, and never what's there for sure.

use super::follow::{compare, made_of, mask, signed};
use super::form::{Block, Compare, End, Function, Jump, Kind, Math, Reg, SymId, Turn, Val, What, Who};
use super::needs::{vals_at_end, vals_of};
use rustc_hash::FxHashMap;
use std::collections::BTreeMap;

/// A block gets looked at so many times on average. Whoever needs more than that stays as he is.
const MOST_VISITS: usize = 24;
/// For `inputs`: with more different ones than that, nobody goes through them.
const MOST_INPUTS: usize = 16;
/// Whoever is further away from the beginning than that may be anywhere.
const NEAR: std::ops::Range<i64> = 0..1 << 31;

/// What a value is, each time that somebody makes it.
#[derive(Clone, PartialEq, Debug)]
enum Fact {
    /// Nobody has got there yet.
    Never,
    Num(u64),
    /// So many bytes behind the beginning of this room, the one of them that was made last.
    At(u32, i64),
    /// The same for something with a name that has a place of its own.
    Named(SymId, i64),
    /// Of a few parts, that's known. Of all others, nothing.
    Many(BTreeMap<u32, Fact>),
    /// Each of these comes along on some way: numbers and names, and `Any` for whatever nobody knows. Empty: too many different ones, and that's how it stays. Only where somebody has asked for that (`inputs`).
    OneOf(Vec<Fact>),
    Any,
}

/// What's so at one place in the function.
#[derive(Clone, PartialEq, Default, Debug)]
struct State {
    /// Somebody else may have the address of these rooms, a bit for each.
    out: Vec<u64>,
    /// What this function has put into the others: in which room, and where in there.
    lies: BTreeMap<(u32, i64), (Kind, Fact)>,
}

struct Sure<'a, 'b> {
    function: &'a Function,
    /// Has this name a place of its own? One that's only said to be somewhere may be nowhere.
    is_there: &'b dyn Fn(SymId) -> bool,
    /// The rooms by the register that gets them, each with a power of 2 that its address is a multiple of.
    rooms: BTreeMap<Reg, u32>,
    aligns: Vec<u64>,
    facts: Vec<Fact>,
    starts: Vec<Option<State>>,
    /// The blocks that work with each register.
    users: Vec<Vec<u32>>,
    /// These blocks have gone by something that isn't so any more.
    due: Vec<u32>,
    /// So many different ones get remembered. With 1, it's that one or anything.
    most: usize,
    /// The numbers in there that nobody can ever change, for `Inputs::rooms`.
    constant: &'b dyn Fn(SymId) -> Parts,
}

/// Numbers, by the byte that they begin at, and how wide each one is.
pub type Parts = Vec<(i64, Kind, u64)>;

/// What calls get, by block, step and input.
#[derive(Default)]
pub struct Inputs {
    /// Each of these comes along on some way, and `None` is something that nobody knows. Empty: too many different ones. A register: the address of a room that this function has made itself. Whoever isn't in there is nothing that
    /// anybody knows.
    pub values: FxHashMap<(usize, usize, usize), Vec<Option<Val>>>,
    /// For the address of a room of its own: the numbers that are sure to lie behind it at that moment.
    pub rooms: FxHashMap<(usize, usize, usize), Parts>,
}

/// What's different in a function, now that somebody has looked at it.
pub struct Found {
    /// The way out of each block.
    ways: Vec<Way>,
    /// The inputs of calls that are always the same number: in which block, at which step, and which input.
    numbers: Vec<(usize, usize, usize, Val)>,
}

enum Way {
    Nobody,
    Only(Jump),
    Same,
}

/// Every `If` and `Switch` of which it's sure which way it goes goes only there, and nothing is left of blocks that nobody gets to. Whoever gets called with the same number each time gets that number: by it, the table may know what he does
/// (`Runs::Each`), and whoever follows this function doesn't see any more where a number in a pair comes from. `None`: nothing is different.
pub fn find(function: &Function, is_there: &dyn Fn(SymId) -> bool) -> Option<Found> {
    let all = solve(function, is_there, &|_| vec![], 1)?;
    let way = |(block, start): (&Block, &Option<State>)| match start {
        None if block.steps.is_empty() && matches!(block.end, End::Never) => Way::Same,
        None => Way::Nobody,
        Some(_) => all.only(&block.end).map_or(Way::Same, |one| Way::Only(one.clone())),
    };
    let ways: Vec<Way> = function.blocks.iter().zip(&all.starts).map(way).collect();
    let mut numbers = vec![];
    for (at, block) in function.blocks.iter().enumerate().filter(|one| all.starts[one.0].is_some()) {
        for (step, what) in block.steps.iter().enumerate() {
            let What::Call { args, .. } = &what.what else { continue };
            for (input, (val, kind)) in args.iter().enumerate() {
                let bits = match kind {
                    Kind::Num(bits @ ..=64) => *bits,
                    Kind::Address => 64,
                    Kind::Nothing | Kind::Num(_) | Kind::Float(_) | Kind::Many(..) => continue,
                };
                if let (Val::Reg(_), Fact::Num(one)) = (val, all.fact(val)) {
                    numbers.push((at, step, input, Val::Num(u128::from(one), bits)));
                }
            }
        }
    }
    (!numbers.is_empty() || !ways.iter().all(|one| matches!(one, Way::Same))).then_some(Found { ways, numbers })
}

/// What the calls in this function get where that doesn't stand in the call itself, such as `fl` behind `int fl = MAP_PRIVATE; fl |= MAP_ANONYMOUS;`.
pub fn inputs(function: &Function, is_there: &dyn Fn(SymId) -> bool, constant: &dyn Fn(SymId) -> Parts) -> Inputs {
    let mut found = Inputs::default();
    let Some(mut all) = solve(function, is_there, constant, MOST_INPUTS) else { return found };
    for (at, block) in function.blocks.iter().enumerate() {
        let Some(mut now) = all.starts[at].clone() else { continue };
        for (step, one) in block.steps.iter().enumerate() {
            if let What::Call { args, .. } = &one.what {
                for (input, (val, _)) in args.iter().enumerate() {
                    let Some((room, off)) = all.place(val, &now) else { continue };
                    let lies: Parts = now.lies.range((room, off)..=(room, i64::MAX)).filter_map(|(at, (kind, one))| if let Fact::Num(one) = one { Some((at.1 - off, kind.clone(), *one)) } else { None }).collect();
                    if !lies.is_empty() {
                        found.rooms.insert((at, step, input), lies);
                    }
                }
            }
            // Everything has settled, so this finds nothing new
            all.step(&one.what, &mut now, &mut vec![]);
        }
    }
    for (at, block) in function.blocks.iter().enumerate().filter(|one| all.starts[one.0].is_some()) {
        for (step, what) in block.steps.iter().enumerate() {
            let What::Call { args, .. } = &what.what else { continue };
            for (input, (val, kind)) in args.iter().enumerate().filter(|one| matches!(one.1.0, Val::Reg(_))) {
                let value = |one: &Fact| match (one, kind) {
                    (Fact::Num(one), Kind::Num(bits @ ..=64)) => Some(Val::Num(u128::from(*one), *bits)),
                    (Fact::Num(one), Kind::Address) => Some(Val::Num(u128::from(*one), 64)),
                    (Fact::Named(name, off), Kind::Address) => Some(Val::Sym(*name, *off)),
                    _ => None,
                };
                let those = match all.fact(val) {
                    Fact::OneOf(those) => those.iter().map(value).collect(),
                    Fact::At(..) => vec![Some(val.clone())],
                    one => vec![value(&one)],
                };
                if those != [None] {
                    found.values.insert((at, step, input), those);
                }
            }
        }
    }
    found
}

pub fn change(function: &mut Function, found: Found) {
    for (block, step, input, number) in found.numbers {
        if let What::Call { args, .. } = &mut function.blocks[block].steps[step].what {
            args[input].0 = number;
        }
    }
    for (block, way) in function.blocks.iter_mut().zip(found.ways) {
        match way {
            Way::Nobody => (block.steps, block.end) = (vec![], End::Never),
            Way::Only(jump) => block.end = End::Goto(jump),
            Way::Same => {}
        }
    }
}

fn solve<'a, 'b>(function: &'a Function, is_there: &'b dyn Fn(SymId) -> bool, constant: &'b dyn Fn(SymId) -> Parts, most: usize) -> Option<Sure<'a, 'b>> {
    let mut all = Sure { function, is_there, constant, rooms: BTreeMap::new(), aligns: vec![], facts: vec![Fact::Never; function.registers as usize], starts: vec![None; function.blocks.len()], users: vec![vec![]; function.registers as usize], due: vec![], most };
    for (block, at) in function.blocks.iter().zip(0..) {
        let mut see = |val: &Val| regs_in(val, &mut |reg| {
            let all: &mut Vec<u32> = &mut all.users[reg.at()];
            if all.last() != Some(&at) {
                all.push(at);
            }
        });
        block.steps.iter().for_each(|one| vals_of(&one.what, &mut see));
        vals_at_end(&block.end, &mut see);
    }
    for what in function.blocks.iter().flat_map(|one| &one.steps).map(|one| &one.what) {
        if let What::Room { to, align, is_local: true, .. } = what {
            all.rooms.insert(*to, all.aligns.len() as u32);
            all.aligns.push(if align.is_power_of_two() { *align } else { 1 });
        }
    }
    function.params.iter().for_each(|one| all.facts[one.0.at()] = Fact::Any);
    all.starts[0] = Some(State { out: vec![0; all.aligns.len().div_ceil(64)], lies: BTreeMap::new() });
    let order = in_order(function);
    let (mut is_due, mut visits) = (vec![false; function.blocks.len()], 0);
    is_due[0] = true;
    while is_due.iter().any(|one| *one) {
        for &at in &order {
            if !std::mem::take(&mut is_due[at]) {
                continue;
            }
            visits += 1;
            if visits > MOST_VISITS * order.len() {
                return None;
            }
            for to in all.block(at) {
                is_due[to] = true;
            }
            for user in std::mem::take(&mut all.due) {
                is_due[user as usize] |= all.starts[user as usize].is_some();
            }
        }
    }
    Some(all)
}

/// Everybody that anybody could get to, each behind all that lead there, but for those that lead back.
fn in_order(function: &Function) -> Vec<usize> {
    let (mut seen, mut found) = (vec![false; function.blocks.len()], vec![]);
    let next = |at: usize| -> Vec<usize> {
        let mut all = vec![];
        function.blocks[at].steps.iter().for_each(|one| if let What::Call { if_crash: Some(jump), .. } = &one.what { all.push(jump.to.at()) });
        match &function.blocks[at].end {
            End::Goto(one) => all.push(one.to.at()),
            End::If { yes, no, .. } => all.extend([yes.to.at(), no.to.at()]),
            End::Switch { cases, other, .. } => all.extend(cases.iter().map(|one| one.1.to.at()).chain([other.to.at()])),
            End::Give(_) | End::Crash(..) | End::Never => {}
        }
        all
    };
    seen[0] = true;
    let mut way = vec![(0, next(0))];
    while let Some((at, rest)) = way.last_mut() {
        match rest.pop() {
            Some(to) if !seen[to] => {
                seen[to] = true;
                way.push((to, next(to)));
            }
            Some(_) => {}
            None => {
                found.push(*at);
                way.pop();
            }
        }
    }
    found.reverse();
    found
}

/// In bytes.
fn size(kind: &Kind) -> i64 {
    match kind {
        Kind::Nothing => 0,
        Kind::Num(bits) | Kind::Float(bits) => (i64::from(*bits) + 7) / 8,
        Kind::Address => 8,
        Kind::Many(_, size) => i64::try_from(*size).unwrap_or(i64::MAX),
    }
}

/// Is a value of the one kind the same bytes as one of the other?
fn is_same(a: &Kind, b: &Kind) -> bool {
    a == b || [a, b].iter().all(|one| matches!(one, Kind::Num(64) | Kind::Address))
}

impl State {
    fn is_out(&self, room: u32) -> bool {
        self.out[room as usize / 64] >> (room % 64) & 1 == 1
    }

    /// From here on, somebody else may have all addresses that are in there, and whatever lies there.
    fn gets_out(&mut self, one: &Fact) {
        let mut todo = vec![one.clone()];
        while let Some(one) = todo.pop() {
            match one {
                Fact::At(room, _) if !self.is_out(room) => {
                    self.out[room as usize / 64] |= 1 << (room % 64);
                    todo.extend(self.take(room, i64::MIN, None).into_iter().map(|one| one.2));
                }
                Fact::Many(all) => todo.extend(all.into_values()),
                Fact::Never | Fact::Num(_) | Fact::At(..) | Fact::Named(..) | Fact::OneOf(_) | Fact::Any => {}
            }
        }
    }

    /// Whatever lies in this room from there on, so many bytes, is no longer there. `None`: up to its end.
    fn take(&mut self, room: u32, from: i64, size_: Option<i64>) -> Vec<(i64, Kind, Fact)> {
        let end = size_.map_or(i64::MAX, |one| from.saturating_add(one));
        let found: Vec<i64> = self.lies.range((room, i64::MIN)..=(room, i64::MAX)).filter(|(at, one)| at.1 < end && at.1.saturating_add(size(&one.0)) > from).map(|one| one.0.1).collect();
        found.into_iter().filter_map(|at| self.lies.remove(&(room, at)).map(|one| (at, one.0, one.1))).collect()
    }

    /// Something else gets written there. What's only hit in a part may still be read, and nobody here knows as what. `None`: nobody knows how much it is.
    fn overwrite(&mut self, room: u32, from: i64, many: Option<i64>) {
        for (at, kind, old) in self.take(room, from, many) {
            if many.is_none_or(|many| at < from || at + size(&kind) > from + many) {
                self.gets_out(&old);
            }
        }
    }

    /// It comes from here, or from there. Whatever isn't the same on both ways isn't known any more, so an address in there is somewhere. `false`: it was so already.
    fn join(&mut self, other: &State, most: usize) -> bool {
        let before = self.clone();
        self.out.iter_mut().zip(&other.out).for_each(|(a, b)| *a |= b);
        let mut lost = vec![];
        if most > 1 {
            for (at, (kind, one)) in &other.lies {
                match self.lies.get_mut(at) {
                    Some(old) if old.0 == *kind => old.1 = either(&old.1, one, most, &mut lost),
                    Some(old) => {
                        lost.extend([std::mem::replace(&mut old.1, Fact::OneOf(vec![])), one.clone()]);
                    }
                    None => _ = self.lies.insert(*at, (kind.clone(), either(one, &Fact::Any, most, &mut lost))),
                }
            }
            for (_, one) in self.lies.iter_mut().filter(|one| !other.lies.contains_key(one.0)) {
                one.1 = either(&one.1, &Fact::Any, most, &mut lost);
            }
            self.lies.retain(|_, one| one.1 != Fact::Any);
        } else {
            self.lies.retain(|at, one| other.lies.get(at) == Some(one) || {
                lost.push(one.1.clone());
                false
            });
            lost.extend(other.lies.iter().filter(|(at, _)| !self.lies.contains_key(at)).map(|one| one.1.1.clone()));
        }
        // Who has got out on one way has taken with him what lies in there on the other one
        let out: Vec<(u32, i64)> = self.lies.keys().filter(|one| self.is_out(one.0)).copied().collect();
        lost.extend(out.iter().filter_map(|at| self.lies.remove(at)).map(|one| one.1));
        lost.iter().for_each(|one| self.gets_out(one));
        *self != before
    }
}

/// All that are in there, as far as somebody knows them.
fn those(one: &Fact) -> Vec<Fact> {
    match one {
        Fact::OneOf(all) => all.clone(),
        Fact::Num(_) | Fact::Named(..) => vec![one.clone()],
        Fact::Never | Fact::At(..) | Fact::Many(_) | Fact::Any => vec![Fact::Any],
    }
}

/// Any of these. What's in `all` stays in front, so nothing is different if nothing new comes along.
fn one_of(all: impl IntoIterator<Item = Fact>, most: usize) -> Fact {
    let mut found: Vec<Fact> = vec![];
    for one in all {
        if one == Fact::OneOf(vec![]) {
            return one;
        }
        for one in those(&one) {
            if !found.contains(&one) {
                found.push(one);
            }
        }
    }
    match found.len() {
        1 => found.remove(0),
        many => Fact::OneOf(if many > most { vec![] } else { found }),
    }
}

/// What it is if it's either of them. `lost`: those that it may be all the same, and nobody sees it any more.
fn either(a: &Fact, b: &Fact, most: usize, lost: &mut Vec<Fact>) -> Fact {
    match (a, b) {
        (Fact::Never, one) | (one, Fact::Never) => one.clone(),
        (a, b) if a == b => a.clone(),
        (Fact::Many(a), Fact::Many(b)) => {
            lost.extend(b.iter().filter(|one| !a.contains_key(one.0)).map(|one| one.1.clone()));
            let all = a.iter().filter_map(|(at, one)| match b.get(at) {
                Some(other) => Some((*at, either(one, other, most, lost))).filter(|one| one.1 != Fact::Any),
                None => {
                    lost.push(one.clone());
                    None
                }
            });
            Fact::Many(all.collect())
        }
        (a, b) => {
            lost.extend([a.clone(), b.clone()]);
            if most > 1 { one_of([a.clone(), b.clone()], most) } else { Fact::Any }
        }
    }
}

impl Sure<'_, '_> {
    fn fact(&self, val: &Val) -> Fact {
        match val {
            Val::Reg(reg) => match &self.facts[reg.at()] {
                Fact::Never => Fact::Any,
                one => one.clone(),
            },
            Val::Num(one, _) => u64::try_from(*one).map_or(Fact::Any, Fact::Num),
            Val::Sym(name, off) => if (self.is_there)(*name) { Fact::Named(*name, *off) } else { Fact::Any },
            Val::Many(all) => Fact::Many(all.iter().zip(0..).map(|(one, at)| (at, self.fact(one))).filter(|one| one.1 != Fact::Any).collect()),
            Val::Float(..) | Val::Undefined(_) | Val::Unknown(..) => Fact::Any,
        }
    }

    fn set(&mut self, to: Reg, new: Fact, now: &mut State) {
        let (mut lost, old) = (vec![], self.facts[to.at()].clone());
        let sum = either(&old, &new, self.most, &mut lost);
        lost.iter().for_each(|one| now.gets_out(one));
        if sum != old {
            if old != Fact::Never {
                self.due.extend(&self.users[to.at()]);
            }
            self.facts[to.at()] = sum;
        }
    }

    /// The same with each of them, if there are several.
    fn each(&self, a: &Fact, b: &Fact, made: impl Fn(u64, u64) -> Option<u64>) -> Fact {
        if [a, b].iter().all(|one| !matches!(one, Fact::OneOf(_))) {
            return Fact::Any;
        }
        if [a, b].contains(&&Fact::OneOf(vec![])) {
            return Fact::OneOf(vec![]);
        }
        let (a, b) = (those(a), those(b));
        let made = |a: &Fact, b: &Fact| if let (Fact::Num(a), Fact::Num(b)) = (a, b) { made(*a, *b).map_or(Fact::Any, Fact::Num) } else { Fact::Any };
        one_of(a.iter().flat_map(|a| b.iter().map(|b| made(a, b)).collect::<Vec<_>>()), self.most)
    }

    /// The number that decides, if it's sure. No compiler writes a number as a condition itself: then a part for a language has done that, and it says what really happens and not what may happen as well (`Follow::decided`).
    fn decides(&self, when: &Val) -> Option<u64> {
        match (when, self.fact(when)) {
            (Val::Reg(_), Fact::Num(one)) => Some(one),
            _ => None,
        }
    }

    fn only<'c>(&self, end: &'c End) -> Option<&'c Jump> {
        match end {
            End::If { when, yes, no } => self.decides(when).map(|one| if one != 0 { yes } else { no }),
            End::Switch { on, bits: ..=64, cases, other } => self.decides(on).map(|known| cases.iter().find(|one| one.0 == u128::from(known)).map_or(other, |one| &one.1)),
            End::Switch { .. } | End::Goto(_) | End::Give(_) | End::Crash(..) | End::Never => None,
        }
    }

    /// Follows this block from its beginning. It gives those for whom something is different now.
    fn block(&mut self, at: usize) -> Vec<usize> {
        let function = self.function;
        let block: &Block = &function.blocks[at];
        let Some(mut now) = self.starts[at].clone() else { return vec![] };
        let mut found = vec![];
        for step in &block.steps {
            self.step(&step.what, &mut now, &mut found);
        }
        match &block.end {
            End::Goto(one) => self.go(one, now, &mut found),
            End::If { yes, no, .. } => match self.only(&block.end) {
                Some(one) => self.go(one, now, &mut found),
                None => {
                    self.go(yes, now.clone(), &mut found);
                    self.go(no, now, &mut found);
                }
            },
            End::Switch { on, cases, other, .. } => match self.only(&block.end) {
                Some(one) => self.go(one, now, &mut found),
                None => {
                    // Each case says which number it was
                    now.gets_out(&self.fact(on));
                    cases.iter().for_each(|one| self.go(&one.1, now.clone(), &mut found));
                    self.go(other, now, &mut found);
                }
            },
            End::Give(_) | End::Crash(..) | End::Never => {}
        }
        found
    }

    fn go(&mut self, jump: &Jump, mut now: State, found: &mut Vec<usize>) {
        let (function, to) = (self.function, jump.to.at());
        let mut is_new = false;
        let all: Vec<Fact> = jump.with.iter().map(|one| self.fact(one)).collect();
        for ((reg, _), new) in function.blocks[to].params.iter().zip(all) {
            let old = self.facts[reg.at()].clone();
            self.set(*reg, new, &mut now);
            is_new |= self.facts[reg.at()] != old;
        }
        match &mut self.starts[to] {
            Some(old) => is_new |= old.join(&now, self.most),
            none => (*none, is_new) = (Some(now), true),
        }
        if is_new {
            found.push(to);
        }
    }

    /// Where that is: in which room, how far behind its beginning, and only if nobody else can have its address.
    fn place(&self, at: &Val, now: &State) -> Option<(u32, i64)> {
        match self.fact(at) {
            Fact::At(room, off) if !now.is_out(room) => Some((room, off)),
            _ => None,
        }
    }

    /// `None`: nobody knows how much that is.
    fn size(&self, val: &Val, now: &mut State) -> Option<i64> {
        let one = self.fact(val);
        now.gets_out(&one);
        if let Fact::Num(one) = one { i64::try_from(one).ok().filter(|one| NEAR.contains(one)) } else { None }
    }

    fn step(&mut self, what: &What, now: &mut State, found: &mut Vec<usize>) {
        // Whatever isn't said here exactly may do anything with it
        let lose = |now: &mut State, all: &[&Fact]| {
            all.iter().for_each(|one| now.gets_out(one));
            Fact::Any
        };
        match what {
            What::Math { to, op, bits, a, b, big: _ } => {
                let made = match (self.fact(a), self.fact(b)) {
                    (Fact::Num(a), Fact::Num(b)) => made_of(*op, *bits, a, b).map_or(Fact::Any, Fact::Num),
                    (Fact::At(room, off), Fact::Num(bit)) | (Fact::Num(bit), Fact::At(room, off)) if *op == Math::And && *bits == 64 && bit < self.aligns[room as usize] => Fact::Num(off as u64 & bit),
                    (Fact::At(room, off), Fact::Num(by)) if *op == Math::RemU && *bits == 64 && by.is_power_of_two() && by <= self.aligns[room as usize] => Fact::Num(off as u64 & (by - 1)),
                    (a, b) => {
                        lose(now, &[&a, &b]);
                        self.each(&a, &b, |a, b| made_of(*op, *bits, a, b))
                    }
                };
                self.set(*to, made, now);
            }
            What::Compare { to, op, bits, a, b } => {
                let made = match (self.fact(a), self.fact(b)) {
                    (Fact::Num(a), Fact::Num(b)) if *bits <= 64 => Fact::Num(compare(*op, *bits, a, b) as u64),
                    // Nothing that's there lies at 0
                    (Fact::At(_, off) | Fact::Named(_, off), Fact::Num(0)) | (Fact::Num(0), Fact::At(_, off) | Fact::Named(_, off)) if NEAR.contains(&off) && matches!(op, Compare::Equal | Compare::Differs) => {
                        Fact::Num((*op == Compare::Differs) as u64)
                    }
                    // Two places in the same one. In front of each call, `clang` asks whether its inputs are what they are
                    (Fact::At(room, a), Fact::At(other, b)) if room == other && NEAR.contains(&a) && NEAR.contains(&b) && matches!(op, Compare::Equal | Compare::Differs) => Fact::Num(((a == b) == (*op == Compare::Equal)) as u64),
                    (a, b) => lose(now, &[&a, &b]),
                };
                self.set(*to, made, now);
            }
            What::FloatMath { to, a, b, .. } | What::FloatCompare { to, a, b, .. } => {
                let (a, b) = (self.fact(a), self.fact(b));
                let made = lose(now, &[&a, &b]);
                self.set(*to, made, now);
            }
            What::Turn { to, how, from, into, a } => {
                let made = match (how, self.fact(a), from, into) {
                    (Turn::Same, one, from, into) if is_same(from, into) && !matches!(from, Kind::Float(_)) => one,
                    (Turn::Cut, Fact::Num(one), _, Kind::Num(bits)) => Fact::Num(one & mask(*bits)),
                    (Turn::Cut, Fact::At(room, off), Kind::Num(64), Kind::Num(bits @ ..=32)) if 1 << *bits <= self.aligns[room as usize] => Fact::Num(off as u64 & mask(*bits)),
                    (Turn::WiderU, Fact::Num(one), Kind::Num(_), Kind::Num(_)) => Fact::Num(one),
                    (Turn::WiderS, Fact::Num(one), Kind::Num(old), Kind::Num(bits @ ..=64)) => Fact::Num(signed(*old, one) as u64 & mask(*bits)),
                    (Turn::Cut, one @ Fact::OneOf(_), _, Kind::Num(bits)) => self.each(&one, &Fact::Num(0), |one, _| Some(one & mask(*bits))),
                    (Turn::WiderU, one @ Fact::OneOf(_), Kind::Num(_), Kind::Num(_)) => self.each(&one, &Fact::Num(0), |one, _| Some(one)),
                    (Turn::WiderS, one @ Fact::OneOf(_), Kind::Num(old), Kind::Num(bits @ ..=64)) => self.each(&one, &Fact::Num(0), |one, _| Some(signed(*old, one) as u64 & mask(*bits))),
                    (_, one, _, _) => lose(now, &[&one]),
                };
                self.set(*to, made, now);
            }
            What::Choose { to, kind: _, when, yes, no } => {
                let (one, other) = (self.fact(yes), self.fact(no));
                let made = match self.decides(when) {
                    Some(0) => other,
                    Some(_) => one,
                    None => {
                        let mut lost = vec![];
                        let made = either(&one, &other, self.most, &mut lost);
                        lost.iter().for_each(|one| now.gets_out(one));
                        made
                    }
                };
                self.set(*to, made, now);
            }
            What::Pick { to, from, at } => {
                let made = at.iter().fold(self.fact(from), |all, at| match all {
                    Fact::Many(mut all) => all.remove(at).unwrap_or(Fact::Any),
                    _ => Fact::Any,
                });
                self.set(*to, made, now);
            }
            What::Put { to, into, at, val } => {
                let (mut all, new) = (if let Fact::Many(all) = self.fact(into) { all } else { BTreeMap::new() }, self.fact(val));
                match at[..] {
                    [at] if new != Fact::Any => _ = all.insert(at, new),
                    [at] => _ = all.remove(&at),
                    // A part of a part. Nobody here looks that far down
                    _ => {
                        now.gets_out(&new);
                        if let Some(old) = at.first().and_then(|at| all.remove(at)) {
                            now.gets_out(&old);
                        }
                    }
                }
                self.set(*to, Fact::Many(all), now);
            }
            What::Room { to, is_local: true, .. } => {
                // In a loop, it's another one each time. Nothing is known here about the last one: whoever gets here for the first time has none, so no room holds its address or has anything in it on all ways that lead here. And
                // no register has its address any more, since whoever works with one that leads there comes behind whoever has made it, and that comes behind this step
                self.set(*to, Fact::At(self.rooms[to], 0), now);
            }
            What::Room { to, .. } => self.set(*to, Fact::Any, now),
            What::Free { at } => {
                let at = self.fact(at);
                now.gets_out(&at);
            }
            What::Move { to, from, plus, by, within: _ } => {
                let further = by.iter().try_fold(*plus, |sum, (val, scale)| match self.fact(val) {
                    Fact::Num(one) if NEAR.contains(&(one as i64)) => sum.checked_add((one as i64).checked_mul(*scale)?),
                    _ => None,
                });
                let made = match (self.fact(from), further) {
                    (Fact::At(room, off), Some(further)) if off.checked_add(further).is_some() => Fact::At(room, off + further),
                    (Fact::Named(name, off), Some(further)) if off.checked_add(further).is_some() => Fact::Named(name, off + further),
                    // Somebody may have moved it by the address of another room, and then that one is in there as well
                    (one, _) => {
                        for (val, _) in by {
                            let by = self.fact(val);
                            now.gets_out(&by);
                        }
                        lose(now, &[&one])
                    }
                };
                self.set(*to, made, now);
            }
            What::Load { to, kind, at, .. } => {
                let made = match self.place(at, now) {
                    Some((room, off)) => match now.lies.get(&(room, off)) {
                        Some((known, one)) if is_same(known, kind) => one.clone(),
                        // It reads a part of something, or several things at once
                        _ => {
                            for (at, known, one) in now.take(room, off, Some(size(kind))) {
                                now.gets_out(&one);
                                if !now.is_out(room) {
                                    now.lies.insert((room, at), (known, one));
                                }
                            }
                            Fact::Any
                        }
                    },
                    None => Fact::Any,
                };
                self.set(*to, made, now);
            }
            What::Store { kind, val, at, .. } => {
                let val = self.fact(val);
                let Some((room, off)) = self.place(at, now) else { return now.gets_out(&val) };
                now.overwrite(room, off, Some(size(kind)));
                match val {
                    // What got out just now took this room along
                    _ if now.is_out(room) => now.gets_out(&val),
                    Fact::Num(_) | Fact::At(..) | Fact::Named(..) | Fact::OneOf(_) => _ = now.lies.insert((room, off), (kind.clone(), val)),
                    Fact::Many(_) => now.gets_out(&val),
                    Fact::Any | Fact::Never => {}
                }
            }
            What::Copy { to, from, size: many, is_apart: _ } => {
                let many = self.size(many, now);
                if many == Some(0) {
                    return;
                }
                let mut all = vec![];
                if let Some((room, off)) = self.place(from, now) {
                    for (at, kind, one) in now.take(room, off, many) {
                        let is_whole = many.is_some_and(|many| at >= off && at + size(&kind) <= off + many);
                        if is_whole {
                            all.push((at - off, kind.clone(), one.clone()));
                        } else {
                            now.gets_out(&one);
                        }
                        // Another one of them may have taken this room along
                        if now.is_out(room) { now.gets_out(&one) } else { _ = now.lies.insert((room, at), (kind, one)) }
                    }
                }
                if let (Fact::Named(name, off), Some(many)) = (self.fact(from), many) {
                    let parts = (self.constant)(name).into_iter().map(|(at, kind, one)| (at - off, kind, Fact::Num(one)));
                    all.extend(parts.filter(|(at, kind, _)| *at >= 0 && at + size(kind) <= many));
                }
                match self.place(to, now) {
                    Some((room, off)) => {
                        now.overwrite(room, off, many);
                        for (at, kind, one) in all {
                            if now.is_out(room) { now.gets_out(&one) } else { _ = now.lies.insert((room, off + at), (kind, one)) }
                        }
                    }
                    None => all.iter().for_each(|one| now.gets_out(&one.2)),
                }
            }
            What::Fill { at, byte, size: many } => {
                let (byte, many) = (self.fact(byte), self.size(many, now));
                now.gets_out(&byte);
                if let Some((room, off)) = self.place(at, now).filter(|_| many != Some(0)) {
                    now.overwrite(room, off, many);
                }
            }
            What::Call { to, who, args, if_crash, .. } => {
                let called = if let Who::Value(one) = who { self.fact(one) } else { Fact::Any };
                now.gets_out(&called);
                for (val, _) in args {
                    let one = self.fact(val);
                    now.gets_out(&one);
                }
                if let Some(jump) = if_crash {
                    self.go(jump, now.clone(), found);
                }
                if let Some(to) = to {
                    self.set(*to, Fact::Any, now);
                }
            }
            What::Unknown { to, .. } => if let Some(to) = to { self.set(*to, Fact::Any, now) },
            What::Assume { is_so: _ } => {}
        }
    }
}

fn regs_in(val: &Val, see: &mut impl FnMut(Reg)) {
    match val {
        Val::Reg(reg) => see(*reg),
        Val::Many(all) => all.iter().for_each(|one| regs_in(one, see)),
        Val::Num(..) | Val::Float(..) | Val::Sym(..) | Val::Undefined(_) | Val::Unknown(..) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::super::form::{Big, BlockId, Place, Step};
    use super::*;

    struct Dice(u64);

    impl Dice {
        fn roll(&mut self, sides: u64) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 24) % sides
        }

        fn one<T: Copy>(&mut self, all: &[T]) -> T {
            all[self.roll(all.len() as u64) as usize]
        }
    }

    const PAIR: u64 = 16;

    fn pair() -> Kind {
        Kind::Many([(0, Kind::Address), (8, Kind::Num(64))].into(), PAIR)
    }

    /// Makes up a function. Whoever uses a register comes behind whoever makes it on every way: what's made inside of a branch or a loop is forgotten afterwards.
    struct Make {
        dice: Dice,
        function: Function,
        at: usize,
        known: Vec<(Reg, Kind)>,
        /// It does hardly anything else than handing addresses on through rooms.
        hands_on: bool,
    }

    impl Make {
        fn reg(&mut self, kind: Kind) -> Reg {
            let new = Reg::after(self.function.registers);
            self.function.registers += 1;
            self.known.push((new, kind));
            new
        }

        fn val(&mut self, kind: &Kind) -> Val {
            let all: Vec<Reg> = self.known.iter().filter(|one| one.1 == *kind).map(|one| one.0).collect();
            // Mostly one of the last ones, so that something comes of it
            if !all.is_empty() && self.dice.roll(8) > 0 {
                let far = self.dice.roll(all.len() as u64).min(self.dice.roll(all.len() as u64));
                return Val::Reg(all[all.len() - 1 - far as usize]);
            }
            match kind {
                Kind::Num(1) => Val::Num(self.dice.roll(2) as u128, 1),
                Kind::Num(bits) => Val::Num(self.dice.one(&[0, 0, 1, 1, 2, 3, 7, 8, 16]), *bits),
                Kind::Address => match self.dice.roll(4) {
                    0 => Val::Num(self.dice.one(&[0, 0, 7]), 64),
                    _ => Val::Sym(SymId::new(0), self.dice.one(&[0, 0, 8])),
                },
                _ => Val::Undefined(kind.clone()),
            }
        }

        fn put(&mut self, what: What) {
            self.function.blocks[self.at].steps.push(Step { place: Place::default(), what });
        }

        fn block(&mut self, params: Vec<(Reg, Kind)>) -> BlockId {
            self.function.blocks.push(Block { params, steps: vec![], end: End::Never });
            BlockId::new(self.function.blocks.len() - 1)
        }

        fn step(&mut self) {
            let (num, address) = (Kind::Num(64), Kind::Address);
            let which = if self.hands_on && self.dice.roll(5) > 0 { self.dice.one(&[8, 12, 13, 15, 15, 16, 16, 17, 18, 21, 21, 7, 19, 20, 10, 0, 4, 6]) } else { self.dice.roll(22) };
            match which {
                0 | 1 => {
                    let op = self.dice.one(&[Math::Add, Math::Sub, Math::Mul, Math::And, Math::And, Math::Or, Math::Xor, Math::Shl, Math::ShrU, Math::RemU, Math::DivU]);
                    let (a, b) = (self.val(&num), if matches!(op, Math::RemU | Math::DivU | Math::Shl | Math::ShrU) { Val::Num(self.dice.one(&[1, 2, 3, 8]), 64) } else { self.val(&num) });
                    let (a, b) = if matches!(op, Math::And) && self.dice.roll(2) == 0 { (Val::Num(self.dice.one(&[1, 3, 7]), 64), b) } else { (a, b) };
                    let to = self.reg(num);
                    self.put(What::Math { to, op, bits: 64, a, b, big: Big::Wraps });
                }
                2 | 3 => {
                    let kind = self.dice.one(&[0, 1]);
                    let kind = if kind == 0 { num } else { address };
                    let (a, b) = (self.val(&kind), if self.dice.roll(3) > 0 { Val::Num(self.dice.one(&[0, 0, 1, 7]), 64) } else { self.val(&kind) });
                    let op = self.dice.one(&[Compare::Equal, Compare::Equal, Compare::Differs, Compare::LessU, Compare::AtMostS]);
                    let to = self.reg(Kind::Num(1));
                    self.put(What::Compare { to, op, bits: 64, a, b });
                }
                4 | 5 => {
                    let (from, into) = if self.dice.roll(3) > 0 { (address, num) } else { (num, address) };
                    let a = self.val(&from);
                    let to = self.reg(into.clone());
                    self.put(What::Turn { to, how: Turn::Same, from, into, a });
                }
                6 => {
                    let bits = self.dice.one(&[1, 3, 8, 32]);
                    let (a, how) = (self.val(&num), self.dice.one(&[Turn::WiderU, Turn::WiderS]));
                    let small = self.reg(Kind::Num(bits));
                    self.put(What::Turn { to: small, how: Turn::Cut, from: num.clone(), into: Kind::Num(bits), a });
                    let to = self.reg(num.clone());
                    self.put(What::Turn { to, how, from: Kind::Num(bits), into: num, a: Val::Reg(small) });
                }
                7 => {
                    let kind = if self.dice.roll(2) == 0 { num } else { address };
                    let (when, yes, no) = (self.val(&Kind::Num(1)), self.val(&kind), self.val(&kind));
                    let to = self.reg(kind.clone());
                    self.put(What::Choose { to, kind, when, yes, no });
                }
                8 | 9 => {
                    let align = self.dice.one(&[1, 4, 8, 8, 16]);
                    let to = self.reg(address);
                    self.put(What::Room { to, size: Val::Num(48, 64), align, is_local: true, is_zero: false });
                }
                10 | 11 => {
                    let (from, plus) = (self.val(&address), self.dice.one(&[0, 8, 8, 16, 4, -8]));
                    let by = if self.dice.roll(3) == 0 { vec![(self.val(&num), self.dice.one(&[1, 8]))] } else { vec![] };
                    let to = self.reg(address);
                    self.put(What::Move { to, from, plus, by, within: 0 });
                }
                12..=14 => {
                    let (kind, at) = (self.dice.one(&[0, 0, 1, 1, 2]), self.val(&address));
                    let kind = [num, address, Kind::Num(32)][kind].clone();
                    let to = self.reg(kind.clone());
                    self.put(What::Load { to, kind: kind.clone(), at, null_crashes: false, is_head: false });
                    if kind == Kind::Num(32) {
                        let wide = self.reg(Kind::Num(64));
                        self.put(What::Turn { to: wide, how: Turn::WiderU, from: kind, into: Kind::Num(64), a: Val::Reg(to) });
                    }
                }
                15..=17 => {
                    let kind = self.dice.one(&[0, 0, 1, 1, 2, 3]);
                    let kind = [num, address, Kind::Num(32), pair()][kind].clone();
                    let (val, at) = (self.val(&kind), self.val(&Kind::Address));
                    self.put(What::Store { kind, val, at, null_crashes: false, is_head: false });
                }
                18 => {
                    let (to, from) = (self.val(&address), self.val(&address));
                    let size = match self.dice.roll(6) {
                        0 => self.val(&num),
                        // Nobody knows how much it is, and it's never too much
                        1 | 2 => {
                            let (a, to) = (self.val(&num), self.reg(num));
                            self.put(What::Math { to, op: Math::And, bits: 64, a, b: Val::Num(16, 64), big: Big::Wraps });
                            Val::Reg(to)
                        }
                        _ => Val::Num(self.dice.one(&[8, 16, 16, 3, 0]), 64),
                    };
                    if self.dice.roll(4) == 0 { self.put(What::Fill { at: to, byte: Val::Num(0, 8), size }) } else { self.put(What::Copy { to, from, size, is_apart: false }) }
                }
                19 => {
                    let (at, into) = (self.dice.roll(2) as u32, self.val(&pair()));
                    let val = self.val(if at == 0 { &address } else { &num });
                    let to = self.reg(pair());
                    self.put(What::Put { to, into, at: vec![at], val });
                }
                20 => {
                    let (at, from) = (self.dice.roll(2) as u32, self.val(&pair()));
                    let to = self.reg(if at == 0 { address } else { num });
                    self.put(What::Pick { to, from, at: vec![at] });
                }
                _ => {
                    let kinds = [Kind::Num(64), Kind::Address, pair()];
                    let args = (0..self.dice.roll(3)).map(|_| { let kind = kinds[self.dice.roll(3) as usize].clone(); (self.val(&kind), kind) }).collect();
                    let kind = if self.dice.roll(2) == 0 { num } else { address };
                    let to = self.reg(kind.clone());
                    self.put(What::Call { to: Some(to), kind, who: Who::Known(SymId::new(1)), args, if_crash: None });
                }
            }
        }

        fn all(&mut self, deep: u32) {
            for _ in 0..2 + self.dice.roll(if deep == 0 { 22 } else { 9 }) {
                match self.dice.roll(if self.hands_on { 13 } else { 11 }) {
                    11 | 12 => self.leaks(),
                    0 if deep < 3 => self.branches(deep),
                    1 if deep < 2 => self.goes_round(deep),
                    // What lies in the rooms gets compared at the beginning of each block
                    2 | 3 => self.goes_on(),
                    _ => self.step(),
                }
            }
        }

        fn goes_on(&mut self) {
            let to = self.block(vec![]);
            self.function.blocks[self.at].end = End::Goto(Jump { to, with: vec![] });
            self.at = to.at();
        }

        fn room(&mut self) -> Val {
            let to = self.reg(Kind::Address);
            self.put(What::Room { to, size: Val::Num(48, 64), align: 8, is_local: true, is_zero: false });
            Val::Reg(to)
        }

        /// Puts a number somewhere, makes something else of that address in a few steps, and hands it to somebody. Afterwards, something else may lie there.
        fn leaks(&mut self) {
            let (num, address) = (Kind::Num(64), Kind::Address);
            let store = |kind: &Kind, val: Val, at: &Val| What::Store { kind: kind.clone(), val, at: at.clone(), null_crashes: false, is_head: false };
            let load = |to, kind: &Kind, at: &Val| What::Load { to, kind: kind.clone(), at: at.clone(), null_crashes: false, is_head: false };
            let (mut now, mut kind) = (if self.dice.roll(2) == 0 { self.room() } else { self.val(&address) }, address.clone());
            let first = Val::Num(self.dice.roll(3) as u128, 64);
            self.put(store(&num, first, &now));
            for _ in 0..1 + self.dice.roll(3) {
                let was_address = kind == address;
                kind = match (was_address, self.dice.roll(7)) {
                    (false, 0..=2) => {
                        let (op, b, to) = (self.dice.one(&[Math::Add, Math::Sub, Math::Xor, Math::Or, Math::Mul]), self.val(&num), self.reg(num.clone()));
                        self.put(What::Math { to, op, bits: 64, a: now, b, big: Big::Wraps });
                        now = Val::Reg(to);
                        num.clone()
                    }
                    (false, 3 | 4) => {
                        let (small, to, bits) = (self.reg(Kind::Num(32)), self.reg(num.clone()), 32);
                        self.put(What::Turn { to: small, how: Turn::Cut, from: num.clone(), into: Kind::Num(bits), a: now });
                        self.put(What::Turn { to, how: Turn::WiderU, from: Kind::Num(bits), into: num.clone(), a: Val::Reg(small) });
                        now = Val::Reg(to);
                        num.clone()
                    }
                    (false, _) | (true, 0) => {
                        let into = if was_address { num.clone() } else { address.clone() };
                        let to = self.reg(into.clone());
                        self.put(What::Turn { to, how: Turn::Same, from: kind, into: into.clone(), a: now });
                        now = Val::Reg(to);
                        into
                    }
                    (true, 1) => {
                        let (by, to) = (self.val(&num), self.reg(address.clone()));
                        self.put(What::Move { to, from: now, plus: 0, by: vec![(by, 1)], within: 0 });
                        now = Val::Reg(to);
                        address.clone()
                    }
                    (true, which @ 2..=4) => {
                        let other = if self.dice.roll(3) == 0 { self.val(&address) } else { self.room() };
                        self.put(store(&address, now, &other));
                        let from = if which == 2 { other } else {
                            let (a, size, to) = (self.val(&num), self.reg(num.clone()), self.room());
                            self.put(What::Math { to: size, op: Math::And, bits: 64, a, b: Val::Num(16, 64), big: Big::Wraps });
                            self.put(What::Copy { to: to.clone(), from: other, size: if which == 3 { Val::Reg(size) } else { Val::Num(16, 64) }, is_apart: false });
                            to
                        };
                        if self.dice.roll(2) == 0 {
                            let to = self.reg(address.clone());
                            self.put(load(to, &address, &from));
                            now = Val::Reg(to);
                            address.clone()
                        } else {
                            let (small, to) = (self.reg(Kind::Num(32)), self.reg(num.clone()));
                            self.put(load(small, &Kind::Num(32), &from));
                            self.put(What::Turn { to, how: Turn::WiderU, from: Kind::Num(32), into: num.clone(), a: Val::Reg(small) });
                            now = Val::Reg(to);
                            num.clone()
                        }
                    }
                    (true, 5) => {
                        let (when, other, to) = (self.val(&Kind::Num(1)), self.val(&address), self.reg(address.clone()));
                        self.put(What::Choose { to, kind: address.clone(), when, yes: now, no: other });
                        now = Val::Reg(to);
                        address.clone()
                    }
                    // As a part of a pair that only comes from one of two ways
                    (true, _) => {
                        let (two, when, from) = (self.reg(pair()), self.val(&Kind::Num(1)), self.at);
                        self.put(What::Put { to: two, into: Val::Undefined(pair()), at: vec![0], val: now });
                        let (yes, no) = (self.block(vec![]), self.block(vec![]));
                        self.function.blocks[from].end = End::If { when, yes: Jump { to: yes, with: vec![] }, no: Jump { to: no, with: vec![] } };
                        let other = self.val(&pair());
                        let both = self.reg(pair());
                        let to = self.block(vec![(both, pair())]);
                        let (a, b) = if self.dice.roll(2) == 0 { (Val::Reg(two), other) } else { (other, Val::Reg(two)) };
                        self.function.blocks[yes.at()].end = End::Goto(Jump { to, with: vec![a] });
                        self.function.blocks[no.at()].end = End::Goto(Jump { to, with: vec![b] });
                        self.at = to.at();
                        let to = self.reg(address.clone());
                        self.put(What::Pick { to, from: Val::Reg(both), at: vec![0] });
                        now = Val::Reg(to);
                        address.clone()
                    }
                };
            }
            let to = self.reg(num.clone());
            self.put(What::Call { to: Some(to), kind: num, who: Who::Known(SymId::new(1)), args: vec![(now, kind)], if_crash: None });
            self.goes_on();
        }

        fn branches(&mut self, deep: u32) {
            let (when, on, is_switch) = (self.val(&Kind::Num(1)), self.val(&Kind::Num(64)), self.dice.roll(4) == 0);
            let (from, known, kinds) = (self.at, self.known.len(), [Kind::Num(64), Kind::Address, pair()]);
            let kinds: Vec<Kind> = (0..self.dice.roll(3)).map(|_| kinds[self.dice.roll(3) as usize].clone()).collect();
            let (yes, no) = (self.block(vec![]), self.block(vec![]));
            let jump = |to| Jump { to, with: vec![] };
            self.function.blocks[from].end = if is_switch { End::Switch { on, bits: 64, cases: vec![(0, jump(yes)), (1, jump(no)), (7, jump(yes))], other: jump(no) } } else { End::If { when, yes: jump(yes), no: jump(no) } };
            let mut ends = vec![];
            for one in [yes, no] {
                self.at = one.at();
                self.all(deep + 1);
                let with: Vec<Val> = kinds.iter().map(|one| self.val(one)).collect();
                ends.push((self.at, with));
                self.known.truncate(known);
            }
            let params: Vec<(Reg, Kind)> = kinds.iter().map(|one| (self.reg(one.clone()), one.clone())).collect();
            let to = self.block(params);
            // One of them may end by itself
            let goes_on = self.dice.roll(6);
            for (at, (from, with)) in ends.into_iter().enumerate() {
                self.function.blocks[from].end = if at as u64 == goes_on { End::Give(None) } else { End::Goto(Jump { to, with }) };
            }
            self.at = to.at();
        }

        fn goes_round(&mut self, deep: u32) {
            let kind = [Kind::Num(64), Kind::Address, pair()][self.dice.roll(3) as usize].clone();
            let begin = self.val(&kind);
            let known = self.known.len();
            let (count, carried) = (self.reg(Kind::Num(64)), self.reg(kind.clone()));
            let head = self.block(vec![(count, Kind::Num(64)), (carried, kind.clone())]);
            self.function.blocks[self.at].end = End::Goto(Jump { to: head, with: vec![Val::Num(0, 64), begin] });
            self.at = head.at();
            self.all(deep + 1);
            let (next, is_more) = (self.val(&kind), { self.function.registers += 2; Reg::after(self.function.registers - 2) });
            self.put(What::Math { to: is_more, op: Math::Add, bits: 64, a: Val::Reg(count), b: Val::Num(1, 64), big: Big::Wraps });
            let most = self.dice.roll(3) as u128;
            self.put(What::Compare { to: is_more + 1, op: Compare::AtMostU, bits: 64, a: Val::Reg(is_more), b: Val::Num(most, 64) });
            let from = self.at;
            let out = self.block(vec![]);
            self.function.blocks[from].end = End::If { when: Val::Reg(is_more + 1), yes: Jump { to: head, with: vec![Val::Reg(is_more), next] }, no: Jump { to: out, with: vec![] } };
            // Whoever comes behind the loop may still use what was made in the head of it, but not what was made in a branch in there, and that's gone already
            if self.dice.roll(2) == 0 {
                self.known.truncate(known);
            }
            self.at = out.at();
        }
    }

    fn made_up(seed: u64) -> Function {
        let function = Function { symbol: SymId::new(0), place: Place::default(), is_ours: false, params: vec![(Reg::new(0), Kind::Num(64)), (Reg::new(1), Kind::Address)], inputs: Ok(vec![]), answer: None, registers: 2, blocks: vec![Block { params: vec![], steps: vec![], end: End::Never }].into(), looks: vec![] };
        let mut make = Make { dice: Dice(seed), function, at: 0, known: vec![(Reg::new(0), Kind::Num(64)), (Reg::new(1), Kind::Address)], hands_on: false };
        make.hands_on = make.dice.roll(2) == 0;
        make.all(0);
        let at = make.at;
        make.function.blocks[at].end = End::Give(None);
        make.function
    }

    /// A number, and the rooms whose address somebody could find out by it.
    #[derive(Clone, Copy, Default, Debug)]
    struct Word(u64, u64);

    #[derive(Clone, Debug)]
    enum Value {
        One(Word),
        Two(Word, Word),
    }

    struct Memory {
        from: u64,
        bytes: Vec<(u8, u64)>,
    }

    /// Runs a function with real numbers and places. Whoever gets called writes into every room whose address anybody could have by then.
    struct Run<'a> {
        dice: Dice,
        function: &'a Function,
        regs: Vec<Option<Value>>,
        rooms: Vec<Memory>,
        /// For each register, the room that it made last.
        last: BTreeMap<Reg, usize>,
        out: u64,
        again_same: bool,
    }

    impl Run<'_> {
        fn word(&self, val: &Val) -> Option<Word> {
            match val {
                Val::Reg(reg) => if let Some(Value::One(one)) = self.regs[reg.at()] { Some(one) } else { None },
                Val::Num(one, _) => Some(Word(*one as u64, 0)),
                Val::Sym(_, off) => Some(Word(self.rooms[0].from.wrapping_add(*off as u64), 1)),
                _ => None,
            }
        }

        fn value(&mut self, val: &Val) -> Option<Value> {
            match val {
                Val::Reg(reg) => self.regs[reg.at()].clone(),
                Val::Undefined(_) => Some(Value::Two(Word(self.dice.0, 0), Word(self.dice.0 >> 3, 0))),
                one => self.word(one).map(Value::One),
            }
        }

        /// `None`: that's no place where anything lies. Then the program is wrong, and nobody says anything about it.
        fn place(&self, at: u64, size: u64) -> Option<(usize, usize)> {
            self.rooms.iter().enumerate().find_map(|(room, one)| (at >= one.from && at.checked_add(size)? <= one.from + one.bytes.len() as u64).then(|| (room, (at - one.from) as usize)))
        }

        fn load(&self, at: u64, size: u64) -> Option<Word> {
            let (room, off) = self.place(at, size)?;
            let bytes = &self.rooms[room].bytes[off..off + size as usize];
            Some(Word(bytes.iter().rev().fold(0, |sum, one| sum << 8 | one.0 as u64), bytes.iter().fold(0, |sum, one| sum | one.1)))
        }

        fn store(&mut self, at: u64, size: u64, one: Word) -> Option<()> {
            let (room, off) = self.place(at, size)?;
            self.rooms[room].bytes[off..off + size as usize].iter_mut().enumerate().for_each(|(at, byte)| *byte = ((one.0 >> (8 * at)) as u8, one.1));
            Some(())
        }

        /// With these rooms, others get everything that's in there.
        fn gets_out(&mut self, more: u64) {
            self.out |= more | 1;
            loop {
                let before = self.out;
                for (at, room) in self.rooms.iter().enumerate() {
                    if self.out >> at & 1 == 1 {
                        self.out |= room.bytes.iter().fold(0, |sum, one| sum | one.1);
                    }
                }
                if self.out == before {
                    return;
                }
            }
        }

        fn any(&mut self) -> Word {
            let known: Vec<usize> = (0..self.rooms.len()).filter(|one| self.out >> one & 1 == 1).collect();
            match self.dice.roll(3) {
                0 => {
                    let room = self.dice.one(&known);
                    Word(self.rooms[room].from + 8 * self.dice.roll(4), 1 << room)
                }
                _ => Word(self.dice.one(&[0, 1, 2, 7, 8, 1 << 40]), 0),
            }
        }

        fn others(&mut self) {
            for _ in 0..self.dice.roll(7) {
                let known: Vec<usize> = (0..self.rooms.len()).filter(|one| self.out >> one & 1 == 1).collect();
                let (room, off, one) = (self.dice.one(&known), 8 * self.dice.roll(6), self.any());
                _ = self.store(self.rooms[room].from + off, 8, one);
            }
        }

        /// Is that what it is?
        fn holds(&self, fact: &Fact, value: &Value) -> bool {
            match (fact, value) {
                (Fact::Any, _) => true,
                (Fact::OneOf(all), value) => all.is_empty() || all.iter().any(|one| self.holds(one, value)),
                (Fact::Num(a), Value::One(b)) => *a == b.0,
                (Fact::At(room, off), Value::One(one)) => {
                    let made = self.function.blocks.iter().flat_map(|one| &one.steps).filter_map(|one| if let What::Room { to, .. } = one.what { Some(to) } else { None }).nth(*room as usize);
                    made.and_then(|one| self.last.get(&one)).is_some_and(|at| self.rooms[*at].from.wrapping_add(*off as u64) == one.0)
                }
                (Fact::Named(_, off), Value::One(one)) => self.rooms[0].from.wrapping_add(*off as u64) == one.0,
                (Fact::Many(all), Value::Two(a, b)) => all.iter().all(|(at, fact)| self.holds(fact, &Value::One(if *at == 0 { *a } else { *b }))),
                (Fact::Never | Fact::Num(_) | Fact::At(..) | Fact::Named(..) | Fact::Many(_), _) => false,
            }
        }

        /// `None`: it did something undefined, or it takes too long.
        fn step(&mut self, what: &What) -> Option<()> {
            let (to, made) = match what {
                What::Math { to, op, bits, a, b, .. } => {
                    let (a, b) = (self.word(a)?, self.word(b)?);
                    // Everybody knows the lowest bits of an address that lies at a multiple of something
                    let align = |one: Word| if one.1.count_ones() == 1 { self.align(one.1.trailing_zeros() as usize) } else { 1 };
                    let is_plain = *op == Math::And && (b.1 == 0 && b.0 < align(a) || a.1 == 0 && a.0 < align(b)) || *op == Math::RemU && b.0.is_power_of_two() && b.0 <= align(a);
                    (to, Value::One(Word(made_of(*op, *bits, a.0, b.0)?, if is_plain { 0 } else { a.1 | b.1 })))
                }
                What::Compare { to, op, bits, a, b } => {
                    let (a, b) = (self.word(a)?, self.word(b)?);
                    let is_null = matches!(op, Compare::Equal | Compare::Differs) && (a.0 == 0 && a.1 == 0 || b.0 == 0 && b.1 == 0);
                    (to, Value::One(Word(compare(*op, *bits, a.0, b.0) as u64, if is_null { 0 } else { a.1 | b.1 })))
                }
                What::Turn { to, how, from, into, a } => {
                    let a = self.word(a)?;
                    let align = if a.1.count_ones() == 1 { self.align(a.1.trailing_zeros() as usize) } else { 1 };
                    let made = match (how, from, into) {
                        (Turn::Cut, _, Kind::Num(bits)) => Word(a.0 & mask(*bits), if *bits < 32 && 1 << *bits <= align { 0 } else { a.1 }),
                        (Turn::WiderS, Kind::Num(old), Kind::Num(bits)) => Word(signed(*old, a.0) as u64 & mask(*bits), a.1),
                        _ => a,
                    };
                    (to, Value::One(made))
                }
                What::Choose { to, when, yes, no, .. } => {
                    let when = self.word(when)?;
                    (to, self.value(if when.0 != 0 { yes } else { no })?)
                }
                What::Room { to, size: _, align, .. } => {
                    let old = self.last.get(to).copied().filter(|_| self.again_same);
                    let at = old.unwrap_or(self.rooms.len());
                    if old.is_none() {
                        // Anywhere, and never at neat distances: otherwise the sum of two addresses lies in a third room
                        self.dice.roll(2);
                        let from = (self.dice.0 >> 18 | 1 << 45) / 16 * 16 + align;
                        let bytes = (0..48).map(|_| (self.dice.one(&[0, 0, 1, 7, 99]), 0)).collect();
                        self.rooms.push(Memory { from: from / align * align, bytes });
                        // More than that have no room in the bits
                        if at > 60 {
                            return None;
                        }
                    }
                    self.last.insert(*to, at);
                    (to, Value::One(Word(self.rooms[at].from, 1 << at)))
                }
                What::Move { to, from, plus, by, .. } => {
                    let from = self.word(from)?;
                    let mut sum = Word(from.0.wrapping_add(*plus as u64), from.1);
                    for (val, scale) in by {
                        let one = self.word(val)?;
                        sum = Word(sum.0.wrapping_add(one.0.wrapping_mul(*scale as u64)), sum.1 | one.1);
                    }
                    (to, Value::One(sum))
                }
                What::Load { to, kind, at, .. } => {
                    let at = self.word(at)?;
                    (to, Value::One(self.load(at.0, size(kind) as u64)?))
                }
                What::Store { kind, val, at, .. } => {
                    let (at, val) = (self.word(at)?, self.value(val)?);
                    match val {
                        Value::One(one) => self.store(at.0, size(kind) as u64, one)?,
                        Value::Two(a, b) => {
                            self.store(at.0, 8, a)?;
                            self.store(at.0.wrapping_add(8), 8, b)?;
                        }
                    }
                    self.gets_out(0);
                    return Some(());
                }
                What::Copy { to, from, size, .. } => {
                    let (to, from, size) = (self.word(to)?, self.word(from)?, self.word(size)?.0);
                    if size > 0 {
                        let (a, b) = (self.place(to.0, size)?, self.place(from.0, size)?);
                        let bytes = self.rooms[b.0].bytes[b.1..b.1 + size as usize].to_vec();
                        self.rooms[a.0].bytes[a.1..a.1 + size as usize].copy_from_slice(&bytes);
                    }
                    self.gets_out(0);
                    return Some(());
                }
                What::Fill { at, byte, size } => {
                    let (at, byte, size) = (self.word(at)?, self.word(byte)?, self.word(size)?.0);
                    if size > 0 {
                        let a = self.place(at.0, size)?;
                        self.rooms[a.0].bytes[a.1..a.1 + size as usize].fill((byte.0 as u8, byte.1));
                    }
                    return Some(());
                }
                What::Put { to, into, at, val } => {
                    let (Value::Two(a, b), one) = (self.value(into)?, self.word(val)?) else { return None };
                    (to, if at[0] == 0 { Value::Two(one, b) } else { Value::Two(a, one) })
                }
                What::Pick { to, from, at } => {
                    let Value::Two(a, b) = self.value(from)? else { return None };
                    (to, Value::One(if at[0] == 0 { a } else { b }))
                }
                What::Call { to, args, .. } => {
                    for (val, _) in args {
                        let more = match self.value(val)? {
                            Value::One(one) => one.1,
                            Value::Two(a, b) => a.1 | b.1,
                        };
                        self.gets_out(more);
                    }
                    self.gets_out(0);
                    self.others();
                    let one = self.any();
                    (to.as_ref()?, Value::One(one))
                }
                What::FloatMath { .. } | What::FloatCompare { .. } | What::Free { .. } | What::Unknown { .. } | What::Assume { .. } => return None,
            };
            self.regs[to.at()] = Some(made);
            Some(())
        }

        fn align(&self, room: usize) -> u64 {
            let made = self.last.iter().find(|one| *one.1 == room).map(|one| *one.0);
            let found = self.function.blocks.iter().flat_map(|one| &one.steps).find_map(|one| match one.what {
                What::Room { to, align, .. } if Some(to) == made => Some(align),
                _ => None,
            });
            found.unwrap_or(1)
        }
    }

    /// Everybody who gets called, and with what. The same others do the same each time, so a function that's the same calls the same.
    fn calls(seed: u64, function: &Function) -> Vec<String> {
        let mut dice = Dice(seed | 1);
        let named = Memory { from: 1 << 50, bytes: (0..64).map(|_| (dice.one(&[0, 1, 7]), 0)).collect() };
        let mut run = Run { dice, function, regs: vec![None; function.registers as usize], rooms: vec![named], last: BTreeMap::new(), out: 1, again_same: true };
        run.regs[0] = Some(Value::One(run.any()));
        run.regs[1] = Some(Value::One(Word(run.rooms[0].from + 8, 1)));
        let (mut at, mut steps, mut all) = (0, 0, vec![]);
        loop {
            let block = &function.blocks[at];
            for step in &block.steps {
                steps += 1;
                if let What::Call { args, .. } = &step.what {
                    all.push(args.iter().map(|one| format!("{:x?}", run.value(&one.0))).collect::<Vec<_>>().join(" "));
                }
                if steps > 300 || run.step(&step.what).is_none() {
                    return all;
                }
            }
            let Some(jump) = (match &block.end {
                End::Goto(one) => Some(one),
                End::If { when, yes, no } => run.word(when).map(|one| if one.0 != 0 { yes } else { no }),
                End::Switch { on, cases, other, .. } => run.word(on).map(|known| cases.iter().find(|one| one.0 as u64 == known.0).map_or(other, |one| &one.1)),
                End::Never => {
                    all.push("nobody should get here".into());
                    None
                }
                End::Give(_) | End::Crash(..) => None,
            }) else {
                return all;
            };
            let Some(with) = jump.with.iter().map(|one| run.value(one)).collect::<Option<Vec<Value>>>() else { return all };
            at = jump.to.at();
            function.blocks[at].params.iter().zip(with).for_each(|((reg, _), value)| run.regs[reg.at()] = Some(value));
        }
    }

    /// How many facts there were, and how many ways were sure. It breaks off at the first one that isn't so.
    fn runs(seed: u64, function: &Function, sure: &Sure) -> (usize, usize) {
        let (mut facts, mut ways, mut dice) = (0, 0, Dice(seed | 1));
        let named = Memory { from: 1 << 50, bytes: (0..64).map(|_| (dice.one(&[0, 1, 7]), 0)).collect() };
        let again_same = dice.roll(2) == 0;
        let mut run = Run { dice, function, regs: vec![None; function.registers as usize], rooms: vec![named], last: BTreeMap::new(), out: 1, again_same };
        run.regs[0] = Some(Value::One(run.any()));
        run.regs[1] = Some(Value::One(Word(run.rooms[0].from + 8, 1)));
        let (mut at, mut steps) = (0, 0);
        loop {
            let block = &function.blocks[at];
            let Some(start) = &sure.starts[at] else { panic!("{seed}: nobody should get to block {at}\n{function:#?}") };
            for ((room, off), (kind, fact)) in &start.lies {
                let made = function.blocks.iter().flat_map(|one| &one.steps).filter_map(|one| if let What::Room { to, .. } = one.what { Some(to) } else { None }).nth(*room as usize).unwrap();
                let Some(room_at) = run.last.get(&made) else {
                    // It hasn't been made on this way, and then nobody says that it's so for sure
                    assert!(matches!(fact, Fact::OneOf(all) if all.is_empty() || all.contains(&Fact::Any)), "{seed}: {fact:?} lies in room {room} at {off}, and there's none yet");
                    continue;
                };
                let from = run.rooms[*room_at].from;
                // Who writes beyond the end of a room does something undefined, and so nobody has put anything there
                let Some(one) = run.load(from.wrapping_add(*off as u64), size(kind) as u64) else { continue };
                assert!(run.holds(fact, &Value::One(one)), "{seed}: at the beginning of block {at}, {fact:?} lies in room {room} at {off}, and it's {one:x?}\n{function:#?}");
                facts += 1;
            }
            for step in &block.steps {
                steps += 1;
                if steps > 400 || run.step(&step.what).is_none() {
                    return (facts, ways);
                }
                let to = match &step.what {
                    What::Math { to, .. } | What::Compare { to, .. } | What::Turn { to, .. } | What::Choose { to, .. } | What::Pick { to, .. } | What::Put { to, .. } | What::Room { to, .. } | What::Move { to, .. } | What::Load { to, .. } => to,
                    What::Call { to: Some(to), .. } => to,
                    _ => continue,
                };
                let (fact, value) = (&sure.facts[to.at()], run.regs[to.at()].clone().unwrap());
                assert!(run.holds(fact, &value), "{seed}: register {to:?} is {fact:?}, and it's {value:x?} in block {at}\n{function:#?}");
                facts += (*fact != Fact::Any) as usize;
            }
            let Some(jump) = (match &block.end {
                End::Goto(one) => Some(one),
                End::If { when, yes, no } => run.word(when).map(|one| if one.0 != 0 { yes } else { no }),
                End::Switch { on, cases, other, .. } => run.word(on).map(|known| cases.iter().find(|one| one.0 as u64 == known.0).map_or(other, |one| &one.1)),
                End::Give(_) | End::Crash(..) | End::Never => None,
            }) else {
                return (facts, ways);
            };
            if let Some(only) = sure.only(&block.end) {
                assert!(std::ptr::eq(only, jump), "{seed}: block {at} goes to {}, and not to {}\n{function:#?}", jump.to.at(), only.to.at());
                ways += 1;
            }
            let Some(all) = jump.with.iter().map(|one| run.value(one)).collect::<Option<Vec<Value>>>() else { return (facts, ways) };
            at = jump.to.at();
            for ((reg, _), value) in function.blocks[at].params.iter().zip(all) {
                let fact = &sure.facts[reg.at()];
                run.regs[reg.at()] = Some(value.clone());
                assert!(run.holds(fact, &value), "{seed}: register {reg:?} comes into block {at} as {fact:?}, and it's {value:x?}\n{function:#?}");
                facts += (*fact != Fact::Any) as usize;
            }
        }
    }

    /// Made-up functions, each run a few times with real numbers, and with others who write wherever they can. What's said to be sure has to be so each time.
    #[test]
    fn what_is_sure_is_so() {
        let many = std::env::var("HOLDS_DICE").ok().and_then(|one| one.parse::<u64>().ok()).unwrap_or(20_000);
        let (mut facts, mut ways, mut left, mut changed, mut several, mut maybe) = (0, 0, 0, 0, 0, 0);
        for seed in 1..=many {
            let function = made_up(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
            // And once more with all that `inputs` remembers besides. That may be too much where this isn't
            if let Some(sure) = solve(&function, &|_| true, &|_| vec![], if seed % 2 == 0 { MOST_INPUTS } else { 3 }) {
                several += sure.facts.iter().filter(|one| matches!(one, Fact::OneOf(all) if !all.is_empty() && !all.contains(&Fact::Any))).count();
                maybe += sure.facts.iter().filter(|one| matches!(one, Fact::OneOf(all) if all.contains(&Fact::Any))).count();
                (0..3).for_each(|again| _ = runs((seed * 53 + again).wrapping_mul(0xd134_2543_de82_ef95) | 1, &function, &sure));
            } else {
                left += 1;
            }
            let Some(sure) = solve(&function, &|_| true, &|_| vec![], 1) else {
                left += 1;
                continue;
            };
            for again in 0..6 {
                let (more, sure_ways) = runs((seed * 31 + again).wrapping_mul(0xd134_2543_de82_ef95) | 1, &function, &sure);
                (facts, ways) = (facts + more, ways + sure_ways);
            }
            let mut new = function.clone();
            if let Some(found) = find(&function, &|_| true) {
                change(&mut new, found);
                changed += 1;
                for again in 0..3 {
                    let one = (seed * 77 + again).wrapping_mul(0xa076_1d64_78bd_642f) | 1;
                    let (old, new) = (calls(one, &function), calls(one, &new));
                    assert!(old == new, "{seed}: it calls {new:?}, and before that {old:?}\n{function:#?}");
                }
            }
        }
        println!("{many} functions, {left} of them too much: {facts} facts, {ways} sure ways, {changed} changed, {several} are one of several, and {maybe} one of them or something else");
        // Otherwise it says nothing
        assert!(facts > 20 * many as usize && ways > many as usize / 2 && changed > many as usize / 20 && left < many as usize / 50 && several > many as usize / 20 && maybe > many as usize / 20, "{several} and {maybe} of several, {facts} facts, {ways} sure ways, {left} too much");
    }
}
