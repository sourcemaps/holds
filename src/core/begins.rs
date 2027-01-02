//! What gets written once at the start and never again, such as the tables that Java fills in `<clinit>`.
//!
//! `Unit::begins` names the functions that run once, before anybody reads what they write. Each of them runs here, from nothing but zeros. If that
//! only goes one way, and everything in a global is known in the end, and nobody else can change it, then this global is a constant from here on.
//! Who can change it is found out here and not by the language parts: nobody else writes there, keeps an address that comes out of it, or hands it
//! to somebody that nobody can see.

use super::ask::{Checks, MOST_TRIES};
use super::check::in_parallel;
use super::form::{End, Global, Is, Jump, Kind, Reg, SymId, Symbol, Text, Unit, Val, What, Who};
use super::memory::{Atom, Memory, Obj, Object, Rest};
use super::needs::{vals_at_end, vals_of, written};
use super::program::{Fun, Glob, Program, Start, Target, function, global, names_in};
use super::view::{View, World};
use super::rules::{Book, mentions};
use super::run::{Again, Machine, Outcome, Path, Plan};
use super::work;
use super::look::Does;
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::Arc;

/// If a start goes more ways than this, nobody compares them.
const MOST_WAYS: usize = 16;

/// What a start has left behind: its globals, now constant, and what they lead to. Next to it, what the names in this unit mean.
struct Left {
    unit: Unit,
    links: Vec<Option<Target>>,
    /// Which global each of the first ones in the unit stands for.
    globals: Vec<Glob>,
    start: Start,
}

pub fn run(program: &mut Program) {
    let units = program.units();
    let firsts: Vec<Fun> = units.iter().enumerate().flat_map(|(at, unit)| unit.begins.iter().map(move |one| (at as u32, *one))).filter_map(|(unit, name)| match program.target(unit, name) {
        Target::Fun(one) => Some(one),
        Target::Glob(_) | Target::Outside => None,
    }).collect();
    if firsts.is_empty() {
        return;
    }
    program.starts.extend(&firsts);
    let mut owner: FxHashMap<Glob, Fun> = FxHashMap::default();
    let mut spoiled = Spoiled::default();
    for &first in &firsts {
        let written = uses(program, &units[first.0 as usize], first).into_iter().filter(|one| one.1).map(|one| one.0);
        for one in written.filter(|one| !global(&units[one.0 as usize], *one).is_constant && !program.is_outer(*one)) {
            if owner.insert(one, first).is_some_and(|other| other != first) {
                spoiled.add(&[(one, false)], "two starts write it", first);
            }
        }
    }
    // Everything that a start leads to. Before it's over, nobody sees what's in there. Whoever reads a global there may find that it isn't written yet
    let around: FxHashMap<Fun, FxHashSet<Target>> = firsts.iter().map(|one| (*one, all_below(program, *one))).collect();
    program.set_up = around.values().flatten().filter_map(|one| if let Target::Glob(one) = one { Some(*one) } else { None }).collect();
    for first in &firsts {
        for below in around[first].iter().filter(|one| **one != Target::Fun(*first)) {
            let Target::Fun(below) = *below else { continue };
            for (one, _) in uses(program, &units[below.0 as usize], below) {
                if owner.get(&one) == Some(first) {
                    spoiled.add(&[(one, false)], "it may get read before the start is over", below);
                }
            }
        }
    }
    owner.retain(|one, _| !spoiled.0.contains_key(one));
    let mut flow = Flow { program, units: &units, owner: &owner, spoiled, named: FxHashSet::default(), gets: FxHashMap::default(), gives: FxHashMap::default(), above: FxHashMap::default(), todo: vec![] };
    flow.everywhere();
    let spoiled = flow.spoiled;
    owner.retain(|one, _| !spoiled.0.contains_key(one));
    if std::env::var_os("HOLDS_WHY").is_some() {
        let name = |one: &Glob| units[one.0 as usize].name(global(&units[one.0 as usize], *one).symbol).clone();
        eprintln!("  {} starts write {} globals that nobody else changes", firsts.len(), owner.len());
        for (one, (why, fun)) in &spoiled.0 {
            eprintln!("  `{}` can still change: {why} (in `{}`)", name(one), units[fun.0 as usize].name(function(&units[fun.0 as usize], *fun).symbol));
        }
    }
    // Whatever one start needs from another one has to be there first
    let waits_for: FxHashMap<Fun, FxHashSet<Fun>> = firsts.iter().map(|first| {
        let needed = around[first].iter().filter_map(|one| match one {
            Target::Fun(fun) => Some(*fun).filter(|fun| around.contains_key(fun)),
            Target::Glob(glob) => owner.get(glob).copied(),
            Target::Outside => None,
        });
        (*first, needed.filter(|one| one != first).collect())
    }).collect();
    let mut writes: FxHashMap<Fun, Vec<Glob>> = FxHashMap::default();
    owner.iter().for_each(|(one, first)| writes.entry(*first).or_default().push(*one));
    writes.values_mut().for_each(|all| all.sort_unstable());
    let mut left: Vec<Fun> = firsts;
    left.sort_unstable();
    left.dedup();
    let mut seen: FxHashSet<Fun> = FxHashSet::default();
    loop {
        let (ready, others): (Vec<Fun>, Vec<Fun>) = left.into_iter().partition(|one| waits_for[one].is_subset(&seen));
        if ready.is_empty() {
            return; // the others wait for each other
        }
        let work: Vec<(Fun, Vec<Glob>)> = ready.iter().map(|first| (*first, writes.remove(first).unwrap_or_default())).collect();
        let found = in_parallel(&work, |(first, own)| work::caught(|| work::apart(work::QUICK, || run_one(program, *first, own, &spoiled.1)).0)?);
        for ((first, _), found) in std::iter::zip(work, found) {
            if let Some(Left { unit, links, globals, start }) = found {
                program.begun(first, unit, links, &globals, start);
            }
        }
        seen.extend(ready);
        left = others;
    }
}

