//! Puts functions of the library that call what they're handed into whoever calls them. Only the second way of the search for needs looks at that, see `needs.rs`.
//!
//! `format!` makes a list of functions that print, and a function of the library calls them out of that list, with the room for the text in its hands. Looked at by itself, it calls functions that only its caller
//! knows, and those could do anything with that room. Inside of its caller, it's clear which ones they are. It stays the same program: a call becomes a jump to a copy of its blocks, and where it gives something
//! back, it jumps back. So nothing is believed here that wasn't known before.

use super::check::in_parallel;
use super::circles;
use super::form::{Block, BlockId, End, Function, Jump, Kind, Place, Reg, Step, SymId, Text, Thrown, Unit, Val, What, Who};
use super::needs::{vals_at_end, vals_of};
use super::program::{Fun, Program, Target, function, global, names_in};
use super::look::Calls;
use super::words::Needs;
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::Arc;

/// The file of each step that has come out of the library: it isn't the project's own, whoever it's in now.
pub const INSIDE: u32 = u32::MAX;
/// So many steps a function may have with everything that has come into it. Whatever doesn't fit any more stays a call. If all of them together would have more than `MOST_IN_ALL`, it's the next smaller one for each of them,
/// so a large project doesn't run out of memory: then less goes in, and where too little goes in, the first way's answer stays.
pub const MOST: [usize; 9] = [6000, 4000, 2500, 1500, 900, 500, 250, 100, 0];
/// About 1 GB.
pub const MOST_IN_ALL: usize = 5_000_000;

/// What changes by that. It stands beside the program until everything is done: a unit with a whole library in it takes long to copy, and it would have to be for each function in it.
#[derive(Default)]
pub struct Changes {
    pub bodies: FxHashMap<Fun, Function>,
    /// For each unit: the names that come on top of its own ones, and what they mean there.
    pub names: FxHashMap<u32, Vec<(Text, Target)>>,
    /// What a list says about those that have been put into each of them.
    pub listed: FxHashMap<Fun, Needs>,
}

struct Putting<'a> {
    program: &'a Program,
    units: &'a [Arc<Unit>],
    new: Changes,
}

impl Putting<'_> {
    /// One of the names that have come on top.
    fn added(&self, unit: u32, name: SymId) -> Option<&(Text, Target)> {
        let at = name.at().checked_sub(self.units[unit as usize].symbols.len())?;
        Some(&self.new.names[&unit][at])
    }

    fn target(&self, unit: u32, name: SymId) -> Target {
        self.added(unit, name).map_or_else(|| self.program.target(unit, name), |one| one.1)
    }

    fn text(&self, unit: u32, name: SymId) -> &Text {
        self.added(unit, name).map_or_else(|| self.units[unit as usize].name(name), |one| &one.0)
    }

    /// A name in this unit (`into`) that means what `name` means in another one (`from`).
    fn import(&mut self, into: u32, from: u32, name: SymId) -> SymId {
        let one = (self.text(from, name).clone(), self.target(from, name));
        let (own, all) = (self.units[into as usize].symbols.len(), self.new.names.entry(into).or_default());
        all.push(one);
        SymId::new(own + all.len() - 1)
    }
}

/// Into each of these, into whatever they lead to in the project (closures, mostly), and into those of the library that get followed by themselves, because nobody can get a copy of them: somebody reaches them by their address, such
/// as the ones that print, or they still get called afterwards, since they call themselves (`quicksort`) or didn't fit. All others of the library stay as they are, or there would be a copy of half the library in each of them.
pub fn put_in(program: &mut Program, into: &[Fun], most: &[usize], most_in_all: usize) {
    let units = program.units();
    let mut all = Putting { program, units: &units, new: Changes::default() };
    put_all(&mut all, into, most, most_in_all);
    let new = all.new;
    drop(units);
    program.put(new);
}