fn names(program: &Program, one: Target) -> Vec<Target> {
    let mut found = vec![];
    mentions(program, one, &mut |_, _, target| found.push(target));
    found
}

fn all_below(program: &Program, first: Fun) -> FxHashSet<Target> {
    let mut seen = FxHashSet::from_iter([Target::Fun(first)]);
    let mut todo = vec![Target::Fun(first)];
    while let Some(one) = todo.pop() {
        todo.extend(names(program, one).into_iter().filter(|one| seen.insert(*one)));
    }
    seen
}

/// The globals that this function works with by their names: which of them, and whether it writes there. Only to mention one is nothing.
fn uses(program: &Program, unit: &Unit, one: Fun) -> Vec<(Glob, bool)> {
    let steps = || function(unit, one).blocks.iter().flat_map(|one| &one.steps);
    let mut leads: FxHashMap<Reg, SymId> = FxHashMap::default();
    let name = |leads: &FxHashMap<Reg, SymId>, val: &Val| match val {
        Val::Sym(name, _) => Some(*name),
        Val::Reg(reg) => leads.get(reg).copied(),
        Val::Num(..) | Val::Float(..) | Val::Many(_) | Val::Undefined(_) | Val::Unknown(..) => None,
    };
    // Until there's no new one, because blocks can stand in any order
    while steps().fold(false, |is_new, step| match &step.what {
        What::Move { to, from, by, .. } if by.is_empty() && !leads.contains_key(to) => name(&leads, from).is_some_and(|name| leads.insert(*to, name).is_none()) | is_new,
        What::Math { .. } | What::Compare { .. } | What::FloatMath { .. } | What::FloatCompare { .. } | What::Turn { .. } | What::Choose { .. } | What::Pick { .. } | What::Put { .. } | What::Room { .. } | What::Free { .. } | What::Move { .. } | What::Load { .. } | What::Store { .. } | What::Copy { .. } | What::Fill { .. } | What::Call { .. } | What::Unknown { .. } | What::Assume { .. } => is_new,
    }) {}
    let mut found = vec![];
    let mut see = |val: &Val, is_written: bool| {
        let mut all = vec![];
        names_in(val, &mut |name| all.push(name));
        all.extend(name(&leads, val));
        found.extend(all.into_iter().filter_map(|name| if let Target::Glob(one) = program.target(one.0, name) { Some((one, is_written)) } else { None }));
    };
    for step in steps() {
        match &step.what {
            What::Move { by, .. } if by.is_empty() => {}
            What::Store { val, at, .. } => {
                see(val, false);
                see(at, true);
            }
            what @ (What::Math { .. } | What::Compare { .. } | What::FloatMath { .. } | What::FloatCompare { .. } | What::Turn { .. } | What::Choose { .. } | What::Pick { .. } | What::Put { .. } | What::Room { .. } | What::Free { .. } | What::Move { .. } | What::Load { .. } | What::Copy { .. } | What::Fill { .. } | What::Call { .. } | What::Unknown { .. } | What::Assume { .. }) => vals_of(what, &mut |val| see(val, false)),
        }
    }
    function(unit, one).blocks.iter().for_each(|one| vals_at_end(&one.end, &mut |val| see(val, false)));
    found
}

/// Runs a start and looks at what these globals have in them then. That isn't kept, so only what's quick is worth it.
/// Others hold what lies behind those in `open`.
fn run_one(program: &Program, first: Fun, own: &[Glob], open: &FxHashSet<Glob>) -> Option<Left> {
    let book = Book::default();
    let world = World::unnoted(program, &book);
    let view = View::unnoted(&world);
    let mut plan = Plan::default();
    for _ in 0..MOST_TRIES {
        let mut machine = Machine::new(&view, Checks::new(FxHashSet::default(), vec![]));
        machine.plan = plan;
        machine.begin_again();
        let mut memory = Memory::default();
        let mut objects = vec![];
        for &one in own {
            let unit = program.unit(one.0);
            let Global { size, align, .. } = global(&unit, one);
            let size = machine.terms.number(*size as u128, 64);
            let obj = memory.add(Object::new(size, (*align).max(1), Rest::Zero));
            machine.by_global.insert((one, None), obj);
            objects.push(obj);
        }
        for (&one, &obj) in std::iter::zip(own, &objects) {
            memory.change(obj)?.pieces = machine.pieces_of(one);
        }
        let mut why = String::new();
        let ends = match machine.aside(&Path::new(memory), first, vec![]) {
            Ok(all) if all.len() <= MOST_WAYS => all.into_iter().filter_map(|one| match one {
                Outcome::Gives(path) => Some(Some(path)),
                Outcome::Crashes => None, // then nothing comes after it
                Outcome::Anything(doubt) => {
                    why = doubt.to_string();
                    Some(None)
                }
            }).collect::<Option<Vec<Path>>>(),
            Ok(_) => None,
            Err(stop) => {
                why = format!("{stop:?}, {:?}", machine.again);
                None
            }
        };
        if machine.explains {
            let why = ends.as_ref().map_or(why, |ends| format!("it has {} ways to its end", ends.len()));
            eprintln!("  the start `{}`: {why}", program.unit(first.0).name(function(&program.unit(first.0), first).symbol));
        }
        let is_new = match machine.again.take() {
            Some(Again::Skip(fun)) => machine.plan.skipped.insert(fun),
            Some(Again::Loop(fun, block)) => machine.plan.loops.insert((fun, block)),
            Some(Again::ByLines(_)) => false,
            None => {
                // Whatever ran out of work has no ends
                let mut ends = ends?;
                for path in &mut ends {
                    for (_, obj) in std::iter::zip(own, &objects).filter(|one| open.contains(one.0)) {
                        let pieces = path.memory.content(path.memory.peek(*obj)?);
                        machine.hold(&mut path.memory, &pieces).ok()?;
                    }
                }
                let look = |path: &Path, wanted: &[Glob]| look_at(program, &machine, &path.memory, first, own, &objects, wanted);
                if let [path] = &ends[..] {
                    return look(path, own);
                }
                // What each way leaves behind has to be the same. First each global for itself, and then all of them, because two may share a room
                let is_same = |wanted: &[Glob]| {
                    let mut all = ends.iter().map(|one| look(one, wanted).map(|one| format!("{:?} {:?} {:?}", one.unit, one.links, one.globals)));
                    let one = all.next().flatten();
                    one.is_some() && all.all(|other| other == one)
                };
                let wanted: Vec<Glob> = own.iter().copied().filter(|one| is_same(&[*one])).collect();
                return if is_same(&wanted) { look(ends.first()?, &wanted) } else { None };
            }
        };
        if !is_new {
            return None;
        }
        plan = machine.plan;
    }
    None
}