fn put_all(putting: &mut Putting, into: &[Fun], most: &[usize], most_in_all: usize) {
    let program = putting.program;
    let order = all_below(program, into);
    let places: FxHashMap<Target, usize> = order.iter().enumerate().map(|(at, one)| (*one, at)).collect();
    let next: Vec<Vec<usize>> = order.iter().map(|one| called(program, *one).iter().filter_map(|one| places.get(one).copied()).collect()).collect();
    // Whatever a circle calls has a smaller number, and only somebody with a smaller number goes into anybody. So nothing ever gets into itself. Only calls by name count, since nobody else gets copied: who stands in a table that
    // somebody mentions (`String::write_fmt` in the one of its `dyn Write`) isn't called by that
    let numbers = circles::numbers(&next);
    let mut all: Vec<(usize, Fun)> = order.iter().zip(&numbers).filter_map(|(one, number)| if let Target::Fun(fun) = one { Some((*number, *fun)) } else { None }).collect();
    all.sort_unstable();
    let mut lib = Library { number: all.iter().map(|one| (one.1, one.0)).collect(), ..Library::default() };
    let mut by_address: FxHashSet<Target> = FxHashSet::default();
    for one in &order {
        if let Target::Glob(glob) = one {
            global(&putting.units[glob.0 as usize], *glob).parts.iter().for_each(|one| names_in(&one.1, &mut |name| _ = by_address.insert(program.target(glob.0, name))));
        }
    }
    for &(_, fun) in &all {
        crate::alone::goes_on();
        let body = function(&putting.units[fun.0 as usize], fun);
        let mut see = |val: &Val| names_in(val, &mut |name| _ = by_address.insert(program.target(fun.0, name)));
        for block in &body.blocks {
            block.steps.iter().for_each(|step| vals_of(&step.what, &mut see));
            vals_at_end(&block.end, &mut see);
        }
        if body.blocks.iter().flat_map(|one| &one.steps).any(|step| calls_some(putting, fun.0, &step.what, &lib.hands_on)) {
            lib.hands_on.insert(fun);
        }
        let goes_in = !body.is_ours && (lib.hands_on.contains(&fun) || program.goes_in(fun)) && !body.blocks.is_empty() && is_plain(body);
        lib.sizes.extend(goes_in.then(|| (fun, size(body))));
    }
    let is_ours = |one: &Fun| function(&putting.units[one.0 as usize], *one).is_ours;
    let into: Vec<Fun> = all.iter().map(|one| one.1).filter(|one| is_ours(one) && lib.hands_on.contains(one)).collect();
    let is_reached = |one: &Fun| by_address.contains(&Target::Fun(*one)) && lib.hands_on.contains(one) && !is_ours(one);
    let more: Vec<Fun> = all.iter().map(|one| one.1).filter(is_reached).collect();
    for &most in most {
        putting.new = Changes::default();
        let mut sum = 0;
        for fun in &into {
            crate::alone::goes_on();
            if let Some(new) = with_library(putting, *fun, most, &lib) {
                sum += size(&new);
                putting.new.bodies.insert(*fun, new);
            }
            if sum > most_in_all {
                break;
            }
        }
        if sum <= most_in_all {
            // Whoever is still called in one of them, and so gets followed by himself. In the order in which they turn up, so it's the same each time
            let calls = |putting: &Putting, fun: Fun, body: &Function| {
                let names = body.blocks.iter().flat_map(|one| &one.steps).filter_map(|one| one.what.calls());
                let is_left = |name: &SymId| putting.program.outside(putting.text(fun.0, *name)).is_none();
                let funs = names.filter(is_left).filter_map(|name| if let Target::Fun(one) = putting.target(fun.0, name) { Some(one) } else { None });
                funs.filter(|one| lib.hands_on.contains(one) && !is_ours(one)).collect::<Vec<Fun>>()
            };
            let mut todo: std::collections::VecDeque<Fun> = more.iter().copied().collect();
            for fun in &into {
                let body = putting.new.bodies.get(fun).unwrap_or_else(|| function(&putting.units[fun.0 as usize], *fun));
                todo.extend(calls(putting, *fun, body));
            }
            let mut seen: FxHashSet<Fun> = FxHashSet::default();
            while let Some(fun) = todo.pop_front() {
                if !seen.insert(fun) {
                    continue;
                }
                crate::alone::goes_on();
                let new = with_library(putting, fun, most, &lib);
                todo.extend(calls(putting, fun, new.as_ref().unwrap_or_else(|| function(&putting.units[fun.0 as usize], fun))));
                let Some(new) = new else { continue };
                sum += size(&new);
                if sum > most_in_all {
                    break;
                }
                putting.new.bodies.insert(fun, new);
            }
            // Now that whoever asks and whoever answers stand in the same function, it's clear which way some of them go
            let all: Vec<Fun> = putting.new.bodies.keys().copied().collect();
            let sure = in_parallel(&all, |fun| {
                crate::alone::goes_on();
                super::sure::find(&putting.new.bodies[fun], &|name| putting.target(fun.0, name) != Target::Outside)
            });
            let many = sure.iter().flatten().count();
            for (fun, found) in all.iter().zip(sure) {
                if let (Some(body), Some(found)) = (putting.new.bodies.get_mut(fun), found) {
                    super::sure::change(body, found);
                }
            }
            if std::env::var_os("HOLDS_TIMES").is_some() {
                eprintln!("{many} functions with a way or a number that's sure");
                eprintln!("{sum} steps in {} functions, up to {most} in each; a step has {} bytes", putting.new.bodies.len(), size_of::<Step>());
            }
            return;
        }
    }
}