/// `wanted` are those of its own globals that somebody asks for.
fn look_at(program: &Program, machine: &Machine, memory: &Memory, first: Fun, own: &[Glob], objects: &[Obj], wanted: &[Glob]) -> Option<Left> {
    // Which rooms does each of them lead to? What nobody knows stays as it was before
    let Checks { used, has_unseen, crashes, touches, .. } = machine.checks;
    let start = Start { is_seen: true, needs: used, is_open: has_unseen, may_crash: crashes, changes_others: touches };
    let mut left = Left { unit: Unit::default(), links: vec![], globals: vec![], start };
    let mut kept: Vec<Obj> = vec![];
    for (&one, &obj) in std::iter::zip(own, objects).filter(|one| wanted.contains(one.0)) {
        let (mut seen, mut todo) = (vec![obj], vec![obj]);
        let is_known = loop {
            let Some(now) = todo.pop() else { break true };
            let Some(leads) = leads(machine, memory, now) else { break false };
            for one in leads {
                if !seen.contains(&one) {
                    seen.push(one);
                    todo.push(one);
                }
            }
        };
        if is_known {
            left.globals.push(one);
            kept.extend(seen.into_iter().filter(|one| !objects.contains(one)));
        } else if machine.explains {
            eprintln!("  `{}` isn't known after its start", program.unit(one.0).name(global(&program.unit(one.0), one).symbol));
        }
    }
    // The globals first, and then what they lead to
    let mut all: Vec<Obj> = std::iter::zip(own, objects).filter(|one| left.globals.contains(one.0)).map(|one| *one.1).collect();
    let many = all.len();
    left.start.changes_others |= many < own.len();
    kept.sort_unstable();
    kept.dedup();
    all.extend(kept);
    // One may lead to another global that isn't known. Its address is
    let others: FxHashMap<Obj, Glob> = machine.by_global.iter().map(|one| (*one.1, one.0.0)).collect();
    let start = program.unit(first.0).name(function(&program.unit(first.0), first).symbol).clone();
    for (at, obj) in all.iter().enumerate() {
        let name = match left.globals.get(at) {
            Some(one) if at < many => program.unit(one.0).name(global(&program.unit(one.0), *one).symbol).clone(),
            _ => format!("{start}.{at}").into(),
        };
        left.unit.symbols.push(Symbol { name, is: Is::Global(at as u32), is_private: true });
        left.links.push(None);
        let object = memory.peek(*obj)?;
        left.unit.globals.push(Global {
            symbol: SymId::new(at), size: machine.terms.value(object.size)? as u64, align: object.align, parts: vec![], is_constant: true, may_get_code: false, place: Default::default(),
        });
    }
    // What was only fetched for this has to be fetched again by its name
    let for_all = |name: &Text, one: Target| if machine.eyes.is_fetched(one) { machine.eyes.is_fetched_as(name, one).then_some(Target::Outside) } else { Some(one) };
    for (at, obj) in all.iter().enumerate() {
        let mut parts = vec![];
        for piece in &memory.peek(*obj)?.pieces {
            let mut link = |name, target| {
                left.unit.symbols.push(Symbol { name, is: Is::Elsewhere, is_private: true });
                left.links.push(Some(target));
                SymId::new(left.unit.symbols.len() - 1)
            };
            let (val, kind) = match piece.val {
                Atom::Num(one) => (Val::Num(machine.terms.value(one)?, piece.size as u8 * 8), Kind::Num(piece.size as u8 * 8)),
                Atom::Ptr(to, far) => {
                    let far = machine.terms.value(far)? as i64;
                    let name = match all.iter().position(|one| *one == to) {
                        Some(at) => SymId::new(at),
                        None => {
                            let one = *others.get(&to)?;
                            let name = machine.eyes.global(one).name().clone();
                            let target = for_all(&name, Target::Glob(one))?;
                            link(name, target)
                        }
                    };
                    (Val::Sym(name, far), Kind::Address)
                }
                Atom::Code(one) => {
                    let code = &machine.codes[one as usize];
                    (Val::Sym(link(code.name.clone(), for_all(&code.name, code.target)?), 0), Kind::Address)
                }
                // any other: then nobody takes for granted what the start has left
                _ => return None,
            };
            parts.push((piece.at, val, kind));
        }
        left.unit.globals[at].parts = parts;
    }
    Some(left)
}

/// The rooms that this one leads to, if everything in it is known and nobody else has its address.
fn leads(machine: &Machine, memory: &Memory, obj: Obj) -> Option<Vec<Obj>> {
    let object = memory.peek(obj)?;
    let covered: u64 = object.pieces.iter().map(|one| one.size).sum();
    let is_whole = object.rest == Rest::Zero || object.rest == Rest::Unset && machine.terms.value(object.size) == Some(covered as u128);
    if !is_whole || !object.is_settled() {
        return None;
    }
    let mut found = vec![];
    for piece in &object.pieces {
        match piece.val {
            Atom::Num(one) if piece.size <= 16 => _ = machine.terms.value(one)?,
            Atom::Ptr(to, far) => {
                machine.terms.value(far)?;
                if !to.is_global() {
                    found.push(to);
                }
            }
            Atom::Code(_) => {}
            // any other: then nobody takes for granted what the start has left
            _ => return None,
        }
    }
    Some(found)
}