/// Everybody who's called from there.
#[derive(Default)]
struct Library {
    /// The circle of each one.
    number: FxHashMap<Fun, usize>,
    /// They call something out of a value, or somebody who does.
    hands_on: FxHashSet<Fun>,
    /// The ones of them that can go into somebody, and how large they are.
    sizes: FxHashMap<Fun, usize>,
}

/// The functions that this one calls by their names.
fn called(program: &Program, one: Target) -> Vec<Target> {
    let Target::Fun(fun) = one else { return vec![] };
    let unit = program.unit(fun.0);
    let all = function(&unit, fun).blocks.iter().flat_map(|one| &one.steps);
    let mut found: Vec<Target> = all.filter_map(|step| step.what.calls()).map(|name| program.target(fun.0, name)).collect();
    found.sort_unstable();
    found.dedup();
    found
}

fn below(program: &Program, one: Target) -> Vec<Target> {
    let mut found = vec![];
    match one {
        Target::Fun(fun) => {
            let unit = program.unit(fun.0);
            for block in &function(&unit, fun).blocks {
                for step in &block.steps {
                    if let Some(name) = step.what.calls() {
                        found.push(program.target(fun.0, name));
                    }
                    vals_of(&step.what, &mut |val| names_in(val, &mut |name| found.push(program.target(fun.0, name))));
                }
                vals_at_end(&block.end, &mut |val| names_in(val, &mut |name| found.push(program.target(fun.0, name))));
            }
        }
        Target::Glob(glob) => global(&program.unit(glob.0), glob).parts.iter().for_each(|one| names_in(&one.1, &mut |name| found.push(program.target(glob.0, name)))),
        Target::Outside => {}
    }
    found.sort_unstable();
    found.dedup();
    found.retain(|one| *one != Target::Outside);
    found
}

fn all_below(program: &Program, from: &[Fun]) -> Vec<Target> {
    let (mut found, mut seen): (Vec<Target>, FxHashSet<Target>) = (vec![], FxHashSet::default());
    let mut todo: Vec<Target> = from.iter().map(|one| Target::Fun(*one)).collect();
    while let Some(one) = todo.pop() {
        if seen.insert(one) {
            found.push(one);
            todo.extend(below(program, one));
        }
    }
    found
}

/// Does this step call something out of a value, or somebody who does?
fn calls_some(all: &Putting, unit: u32, what: &What, hands_on: &FxHashSet<Fun>) -> bool {
    let What::Call { who, .. } = what else { return false };
    let Who::Known(name) = who else { return true };
    // Somebody whom nobody knows is open wherever he's called
    all.program.outside(all.text(unit, *name)).map_or_else(|| matches!(all.target(unit, *name), Target::Fun(one) if hands_on.contains(&one)), |one| one.open.is_none() && one.calls != Calls::Nobody)
}

/// Nothing in here crashes by itself, and no error gets thrown that it has made: so whatever goes wrong comes from a call, and that says where it goes on.
fn is_plain(one: &Function) -> bool {
    one.blocks.iter().all(|block| {
        let has_plain_end = !matches!(&block.end, End::Crash(_, Thrown::This(_) | Thrown::Plain));
        has_plain_end && block.steps.iter().all(|step| match &step.what {
            What::Math { big, .. } => !big.crashes(),
            What::Load { null_crashes, .. } | What::Store { null_crashes, .. } => !null_crashes,
            What::Compare { .. } | What::FloatMath { .. } | What::FloatCompare { .. } | What::Turn { .. } | What::Choose { .. } | What::Pick { .. } | What::Put { .. } | What::Room { .. } | What::Free { .. } | What::Move { .. } | What::Copy { .. } | What::Fill { .. } | What::Call { .. } | What::Unknown { .. } | What::Assume { .. } => true,
        })
    })
}

fn size(one: &Function) -> usize {
    one.blocks.iter().map(|one| one.steps.len() + 1).sum()
}

/// This function with the library functions in it that it calls, and with those that they call, the nearest first, as long as there's room. `None`: it calls none of them.
fn with_library(all: &mut Putting, fun: Fun, most: usize, lib: &Library) -> Option<Function> {
    let units = all.units;
    let old = function(&units[fun.0 as usize], fun);
    let (mut new, mut many) = (old.clone(), size(old));
    // For each block: how many functions it lies deep in, and the circle of the one that it's from
    let mut from: Vec<(u32, usize)> = vec![(0, lib.number[&fun]); new.blocks.len()];
    let mut names: FxHashMap<(u32, SymId), SymId> = FxHashMap::default();
    for depth in 0.. {
        let (mut at, mut is_over) = (0, true);
        // The old ones keep their numbers, and everything new comes behind them, also the rest of a block behind a call
        while at < new.blocks.len() {
            let (deep, own) = from[at];
            if deep == depth {
                is_over = false;
                let who = |step: &Step| {
                    let What::Call { who: Who::Known(name), args, .. } = &step.what else { return None };
                    let Target::Fun(one) = all.target(fun.0, *name) else { return None };
                    let is_right = many + lib.sizes.get(&one)? <= most && lib.number[&one] < own && all.program.outside(all.text(fun.0, *name)).is_none();
                    let params = &function(&units[one.0 as usize], one).params;
                    (is_right && params.len() == args.len() && std::iter::zip(params, args).all(|(a, b)| a.1 == b.1)).then_some(one)
                };
                if let Some((step, one)) = new.blocks[at].steps.iter().enumerate().find_map(|(at, step)| Some((at, who(step)?))) {
                    many += lib.sizes[&one] + 1;
                    let says = all.program.list_says(one);
                    if says != Needs::NOTHING {
                        *all.new.listed.entry(fun).or_default() |= says;
                    }
                    let mut named = |name: SymId| *names.entry((one.0, name)).or_insert_with(|| all.import(fun.0, one.0, name));
                    let other = function(&units[one.0 as usize], one);
                    put_at(&mut new, (at, step), other, &mut named);
                    from.push((depth, own));
                    from.extend(other.blocks.iter().map(|_| (depth + 1, lib.number[&one])));
                    from.push((depth, own));
                }
            }
            at += 1;
        }
        if is_over {
            break;
        }
    }
    (new.blocks.len() > old.blocks.len()).then_some(new)
}