/// Globals that somebody else may change, with the reason and the function where that happens. Then those where that's only true for what they lead to.
#[derive(Default)]
struct Spoiled(FxHashMap<Glob, (&'static str, Fun)>, FxHashSet<Glob>);

impl Spoiled {
    fn add(&mut self, all: &[(Glob, bool)], why: &'static str, fun: Fun) {
        for (one, is_behind) in all {
            if *is_behind { _ = self.1.insert(*one) } else { _ = self.0.entry(*one).or_insert((why, fun)) }
        }
    }
}

/// From which of the globals an address may come. `true`: it has been read out of there.
type From = Vec<(Glob, bool)>;

/// Follows addresses that come out of the globals, from function to function.
struct Flow<'a> {
    program: &'a Program,
    units: &'a [Arc<Unit>],
    owner: &'a FxHashMap<Glob, Fun>,
    spoiled: Spoiled,
    /// Functions that aren't only called by their names.
    named: FxHashSet<Fun>,
    gets: FxHashMap<Fun, Vec<From>>,
    gives: FxHashMap<Fun, From>,
    above: FxHashMap<Fun, FxHashSet<Fun>>,
    todo: Vec<Fun>,
}

fn add(to: &mut From, more: &[(Glob, bool)]) -> bool {
    let before = to.len();
    more.iter().for_each(|one| if !to.contains(one) { to.push(*one) });
    to.len() > before
}

impl Flow<'_> {
    fn everywhere(&mut self) {
        for (at, unit) in self.units.iter().enumerate() {
            let at = at as u32;
            for number in 0..unit.globals.len() as u32 {
                for one in names(self.program, Target::Glob(Glob(at, number))) {
                    match one {
                        Target::Glob(one) => self.spoiled.add(&[(one, false)], "another global has its address", self.owner.get(&one).copied().unwrap_or(Fun(at, 0))),
                        Target::Fun(one) => _ = self.named.insert(one),
                        Target::Outside => {}
                    }
                }
            }
            for (number, function) in unit.functions.iter().enumerate() {
                let one = Fun(at, number as u32);
                let mut is_about = false;
                mentions(self.program, Target::Fun(one), &mut |_, is_call, target| match target {
                    Target::Glob(one) => is_about |= self.owner.contains_key(&one),
                    Target::Fun(one) if !is_call => _ = self.named.insert(one),
                    // Also those that name no global themselves: one may come back as an answer
                    Target::Fun(below) => _ = self.above.entry(below).or_default().insert(one),
                    Target::Outside => {}
                });
                if is_about {
                    self.todo.push(one);
                }
                // It may do anything, also with everything that it could name
                if function.blocks.iter().flat_map(|one| &one.steps).any(|one| matches!(one.what, What::Unknown { is_harmless: false, .. })) {
                    let is_seen = |one: &&Glob| one.0 == at || !self.units[one.0 as usize].symbols[global(&self.units[one.0 as usize], **one).symbol.at()].is_private;
                    self.spoiled.add(&self.owner.keys().filter(is_seen).map(|one| (*one, false)).collect::<Vec<_>>(), "something here may do anything", one);
                }
            }
        }
        while let Some(one) = self.todo.pop() {
            self.through(one);
        }
    }

    fn val(&self, fun: Fun, from: &[From], val: &Val) -> From {
        match val {
            Val::Reg(one) => from[one.at()].clone(),
            Val::Many(all) => all.iter().fold(vec![], |mut sum, one| {
                add(&mut sum, &self.val(fun, from, one));
                sum
            }),
            // What a start does with its own globals gets seen when it runs
            Val::Sym(name, _) => match self.program.target(fun.0, *name) {
                Target::Glob(one) if self.owner.get(&one).is_some_and(|owner| *owner != fun) => vec![(one, false)],
                Target::Fun(_) | Target::Glob(_) | Target::Outside => vec![],
            },
            Val::Num(..) | Val::Float(..) | Val::Undefined(_) | Val::Unknown(..) => vec![],
        }
    }

    fn through(&mut self, fun: Fun) {
        let units = self.units;
        let function = function(&units[fun.0 as usize], fun);
        let mut from: Vec<From> = vec![vec![]; function.registers as usize];
        for ((reg, _), gets) in std::iter::zip(&function.params, self.gets.get(&fun).into_iter().flatten()) {
            from[reg.at()] = gets.clone();
        }
        let mut has_changed = true;
        while std::mem::take(&mut has_changed) {
            for block in &function.blocks {
                for step in &block.steps {
                    if let Some((to, more)) = self.step(fun, &from, &step.what) {
                        has_changed |= add(&mut from[to.at()], &more);
                    }
                }
                let mut jumps: Vec<&Jump> = block.steps.iter().filter_map(|one| one.what.if_crash()).collect();
                match &block.end {
                    End::Goto(jump) => jumps.push(jump),
                    End::If { yes, no, .. } => jumps.extend([yes, no]),
                    End::Switch { cases, other, .. } => jumps.extend(cases.iter().map(|one| &one.1).chain([other])),
                    End::Give(Some(val)) => {
                        let gives = self.val(fun, &from, val);
                        if add(self.gives.entry(fun).or_default(), &gives) {
                            self.todo.extend(self.above.get(&fun).into_iter().flatten());
                        }
                        if self.named.contains(&fun) {
                            self.spoiled.add(&gives, "it gets given to somebody that nobody can see", fun);
                        }
                    }
                    End::Give(None) | End::Crash(..) | End::Never => {}
                }
                for jump in jumps {
                    for ((to, _), val) in std::iter::zip(&function.blocks[jump.to.at()].params, &jump.with) {
                        let more = self.val(fun, &from, val);
                        has_changed |= add(&mut from[to.at()], &more);
                    }
                }
            }
        }
    }

    fn step(&mut self, fun: Fun, from: &[From], what: &What) -> Option<(Reg, From)> {
        let mut all = vec![];
        match what {
            // What's in there is no address if it isn't read as one
            What::Load { to, at, kind, .. } => return may_lead(kind).then(|| (*to, self.val(fun, from, at).iter().map(|one| (one.0, true)).collect())),
            What::Call { to, who, args, .. } => {
                let each: Vec<From> = args.iter().map(|one| self.val(fun, from, &one.0)).collect();
                each.iter().for_each(|one| _ = add(&mut all, one));
                let Who::Known(name) = who else {
                    self.spoiled.add(&all, "it gets handed to somebody that nobody can see", fun);
                    return None;
                };
                let known = self.program.outside(self.units[fun.0 as usize].name(*name));
                match (self.program.target(fun.0, *name), known) {
                    (Target::Fun(below), known) if known.is_none() || function(&self.units[below.0 as usize], below).is_ours => {
                        if !all.is_empty() {
                            let gets = self.gets.entry(below).or_insert_with(|| vec![vec![]; each.len()]);
                            let is_new = std::iter::zip(gets, &each).fold(false, |is_new, (gets, one)| add(gets, one) | is_new);
                            if is_new {
                                self.todo.push(below);
                            }
                        }
                        return to.map(|to| (to, self.gives.get(&below).cloned().unwrap_or_default()));
                    }
                    (_, Some(known)) if !known.calls_handed() && matches!(known.does, Does::Answers | Does::Nothing | Does::Crashes | Does::Ends | Does::ComparesBytes) => return to.map(|to| (to, all)),
                    _ => {}
                }
            }
            What::Store { .. } | What::Copy { .. } | What::Fill { .. } | What::Free { .. } => {
                vals_of(what, &mut |val| _ = add(&mut all, &self.val(fun, from, val)));
                self.spoiled.add(&all, "somebody writes there, or keeps its address", fun);
                return None;
            }
            What::Compare { .. } | What::FloatCompare { .. } | What::Assume { .. } | What::Unknown { .. } | What::Room { .. } => return None,
            What::Math { .. } | What::FloatMath { .. } | What::Turn { .. } | What::Choose { .. } | What::Pick { .. } | What::Put { .. } | What::Move { .. } => {
                vals_of(what, &mut |val| _ = add(&mut all, &self.val(fun, from, val)));
                return written(what).map(|to| (to, all));
            }
        }
        self.spoiled.add(&all, "it gets handed to the library", fun);
        None
    }
}

pub fn may_lead(kind: &Kind) -> bool {
    match kind {
        Kind::Address => true,
        Kind::Many(all, _) => all.iter().any(|one| may_lead(&one.1)),
        Kind::Nothing | Kind::Num(_) | Kind::Float(_) => false,
    }
}