/// A copy of this function in place of a call. `at`: in which block, and at which step.
fn put_at(new: &mut Function, at: (usize, usize), other: &Function, named: &mut impl FnMut(SymId) -> SymId) {
    let rest = new.blocks[at.0].steps.split_off(at.1 + 1);
    let Some(Step { what: What::Call { to, kind, args, if_crash, .. }, .. }) = new.blocks[at.0].steps.pop() else { unreachable!("somebody has just seen that it's a call") };
    let first = new.blocks.len();
    let mut copy = Copy { first: BlockId::new(first + 1), back: BlockId::new(first + 1 + other.blocks.len()), registers: new.registers, if_crash: if_crash.as_ref(), has_answer: to.is_some().then(|| kind.clone()) };
    let end = std::mem::replace(&mut new.blocks[at.0].end, End::Goto(Jump { to: BlockId::new(first), with: args.into_iter().map(|one| one.0).collect() }));
    let begin = Jump { to: copy.first, with: vec![] };
    new.blocks.push(Block { params: other.params.iter().map(|(reg, kind)| (*reg + copy.registers, kind.clone())).collect(), steps: vec![], end: End::Goto(begin) });
    new.blocks.extend(other.blocks.iter().map(|one| copy.block(one, named)));
    new.blocks.push(Block { params: to.iter().map(|to| (*to, kind.clone())).collect(), steps: rest, end });
    new.looks.extend(other.looks.iter().map(|one| *one + new.registers));
    new.registers += other.registers;
}

/// How a function gets copied into another one.
struct Copy<'a> {
    /// Its blocks begin here.
    first: BlockId,
    /// And there it goes on afterwards.
    back: BlockId,
    /// So many registers were there before.
    registers: u32,
    /// Where a crash in there goes, if it doesn't go out of the other one as well.
    if_crash: Option<&'a Jump>,
    has_answer: Option<Kind>,
}

impl Copy<'_> {
    fn block(&mut self, one: &Block, name: &mut impl FnMut(SymId) -> SymId) -> Block {
        let steps = one.steps.iter().map(|step| Step { place: Place { file: INSIDE, line: 0 }, what: self.step(&step.what, name) }).collect();
        let params = one.params.iter().map(|(reg, kind)| (*reg + self.registers, kind.clone())).collect();
        let end = match &one.end {
            End::Goto(jump) => End::Goto(self.jump(jump, name)),
            End::If { when, yes, no } => End::If { when: self.val(when, name), yes: self.jump(yes, name), no: self.jump(no, name) },
            End::Switch { on, bits, cases, other } => End::Switch { on: self.val(on, name), bits: *bits, cases: cases.iter().map(|one| (one.0, self.jump(&one.1, name))).collect(), other: self.jump(other, name) },
            End::Give(val) => {
                let val = val.as_ref().map(|one| self.val(one, name));
                let with = self.has_answer.iter().map(|kind| val.clone().unwrap_or(Val::Undefined(kind.clone()))).collect();
                End::Goto(Jump { to: self.back, with })
            }
            // What the last crash has brought along is still there for whoever goes on with it
            End::Crash(place, what) => match self.if_crash {
                Some(jump) if matches!(what, Thrown::Caught) => End::Goto(jump.clone()),
                _ => End::Crash(*place, what.clone()),
            },
            End::Never => End::Never,
        };
        Block { params, steps, end }
    }

    fn jump(&self, one: &Jump, name: &mut impl FnMut(SymId) -> SymId) -> Jump {
        Jump { to: BlockId::new(one.to.at() + self.first.at()), with: one.with.iter().map(|one| self.val(one, name)).collect() }
    }

    fn val(&self, one: &Val, name: &mut impl FnMut(SymId) -> SymId) -> Val {
        match one {
            Val::Reg(reg) => Val::Reg(*reg + self.registers),
            Val::Sym(one, off) => Val::Sym(name(*one), *off),
            Val::Many(all) => Val::Many(all.iter().map(|one| self.val(one, name)).collect()),
            Val::Num(..) | Val::Float(..) | Val::Undefined(_) | Val::Unknown(..) => one.clone(),
        }
    }

    fn step(&self, what: &What, name: &mut impl FnMut(SymId) -> SymId) -> What {
        let to = |one: &Reg| *one + self.registers;
        macro_rules! val {
            ($one:expr) => {
                self.val($one, name)
            };
        }
        match what {
            What::Math { to: at, op, bits, a, b, big } => What::Math { to: to(at), op: *op, bits: *bits, a: val!(a), b: val!(b), big: *big },
            What::Compare { to: at, op, bits, a, b } => What::Compare { to: to(at), op: *op, bits: *bits, a: val!(a), b: val!(b) },
            What::FloatMath { to: at, op, bits, a, b } => What::FloatMath { to: to(at), op: *op, bits: *bits, a: val!(a), b: val!(b) },
            What::FloatCompare { to: at, op, bits, a, b, or_nan } => What::FloatCompare { to: to(at), op: *op, bits: *bits, a: val!(a), b: val!(b), or_nan: *or_nan },
            What::Turn { to: at, how, from, into, a } => What::Turn { to: to(at), how: *how, from: from.clone(), into: into.clone(), a: val!(a) },
            What::Choose { to: at, kind, when, yes, no } => What::Choose { to: to(at), kind: kind.clone(), when: val!(when), yes: val!(yes), no: val!(no) },
            What::Pick { to: reg, from, at } => What::Pick { to: to(reg), from: val!(from), at: at.clone() },
            What::Put { to: reg, into, at, val } => What::Put { to: to(reg), into: val!(into), at: at.clone(), val: val!(val) },
            What::Room { to: at, size, align, is_local, is_zero } => What::Room { to: to(at), size: val!(size), align: *align, is_local: *is_local, is_zero: *is_zero },
            What::Free { at } => What::Free { at: val!(at) },
            What::Move { to: at, from, plus, by, within } => What::Move { to: to(at), from: val!(from), plus: *plus, by: by.iter().map(|one| (val!(&one.0), one.1)).collect(), within: *within },
            What::Load { to: reg, kind, at, null_crashes, is_head } => What::Load { to: to(reg), kind: kind.clone(), at: val!(at), null_crashes: *null_crashes, is_head: *is_head },
            What::Store { kind, val, at, null_crashes, is_head } => What::Store { kind: kind.clone(), val: val!(val), at: val!(at), null_crashes: *null_crashes, is_head: *is_head },
            What::Copy { to, from, size, is_apart } => What::Copy { to: val!(to), from: val!(from), size: val!(size), is_apart: *is_apart },
            What::Fill { at, byte, size } => What::Fill { at: val!(at), byte: val!(byte), size: val!(size) },
            What::Call { to: at, kind, who, args, if_crash } => What::Call {
                to: at.as_ref().map(to),
                kind: kind.clone(),
                who: match who {
                    Who::Known(one) => Who::Known(name(*one)),
                    Who::Value(one) => Who::Value(val!(one)),
                },
                args: args.iter().map(|one| (val!(&one.0), one.1.clone())).collect(),
                if_crash: match if_crash {
                    Some(jump) => Some(self.jump(jump, name)),
                    None => self.if_crash.cloned(),
                },
            },
            What::Unknown { to: at, kind, why, is_harmless } => What::Unknown { to: at.as_ref().map(to), kind: kind.clone(), why: why.clone(), is_harmless: *is_harmless },
            What::Assume { is_so } => What::Assume { is_so: val!(is_so) },
        }
    }
}

/// Is it a step that has come out of the library?
pub fn is_inside(step: &Step) -> bool {
    step.place.file == INSIDE
}
