//! What does each function need from outside, itself and through others?
//!
//! Whoever mentions a function has its needs: whether it calls it, stores it or hands it on, somebody may call it. So a call through a pointer
//! needs nothing more, as long as the pointer comes from a place that this function or one below it has mentioned. If it came in from outside,
//! nobody here knows what it does, and the function is open. To find that out, every value carries along which inputs it may come from.

use super::begins::may_lead;
use super::form::{self, End, Function, Kind, Reg, SymId, Text, Type, TypeId, Unit, Val, What, Who};
use super::program::{Fun, Glob, Program, Target, function, global, names_in};
use super::words::Needs;
use crate::lang::Does;
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::Arc;

/// What's known about a function with all that it calls.
#[derive(Clone, Default, Debug)]
pub struct Whole {
    pub needs: Needs,
    pub open: Option<Text>,
}

/// Where a value may come from: one bit for each input, and one for places that others may change.
type From = u64;
const SHARED: From = 1 << 63;
/// Constant tables with functions in them, if the language wants those to count. Known functions, but not known to everybody.
const TABLE: From = 1 << 62;
/// What comes back from a call through a value. That's one of the functions that are mentioned here, below here, or by whoever hands it over.
/// So it only matters if one of them gives or writes something from a place that others may change.
const CALLED: From = 1 << 61;
/// From a place that others may change, but by its type, there's only a number. That's no danger until somebody makes an address of it.
const NUMBER: From = 1 << 60;
/// It was a number, and somebody has made an address of it. So whoever hands over a number may hand over a function, also if it lies further back.
const MADE: From = 1 << 59;
/// The same, but it was the input itself, as it came in. What lies further back is no danger then: texts are put together from a list whose address
/// has a mark in it, and the numbers in that list stay numbers.
const MADE_AS_IT_CAME: From = 1 << 55;
/// It has come out of memory that this function doesn't know, or out of a call.
const LOADED: From = 1 << 54;
/// What a crash has brought along. That only has functions of its own if something below here crashes with such a thing.
const CAUGHT: From = 1 << 58;
/// From a global whose functions never get exchanged. The library calls them, and nobody else can get at them. So what somebody calls that came out
/// of there was a number once, and numbers can change like in any other global.
const STEADY: From = 1 << 57;
/// A function of the project itself does it, and not one of the library: calling it, or making an address of a number.
const BY_OURS: From = 1 << 56;
/// An address that leads nowhere, such as null. Whatever gets added to it is the address then.
const NOWHERE: From = 1 << 53;
/// An address that stands there as a number. Nobody knows what lies there.
const FIXED: From = 1 << 52;
const OTHERS: From = SHARED | TABLE | CALLED | NUMBER | MADE | MADE_AS_IT_CAME | LOADED | CAUGHT | STEADY | BY_OURS | NOWHERE | FIXED;
const INPUTS: u32 = 51;

fn input(at: usize) -> From {
    1 << (at as u32).min(INPUTS)
}

/// What a call of a function does with functions that it's handed.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Handing {
    /// It calls something out of these inputs, or hands them to somebody who may.
    calls: From,
    /// Only what gets called itself: these inputs, or something that lies behind them.
    runs: From,
    /// Its answer may come from these.
    gives: From,
    /// What it writes behind its inputs, or where others can see it.
    writes: From,
    /// To addresses out of these inputs, it adds numbers out of those.
    bases: From,
    indexes: From,
}

impl Handing {
    /// If one of the addresses leads nowhere, it's the number that says where.
    fn of_numbers(self, leads_nowhere: impl Fn(From) -> bool) -> Handing {
        let more = |from: From| if from & self.bases & !OTHERS != 0 && leads_nowhere(from & self.bases & !OTHERS) { from | made_of(self.indexes, false) } else { from };
        Handing { calls: more(self.calls), runs: more(self.runs), gives: more(self.gives), writes: more(self.writes), ..self }
    }
}

/// A number becomes an address.
fn made_of(number: From, is_ours: bool) -> From {
    let made = if is_ours { MADE | BY_OURS } else if number & LOADED != 0 { MADE } else { MADE_AS_IT_CAME };
    as_address(number) | if number & !OTHERS == 0 { 0 } else { made }
}

/// Where the thing lies that somebody calls or looks at: an address that comes out of a number can be anything.
fn followed(from: From) -> From {
    let from = as_address(from) & !NOWHERE;
    if from & FIXED != 0 { from & !FIXED | SHARED } else { from }
}

/// What lies in memory at a place that comes from there.
fn loaded(from: From) -> From {
    from | if from == 0 { 0 } else { LOADED }
}

/// What was a number that others may change is something that they may have put there, as soon as it's an address.
fn as_address(from: From) -> From {
    if from & NUMBER != 0 { from & !NUMBER | SHARED } else { from }
}

pub struct Found {
    pub whole: FxHashMap<Fun, Whole>,
    nodes: FxHashMap<Target, Node>,
}

impl Found {
    /// What it needs with everything below it, and whether that may not be all. None: nobody has looked at it.
    pub fn needs(&self, fun: Fun) -> Option<(Needs, bool)> {
        self.nodes.get(&Target::Fun(fun)).map(|one| (one.whole.needs, one.whole.open.is_some()))
    }

    /// What this one leads to, one step further. None: nobody has looked at it.
    pub fn below(&self, one: Target) -> Option<impl Iterator<Item = Target> + '_> {
        self.nodes.get(&one).map(|one| one.calls.iter().chain(&one.mentions).copied())
    }
}

#[derive(Default)]
struct Node {
    calls: Vec<Target>,
    mentions: Vec<Target>,
    whole: Whole,
    /// Only what it asks the system for itself.
    own: Needs,
    /// Has a call through a pointer, or hands something to somebody who has.
    runs_values: bool,
    /// A crash in here or below may bring along something that has functions of its own.
    throws: bool,
}

/// For the functions in `asked` and everything below them. `more` only get looked at as well.
pub fn find(program: &Program, asked: &[Fun], more: &[Fun]) -> Found {
    let units = program.units();
    let mut nodes: FxHashMap<Target, Node> = FxHashMap::default();
    let mut order: Vec<Target> = vec![];
    let mut todo: Vec<Target> = asked.iter().chain(more).map(|one| Target::Fun(*one)).collect();
    while let Some(one) = todo.pop() {
        if nodes.contains_key(&one) {
            continue;
        }
        let node = match one {
            Target::Fun(fun) => of_function(program, &units, fun),
            Target::Glob(glob) => of_global(program, &units, glob),
            Target::Outside => continue,
        };
        todo.extend(node.calls.iter().chain(&node.mentions).copied());
        nodes.insert(one, node);
        order.push(one);
    }
    // Needs only ever grow, so going around until nothing changes ends. From below, most of them only take one look
    let order = from_below(&nodes, &order);
    let mut above: FxHashMap<Target, Vec<Target>> = FxHashMap::default();
    for (one, node) in &nodes {
        for below in node.calls.iter().chain(&node.mentions) {
            above.entry(*below).or_default().push(*one);
        }
    }
    let mut todo = order.clone();
    let mut waiting: FxHashSet<Target> = todo.iter().copied().collect();
    while let Some(one) = todo.pop() {
        waiting.remove(&one);
        let node = &nodes[&one];
        let (mut needs, mut runs, mut throws) = (node.whole.needs, node.runs_values, node.throws);
        for below in &node.calls {
            let Some(below) = nodes.get(below) else { continue };
            needs |= below.whole.needs;
            runs |= below.runs_values;
            throws |= below.throws;
        }
        for below in node.mentions.iter().filter_map(|below| nodes.get(below)) {
            needs |= below.whole.needs;
            throws |= below.throws;
        }
        let node = nodes.get_mut(&one).unwrap();
        if (node.whole.needs, node.runs_values, node.throws) != (needs, runs, throws) {
            (node.whole.needs, node.runs_values, node.throws) = (needs, runs, throws);
            todo.extend(above.get(&one).into_iter().flatten().filter(|above| waiting.insert(**above)));
        }
    }
    find_open(program, &units, &order, &mut nodes, &above);
    let mut whole = FxHashMap::default();
    for &fun in asked {
        let node = &nodes[&Target::Fun(fun)];
        // What it reaches without going through another function of the project
        let is_ours = |one: &Target| matches!(one, Target::Fun(fun) if function(&units[fun.0 as usize], *fun).is_ours);
        let below = node.calls.iter().chain(&node.mentions).filter(|one| !is_ours(one)).filter_map(|one| nodes.get(one));
        let own = below.fold(node.own, |all, one| all | one.whole.needs);
        let mut one = node.whole.clone();
        // To work with what is open already says nothing new next to what has opened it
        if one.needs.0 & Needs::OPENS.0 != 0 && (!own.has(Needs::OPEN) || own.0 & Needs::OPENS.0 != 0) {
            one.needs = one.needs.without(Needs::OPEN);
        }
        whole.insert(fun, one);
    }
    Found { whole, nodes }
}

/// The ones that get called come last, before those that call them. So whoever takes them from the end has them first.
fn from_below(nodes: &FxHashMap<Target, Node>, all: &[Target]) -> Vec<Target> {
    let (mut done, mut seen) = (vec![], FxHashSet::default());
    let mut todo: Vec<(Target, bool)> = all.iter().map(|one| (*one, false)).collect();
    while let Some((one, is_done)) = todo.pop() {
        if is_done {
            done.push(one);
        } else if seen.insert(one) {
            todo.push((one, true));
            let node = &nodes[&one];
            todo.extend(node.calls.iter().chain(&node.mentions).filter(|one| nodes.contains_key(one)).map(|one| (*one, false)));
        }
    }
    done.reverse();
    done
}

fn of_global(program: &Program, units: &[Arc<Unit>], one: Glob) -> Node {
    let mut node = Node::default();
    if program.is_outer(one)
        && let Some(known) = program.outside(units[one.0 as usize].name(global(&units[one.0 as usize], one).symbol))
    {
        node.whole.needs = known.needs;
        node.whole.open = known.open.clone();
    }
    for (_, val, _) in &global(&units[one.0 as usize], one).parts {
        names_in(val, &mut |name| match program.target(one.0, name) {
            Target::Outside => see_outside(program, units[one.0 as usize].name(name), false, &mut node),
            target => node.mentions.push(target),
        });
    }
    node.own = node.whole.needs;
    node
}

/// The body that counts, or None if the language part knows better, or if there's no body.
fn body(program: &Program, units: &[Arc<Unit>], unit: u32, name: SymId) -> Option<Target> {
    match program.target(unit, name) {
        Target::Outside => None,
        Target::Glob(one) => Some(Target::Glob(one)),
        Target::Fun(one) => {
            let is_ours = function(&units[one.0 as usize], one).is_ours;
            (is_ours || program.outside(units[unit as usize].name(name)).is_none()).then_some(Target::Fun(one))
        }
    }
}

fn see_outside(program: &Program, name: &Text, is_call: bool, node: &mut Node) {
    let whole = &mut node.whole;
    let Some(known) = program.outside(name) else {
        whole.open.get_or_insert_with(|| format!("calls `{}`, and nobody here can see what that does", program.shown(name)).into());
        return;
    };
    if known.does == Does::Crashes {
        node.throws |= !program.crashes_plainly(name);
        return; // what a crash does on its way isn't what the function does
    }
    whole.needs |= known.needs;
    if whole.open.is_none() {
        whole.open = known.open.clone();
    }
    node.runs_values |= is_call && known.calls_handed;
}

fn of_function(program: &Program, units: &[Arc<Unit>], one: Fun) -> Node {
    let unit = &units[one.0 as usize];
    let function = function(unit, one);
    let mut node = Node::default();
    let mut mentioned: Vec<SymId> = vec![];
    for block in &function.blocks {
        for step in &block.steps {
            match &step.what {
                What::Call { who: Who::Known(name), .. } => match body(program, units, one.0, *name) {
                    Some(target) => node.calls.push(target),
                    None => see_outside(program, unit.name(*name), true, &mut node),
                },
                What::Call { who: Who::Value(_), .. } => node.runs_values = true,
                What::Unknown { why, is_harmless: false, .. } => {
                    node.whole.open.get_or_insert_with(|| why.clone());
                }
                _ => {}
            }
            vals_of(&step.what, &mut |val| names_in(val, &mut |name| mentioned.push(name)));
        }
        vals_at_end(&block.end, &mut |val| names_in(val, &mut |name| mentioned.push(name)));
    }
    mentioned.sort_unstable();
    mentioned.dedup();
    for name in mentioned {
        match body(program, units, one.0, name) {
            Some(target) => node.mentions.push(target),
            None => see_outside(program, unit.name(name), false, &mut node),
        }
    }
    node.calls.sort_unstable();
    node.calls.dedup();
    node.own = node.whole.needs;
    node
}

/// Which functions call something that came from outside?
fn find_open(program: &Program, units: &[Arc<Unit>], order: &[Target], nodes: &mut FxHashMap<Target, Node>, above: &FxHashMap<Target, Vec<Target>>) {
    let mut handing: FxHashMap<Fun, Handing> = FxHashMap::default();
    // Where values go only matters to whoever calls something out of a value, and to what they may call for that
    let mut matters: FxHashSet<Target> = nodes.iter().filter(|one| one.1.runs_values).map(|one| *one.0).collect();
    let mut mentioned: FxHashSet<Target> = nodes.values().flat_map(|one| one.mentions.iter().copied()).collect();
    mentioned.retain(|one| !matters.is_empty() && matches!(one, Target::Fun(_)) && nodes.contains_key(one));
    matters.extend(&mentioned);
    let mut todo: Vec<Target> = matters.iter().copied().collect();
    while let Some(node) = todo.pop().and_then(|one| nodes.get(&one)) {
        todo.extend(node.calls.iter().copied().filter(|below| nodes.contains_key(below) && matters.insert(*below)));
    }
    // What the ones that each one mentions, itself or through others, give or write of what isn't known here
    let mut odd: FxHashMap<Target, From> = FxHashMap::default();
    let mut todo: Vec<Target> = order.to_vec();
    let mut waiting: FxHashSet<Target> = todo.iter().copied().collect();
    let explains = std::env::var_os("HOLDS_WHY").is_some();
    while let Some(one) = todo.pop() {
        waiting.remove(&one);
        let mut open = nodes[&one].whole.open.clone();
        let mut has_changed = false;
        let node = &nodes[&one];
        let given = node.mentions.iter().filter(|below| mentioned.contains(below)).filter_map(|below| if let Target::Fun(fun) = below { handing.get(fun) } else { None });
        let given = given.fold(0, |all, one| all | (one.gives | one.writes) & (SHARED | CAUGHT));
        let given = node.calls.iter().chain(&node.mentions).filter_map(|below| odd.get(below)).fold(given, |all, one| all | one);
        if given != odd.get(&one).copied().unwrap_or_default() {
            odd.insert(one, given);
            has_changed = true;
        }
        if let Target::Fun(fun) = one
            && matters.contains(&one)
        {
            let now = Flow::new(program, units, fun, &handing).follow();
            if handing.insert(fun, now) != Some(now) {
                has_changed = true;
            }
            let calls = now.calls | if now.calls & CALLED != 0 { given } else { 0 };
            if calls & SHARED != 0 || calls & CAUGHT != 0 && nodes[&one].throws {
                open.get_or_insert_with(|| "calls a function from a place that others may change".into());
            }
            if now.calls & TABLE != 0 {
                open.get_or_insert_with(|| "hands something on that has functions of its own, and they get called there".into());
            }
        }
        if explains && open.is_some() && nodes[&one].whole.open.is_none() && let Target::Fun(fun) = one {
            eprintln!("  open: {} {}", program.shown(units[fun.0 as usize].name(function(&units[fun.0 as usize], fun).symbol)), open.as_deref().unwrap_or_default());
        }
        if open.is_none() {
            let below = nodes[&one].calls.iter().chain(&nodes[&one].mentions);
            open = below.filter_map(|below| nodes.get(below)?.whole.open.clone()).next();
        }
        if open.is_some() != nodes[&one].whole.open.is_some() {
            nodes.get_mut(&one).unwrap().whole.open = open;
            has_changed = true;
        }
        if has_changed {
            todo.extend(above.get(&one).into_iter().flatten().filter(|above| waiting.insert(**above)));
        }
    }
    // What it calls out of its inputs is only open for itself. Whoever calls it knows what they hand over, and that has been followed
    for (fun, _) in handing.iter().filter(|one| one.1.calls & !OTHERS != 0) {
        let open = &mut nodes.get_mut(&Target::Fun(*fun)).unwrap().whole.open;
        open.get_or_insert_with(|| "calls something that it's handed".into());
    }
}

/// Of these inputs, those that can have a function in them.
fn with_code(unit: &Unit, function: &Function, inputs: From) -> From {
    with_some(unit, function, inputs, false)
}

/// `is_wide`: also an address that nobody promises anything about, such as a `void *`, can be the one of a function.
fn with_some(unit: &Unit, function: &Function, inputs: From, is_wide: bool) -> From {
    let Ok(all) = &function.inputs else { return inputs };
    let mut found = 0;
    for one in all {
        let is_code = has_code(unit, one.ty, is_wide, &mut vec![]);
        for part in one.parts.iter().filter(|_| is_code) {
            let (super::form::Part::Loaded(at, _) | super::form::Part::Address(at)) = part;
            found |= input(*at as usize);
        }
    }
    inputs & (found | OTHERS & !(TABLE | NUMBER))
}

fn has_code(unit: &Unit, one: TypeId, is_wide: bool, seen: &mut Vec<TypeId>) -> bool {
    if seen.contains(&one) {
        return false;
    }
    seen.push(one);
    match &unit.types[one as usize] {
        Type::Num { .. } | Type::Float { .. } => false,
        Type::Address { to: item, .. } | Type::List { item, .. } | Type::Array { item, .. } => has_code(unit, *item, is_wide, seen),
        Type::Struct { fields, .. } => fields.iter().any(|field| has_code(unit, field.ty, is_wide, seen)),
        Type::Choice { cases, .. } => cases.iter().flat_map(|one| &one.fields).any(|field| has_code(unit, field.ty, is_wide, seen)),
        Type::Code => true,
        Type::Unknown { has_code, size, .. } => *has_code || is_wide && *size >= 8,
    }
}

/// Follows the values through one function: from where may each one come?
struct Flow<'a> {
    program: &'a Program,
    units: &'a [Arc<Unit>],
    fun: Fun,
    function: &'a Function,
    handing: &'a FxHashMap<Fun, Handing>,
    from: Vec<From>,
    /// Which rooms of this function an address may lead to, and how far inside. None: anywhere in it
    rooms: Vec<Vec<(Reg, Option<i64>)>>,
    /// What lies in the rooms, from where on and how wide: where it's from, and which rooms it leads to
    inside: FxHashMap<Reg, FxHashMap<(Option<i64>, u64), (From, Vec<(Reg, Option<i64>)>)>>,
    /// Rooms that may all lead to each other, because a call has had them all. Whose group each room is in, by one of its rooms.
    groups: Vec<Reg>,
    /// What lies in any of the rooms of a group, and everything in all of them.
    behind: FxHashMap<Reg, (From, Leads)>,
    whole: FxHashMap<Reg, (From, Leads)>,
    now: Handing,
    has_changed: bool,
}

/// With this bit, it's no room, but the group that this room is in.
const GROUP: Reg = 1 << 31;
const NO_GROUP: Reg = Reg::MAX;

type Leads = Vec<(Reg, Option<i64>)>;

/// The width of something in memory if nobody knows it.
const ANY_SIZE: u64 = i64::MAX as u64;

impl<'a> Flow<'a> {
    fn new(program: &'a Program, units: &'a [Arc<Unit>], fun: Fun, handing: &'a FxHashMap<Fun, Handing>) -> Self {
        let function = function(&units[fun.0 as usize], fun);
        let many = function.registers as usize;
        let mut from = vec![0; many];
        for (at, (reg, kind)) in function.params.iter().enumerate() {
            let is_plain = program.numbers_stay_numbers && (!may_lead(kind) || with_code(&units[fun.0 as usize], function, input(at)) == 0);
            from[*reg as usize] = if is_plain { 0 } else { input(at) };
        }
        let now = handing.get(&fun).copied().unwrap_or_default();
        Flow { program, units, fun, function, handing, from, rooms: vec![vec![]; many], inside: FxHashMap::default(), groups: vec![NO_GROUP; many], behind: FxHashMap::default(), whole: FxHashMap::default(), now, has_changed: true }
    }

    fn follow(mut self) -> Handing {
        let mut rounds = 0;
        while std::mem::take(&mut self.has_changed) && rounds < 50 {
            rounds += 1;
            let function = self.function;
            for block in &function.blocks {
                block.steps.iter().for_each(|step| self.step(&step.what));
                match &block.end {
                    End::Goto(jump) => self.jump(jump),
                    End::If { yes, no, .. } => [yes, no].into_iter().for_each(|jump| self.jump(jump)),
                    End::Switch { cases, other, .. } => cases.iter().map(|one| &one.1).chain([other]).for_each(|jump| self.jump(jump)),
                    End::Give(Some(val)) => {
                        let (from, rooms) = self.val_as(val, &Kind::Address);
                        let from = from | self.all_inside(&rooms).0;
                        self.has_changed |= self.now.gives | from != self.now.gives;
                        self.now.gives |= from;
                    }
                    _ => {}
                }
            }
        }
        if self.has_changed {
            let all = !OTHERS | MADE | LOADED;
            let Handing { calls, runs, gives, writes, bases, indexes } = self.now;
            self.now = Handing { calls: calls | all, runs: runs | all, gives: gives | all, writes: writes | all, bases, indexes };
        }
        self.now
    }

    fn jump(&mut self, jump: &super::form::Jump) {
        let function = self.function;
        for ((to, kind), val) in std::iter::zip(&function.blocks[jump.to as usize].params, &jump.with) {
            let (from, rooms) = self.val_as(val, kind);
            self.set(*to, from, rooms);
        }
    }

    fn val(&self, val: &Val) -> (From, Leads) {
        match val {
            Val::Reg(one) => (self.from[*one as usize], self.rooms[*one as usize].clone()),
            Val::Many(all) => all.iter().fold((0, vec![]), |mut sum, one| {
                let (from, rooms) = self.val(one);
                join(&mut sum.1, &rooms);
                (sum.0 | from, sum.1)
            }),
            Val::Sym(name, _) => {
                let Target::Glob(one) = self.program.target(self.fun.0, *name) else { return (0, vec![]) };
                let global = global(&self.units[one.0 as usize], one);
                let is_table = self.program.tables_are_open && global.is_constant && self.has_functions(one.0, global);
                (if self.units[one.0 as usize].steady.contains(&global.symbol) { STEADY } else if global.may_get_code { SHARED } else if is_table { TABLE } else if global.is_constant { 0 } else { NUMBER }, vec![])
            }
            _ => (0, vec![]),
        }
    }

    /// An address can stand there as a number.
    fn val_as(&self, val: &Val, kind: &Kind) -> (From, Leads) {
        match val {
            Val::Num(value, _) if *kind == Kind::Address => (if *value < 4096 { NOWHERE } else { FIXED }, vec![]),
            _ => self.val(val),
        }
    }

    fn set(&mut self, to: Reg, from: From, rooms: Leads) {
        let to = to as usize;
        if self.from[to] | from != self.from[to] {
            self.from[to] |= from;
            self.has_changed = true;
        }
        self.has_changed |= join(&mut self.rooms[to], &rooms);
    }

    /// Everything in these rooms, and in those that they lead to.
    fn all_inside(&self, rooms: &Leads) -> (From, Leads) {
        let (mut from, mut found) = (0, rooms.clone());
        let (mut seen, mut todo): (FxHashSet<Reg>, Vec<Reg>) = (FxHashSet::default(), rooms.iter().map(|one| one.0).collect());
        while let Some(room) = todo.pop() {
            let group = self.group_of(room);
            let room = group.filter(|_| room & GROUP != 0).unwrap_or(room);
            if !seen.insert(room) {
                continue;
            }
            let mut see = |(more, leads): &(From, Leads)| {
                from |= more;
                join(&mut found, leads);
                todo.extend(leads.iter().map(|one| one.0));
            };
            match group {
                Some(group) => {
                    see(&self.whole[&group]);
                    see(&(0, vec![(group, None)]));
                }
                None => self.inside.get(&room).into_iter().flat_map(|one| one.values()).for_each(see),
            }
        }
        (from, found)
    }

    /// The group that a room belongs to, or what has become of a group.
    fn group_of(&self, room: Reg) -> Option<Reg> {
        let mut at = room & !GROUP;
        loop {
            match self.groups[at as usize] {
                NO_GROUP => return None,
                above if above == at => return Some(at | GROUP),
                above => at = above,
            }
        }
    }

    /// The leads that say more than one to this group does: it already leads to each of its rooms.
    fn beyond(&self, group: Reg, leads: &Leads) -> Leads {
        leads.iter().copied().filter(|one| self.group_of(one.0) != Some(group)).collect()
    }

    /// From now on, each of these rooms may lead to each other one.
    fn bring_together(&mut self, rooms: &Leads) -> Option<Reg> {
        let mut all: Option<Reg> = None;
        for &(room, _) in rooms {
            let own = self.group_of(room);
            if own.is_some() && own == all {
                continue;
            }
            self.has_changed |= own.is_none() || all.is_some();
            let group = match (all, own) {
                (Some(all), _) => all,
                (None, Some(own)) => own,
                (None, None) => room | GROUP,
            };
            if let Some(own) = own.filter(|one| *one != group) {
                let ((behind, whole), to) = ((self.behind.remove(&own), self.whole.remove(&own)), group);
                self.groups[(own & !GROUP) as usize] = group & !GROUP;
                for (all, one) in [(&mut self.behind, behind), (&mut self.whole, whole)] {
                    let (from, leads) = one.unwrap_or_default();
                    add_to(all.entry(to).or_default(), from, &leads);
                }
            } else if own.is_none() {
                self.groups[room as usize] = group & !GROUP;
                self.behind.entry(group).or_default();
                let whole = self.whole.entry(group).or_default();
                self.inside.get(&room).into_iter().flat_map(|one| one.values()).for_each(|(from, leads)| _ = add_to(whole, *from, leads));
            }
            all = Some(group);
        }
        if let Some(group) = all.filter(|_| self.has_changed) {
            for all in [&self.behind, &self.whole].map(|one| self.beyond(group, &one[&group].1)).into_iter().zip([&mut self.behind, &mut self.whole]) {
                all.1.entry(group).or_default().1 = all.0;
            }
        }
        all
    }

    /// Can a function lie in there, or a part of its address? Where numbers don't stay numbers, two halves or a decimal can make an address again.
    fn carries(&self, kind: &Kind) -> bool {
        match kind {
            Kind::Num(width) => *width >= 64 || !self.program.numbers_stay_numbers,
            Kind::Float(_) => !self.program.numbers_stay_numbers,
            _ => true,
        }
    }

    fn read_as(&self, kind: &Kind, from: From) -> From {
        match kind {
            Kind::Address => as_address(from),
            _ if !self.carries(kind) => from & !(NUMBER | STEADY),
            _ if from & STEADY != 0 => from | NUMBER,
            _ => from,
        }
    }

    fn put(&mut self, rooms: &Leads, size: u64, from: From, leads: &Leads) {
        for (room, at) in rooms {
            let group = self.group_of(*room);
            if let Some(group) = group {
                let beyond = self.beyond(group, leads);
                self.has_changed |= add_to(self.whole.entry(group).or_default(), from, &beyond);
                if room & GROUP != 0 {
                    self.has_changed |= add_to(self.behind.entry(group).or_default(), from, &beyond);
                    continue;
                }
            }
            self.has_changed |= add_to(self.inside.entry(*room).or_default().entry((*at, size)).or_default(), from, leads);
        }
    }

    /// What lies there, so many bytes from this place on.
    fn load(&self, rooms: &Leads, size: u64) -> (From, Leads) {
        let mut all = (0, vec![]);
        for (room, at) in rooms {
            if let Some(group) = self.group_of(*room) {
                // Somebody may have written that there without knowing which room it is
                let (from, leads) = if room & GROUP != 0 { &self.whole[&group] } else { &self.behind[&group] };
                add_to(&mut all, *from, leads);
                add_to(&mut all, 0, &vec![(group, None)]);
            }
            for ((place, wide), (more, found)) in self.inside.get(room).into_iter().flatten() {
                let is_apart = matches!((at, place), (Some(at), Some(place)) if *place >= at.saturating_add_unsigned(size) || place.saturating_add_unsigned(*wide) <= *at);
                if !is_apart {
                    add_to(&mut all, *more, found);
                }
            }
        }
        all
    }

    fn step(&mut self, what: &What) {
        match what {
            What::Room { to, .. } => {
                self.has_changed |= join(&mut self.rooms[*to as usize], &vec![(*to, Some(0))]);
            }
            What::Move { to, from, plus, by } => {
                let (mut origin, rooms) = self.val_as(from, &Kind::Address);
                let number = by.iter().fold(0, |all, (val, _)| all | self.val(val).0);
                if origin & (NOWHERE | FIXED) != 0 && !by.is_empty() {
                    origin |= made_of(number, self.function.is_ours);
                }
                if origin & !OTHERS != 0 && number != 0 {
                    let (bases, indexes) = (self.now.bases | origin & !OTHERS, self.now.indexes | number);
                    self.has_changed |= (bases, indexes) != (self.now.bases, self.now.indexes);
                    (self.now.bases, self.now.indexes) = (bases, indexes);
                }
                origin |= number & (SHARED | CALLED | CAUGHT);
                let rooms = rooms.into_iter().map(|(room, at)| (room, at.filter(|at| by.is_empty() && at.abs() < 4096).map(|at| at + plus))).collect();
                self.set(*to, origin, rooms);
            }
            What::Load { to, at, kind, .. } => {
                let (from, rooms) = self.val_as(at, &Kind::Address);
                let (inside, leads) = self.load(&rooms, kind.size());
                let from = if from & (NOWHERE | FIXED) != 0 { followed(from) } else { from };
                self.set(*to, self.read_as(kind, loaded(from) | inside), leads);
            }
            What::Store { val, at, kind, .. } => {
                let (from, leads) = self.val_as(val, kind);
                let (to, rooms) = self.val(at);
                self.put(&rooms, kind.size(), from, &leads);
                if to != 0 {
                    // behind an input, or where others can see it
                    let all = from | self.all_inside(&leads).0;
                    self.write(all);
                }
            }
            What::Copy { to, from, .. } => {
                let (origin, rooms) = self.val(from);
                let origin = loaded(origin);
                let (target, into) = self.val(to);
                let (inside, leads) = self.all_inside(&rooms);
                // the same places as before, if it's one whole room into another
                if let ([(a, Some(x))], [(b, Some(y))]) = (&rooms[..], &into[..]) {
                    let mut parts: Vec<(Option<i64>, u64, (From, Leads))> = self.inside.get(a).into_iter().flatten().map(|((at, wide), one)| (at.map(|at| at - x + y), *wide, one.clone())).collect();
                    if let Some(group) = self.group_of(*a) {
                        let (from, mut leads) = self.behind[&group].clone();
                        join(&mut leads, &vec![(group, None)]);
                        parts.push((None, ANY_SIZE, (from, leads)));
                    }
                    let b = *b;
                    for (at, wide, (from, leads)) in parts {
                        self.put(&vec![(b, at)], wide, from, &leads);
                    }
                    self.put(&into, ANY_SIZE, origin, &vec![]);
                } else {
                    let anywhere = into.iter().map(|one| (one.0, None)).collect();
                    self.put(&anywhere, ANY_SIZE, origin | inside, &leads);
                }
                if target != 0 {
                    self.write(origin | inside);
                }
            }
            What::Fill { at, byte, .. } => {
                let (from, (to, rooms)) = (self.val(byte).0, self.val(at));
                let anywhere = rooms.into_iter().map(|one| (one.0, None)).collect();
                self.put(&anywhere, ANY_SIZE, from, &vec![]);
                if to != 0 {
                    self.write(from);
                }
            }
            What::Call { to, who, args, kind, if_crash } => {
                self.call(to.filter(|_| self.carries(kind)), kind, who, args);
                if_crash.iter().for_each(|jump| self.jump(jump));
            }
            What::Unknown { to: Some(to), why, .. } if **why == *form::CAUGHT => self.set(*to, CAUGHT, vec![(*to, None)]),
            What::Unknown { to: Some(to), kind, .. } => {
                // Many numbers at once, such as in the library's search tables, are no function, and neither is a decimal from `sin`, or a number with
                // less bits than an address. Only the project itself may put one together from them
                let is_plain = !self.function.is_ours && match kind {
                    Kind::Many(all, _) => all.iter().all(|one| matches!(one.1, Kind::Num(_) | Kind::Float(_))),
                    _ => matches!(kind, Kind::Float(_) | Kind::Num(..64)),
                };
                if self.carries(kind) && !is_plain {
                    self.set(*to, SHARED, vec![(*to, None)]);
                }
            }
            What::Choose { to, yes, no, .. } => {
                // What it depends on is no part of what comes out
                for (from, rooms) in [self.val(yes), self.val(no)] {
                    self.set(*to, from, rooms);
                }
            }
            What::Turn { to, into: Kind::Address, a, .. } => {
                let (from, rooms) = self.val(a);
                self.set(*to, made_of(from, self.function.is_ours), rooms);
            }
            other => {
                let (mut from, mut rooms) = (0, vec![]);
                vals_of(other, &mut |val| {
                    let one = self.val(val);
                    from |= one.0;
                    join(&mut rooms, &one.1);
                });
                if let Some(to) = written(other) {
                    self.set(to, from, rooms);
                }
            }
        }
    }

    fn has_functions(&self, unit: u32, global: &super::form::Global) -> bool {
        let is_ours = |one| matches!(self.program.target(unit, one), Target::Fun(fun) if function(&self.units[fun.0 as usize], fun).is_ours);
        let mut found = false;
        global.parts.iter().for_each(|one| names_in(&one.1, &mut |name| found |= is_ours(name)));
        found
    }

    fn write(&mut self, from: From) {
        if self.now.writes | from != self.now.writes {
            self.now.writes |= from;
            self.has_changed = true;
        }
    }

    fn call(&mut self, to: Option<Reg>, kind: &Kind, who: &Who, args: &[(Val, Kind)]) {
        let each: Vec<(From, Leads)> = args.iter().map(|(val, kind)| self.val_as(val, kind)).collect();
        let carry: Vec<bool> = args.iter().map(|one| self.carries(&one.1)).collect();
        // what each input brings along, with everything behind it
        let brings: Vec<From> = std::iter::zip(&each, &carry).map(|((from, rooms), carries)| if *carries { from | self.all_inside(rooms).0 } else { 0 }).collect();
        let all = brings.iter().fold(0, |all, one| all | one);
        let itself = |inputs: From| std::iter::zip(&each, &carry).enumerate().filter(|(at, (_, carries))| inputs & input(*at) != 0 && **carries).fold(0, |all, (_, (one, _))| all | one.0);
        let translate = |inputs: From| {
            let of_inputs = brings.iter().enumerate().filter(|(at, _)| inputs & input(*at) != 0).fold(0, |all, one| all | one.1);
            // It's as it came there, but maybe not here any more
            of_inputs | inputs & OTHERS | if inputs & MADE_AS_IT_CAME != 0 && itself(inputs) & LOADED != 0 { MADE } else { 0 }
        };
        // A closure can have a number in it that it has caught. That's not what gets called, unless the one below makes an address of a number
        let called = |inputs: From| {
            let (all, itself) = (translate(inputs), itself(inputs));
            let is_number = itself & NUMBER != 0 || inputs & MADE != 0 && all & (NUMBER | STEADY) != 0 || inputs & MADE_AS_IT_CAME != 0 && itself & STEADY != 0;
            all & !NUMBER | if is_number { SHARED } else { 0 }
        };
        let unit = &self.units[self.fun.0 as usize];
        let mut to_ours = 0;
        // What gets called itself. Its type says less than that
        let mut runs = 0;
        // Whose rooms it may leave the address of somewhere else: `next` writes where the element is into its answer
        let mut lends = !0;
        let (calls, gives, writes) = match who {
            Who::Value(val) => {
                // Nobody knows which one it is, so everything that it gets may come back, or lie in what it gets. But a number is no function
                let gives = with_some(unit, self.function, all, true) | all & TABLE;
                runs = followed(self.val_as(val, &Kind::Address).0) | if self.function.is_ours { BY_OURS } else { 0 };
                (runs | all & !NUMBER, gives | CALLED | LOADED, gives | CALLED | LOADED)
            }
            Who::Known(name) => match body(self.program, self.units, self.fun.0, *name) {
                Some(Target::Fun(fun)) => {
                    let below = self.handing.get(&fun).copied().unwrap_or_default().of_numbers(|bases| itself(bases) & (NOWHERE | FIXED) != 0);
                    lends = below.writes;
                    let calls = called(below.calls);
                    let its_runs = called(below.runs);
                    runs = its_runs & if below.runs & MADE != 0 && below.runs & BY_OURS != 0 {
                        !0
                    } else if below.runs & LOADED == 0 {
                        itself(below.runs) | OTHERS
                    } else {
                        itself(below.runs) & if below.runs & MADE_AS_IT_CAME != 0 { !0 } else { 0 } | with_some(unit, self.function, its_runs, below.runs & BY_OURS != 0) | OTHERS
                    };
                    let bases = self.now.bases | itself(below.bases) & !OTHERS;
                    if bases != self.now.bases || below.bases != 0 && translate(below.indexes) & !self.now.indexes != 0 && itself(below.bases) & !OTHERS != 0 {
                        (self.now.bases, self.now.indexes) = (bases, self.now.indexes | translate(below.indexes));
                        self.has_changed = true;
                    }
                    if function(&self.units[fun.0 as usize], fun).is_ours {
                        to_ours = calls & TABLE;
                    }
                    let made = |from: From| if from & MADE != 0 && from & BY_OURS != 0 && from & (NUMBER | STEADY) != 0 { from | SHARED } else { from };
                    // What lies further back than the value that comes back is still known by the rooms that it leads to
                    let gives = if below.gives & LOADED == 0 { itself(below.gives) | below.gives & OTHERS } else { translate(below.gives) };
                    (calls, made(gives), made(translate(below.writes)))
                }
                _ => match self.program.outside(unit.name(*name)) {
                    Some(known) if known.does == Does::Crashes => (0, 0, 0),
                    Some(known) => (if known.calls_handed { all & !NUMBER } else { 0 }, loaded(all), loaded(all)),
                    None => (all & !NUMBER, all | SHARED | LOADED, all | SHARED | LOADED),
                },
            },
        };
        // An input that can't have a function in it is no danger where it's only handed on. But it is if the address that's called comes out of it
        let calls = with_code(unit, self.function, calls) | runs;
        let mut calls = calls & !(TABLE | STEADY) | to_ours | if calls & STEADY != 0 && calls & BY_OURS != 0 { SHARED } else { 0 };
        calls &= !(NOWHERE | FIXED);
        if calls & !BY_OURS == 0 {
            calls = 0;
        }
        runs &= calls;
        if (self.now.calls | calls, self.now.runs | runs) != (self.now.calls, self.now.runs) {
            (self.now.calls, self.now.runs) = (self.now.calls | calls, self.now.runs | runs);
            self.has_changed = true;
        }
        let (mut anywhere, mut lent): (Leads, Leads) = (vec![], vec![]);
        for (at, (_, leads)) in each.iter().enumerate() {
            let rooms = self.all_inside(leads).1.into_iter().map(|one| (one.0, None)).collect();
            join(&mut anywhere, &rooms);
            if lends & input(at) != 0 {
                join(&mut lent, &rooms);
            }
        }
        // Null somewhere in there doesn't make a null of each address, and only an address can be one
        let (writes, gives) = (writes & !(NOWHERE | FIXED), if *kind == Kind::Address { gives } else { gives & !(NOWHERE | FIXED) });
        let group = self.bring_together(&lent).map(|one| (one, None));
        anywhere.retain(|one| group.is_none() || self.group_of(one.0) != group.map(|one| one.0));
        for room in anywhere.iter().chain(&group) {
            // It may also have made something new and left its address there, twice even, as `channel` does. The room itself stands for that
            let leads = [*room].into_iter().chain(group.filter(|one| one != room)).collect();
            self.put(&vec![*room], ANY_SIZE, writes, &leads);
        }
        anywhere.extend(group);
        if writes != 0 && all & !TABLE != 0 {
            self.write(writes); // it may have written that behind one of this function's own inputs
        }
        if let Some(to) = to {
            anywhere.push((to, None)); // it may lead to something new, with a room of its own
            self.set(to, if *kind == Kind::Address { gives } else { self.read_as(kind, gives) }, anywhere);
        }
    }
}

fn add_to(all: &mut (From, Leads), from: From, leads: &Leads) -> bool {
    let is_new = all.0 | from != all.0;
    all.0 |= from;
    join(&mut all.1, leads) || is_new
}

/// True if there was something new.
fn join(all: &mut Leads, more: &Leads) -> bool {
    let before = all.len();
    for one in more {
        if !all.contains(one) {
            all.push(*one);
        }
    }
    if all.len() > 24 {
        // too many places: then it's anywhere in each room
        let mut rooms: Leads = all.iter().map(|one| (one.0, None)).collect();
        rooms.sort_unstable();
        rooms.dedup();
        let is_new = rooms.len() != before;
        *all = rooms;
        return is_new;
    }
    all.len() > before
}

/// The register that a step writes, if it's an ordinary one.
pub fn written(what: &What) -> Option<Reg> {
    match what {
        What::Math { to, .. } | What::Compare { to, .. } | What::FloatMath { to, .. } | What::FloatCompare { to, .. } | What::Turn { to, .. } => Some(*to),
        What::Choose { to, .. } | What::Pick { to, .. } | What::Put { to, .. } | What::Room { to, .. } | What::Move { to, .. } | What::Load { to, .. } => Some(*to),
        What::Call { to, .. } | What::Unknown { to, .. } => *to,
        What::Free { .. } | What::Store { .. } | What::Copy { .. } | What::Fill { .. } | What::Assume { .. } => None,
    }
}

/// All values that a step works with.
pub fn vals_of(what: &What, see: &mut impl FnMut(&Val)) {
    match what {
        What::Math { a, b, .. } | What::Compare { a, b, .. } | What::FloatMath { a, b, .. } | What::FloatCompare { a, b, .. } => [a, b].into_iter().for_each(see),
        What::Turn { a, .. } => see(a),
        What::Choose { when, yes, no, .. } => [when, yes, no].into_iter().for_each(see),
        What::Pick { from, .. } => see(from),
        What::Put { into, val, .. } => [into, val].into_iter().for_each(see),
        What::Room { size, .. } => see(size),
        What::Free { at } | What::Load { at, .. } => see(at),
        What::Move { from, by, .. } => [from].into_iter().chain(by.iter().map(|one| &one.0)).for_each(see),
        What::Store { val, at, .. } => [val, at].into_iter().for_each(see),
        What::Copy { to, from, size, .. } => [to, from, size].into_iter().for_each(see),
        What::Fill { at, byte, size } => [at, byte, size].into_iter().for_each(see),
        What::Call { who, args, if_crash, .. } => {
            if let Who::Value(val) = who {
                see(val);
            }
            args.iter().map(|one| &one.0).chain(if_crash.iter().flat_map(|one| &one.with)).for_each(see);
        }
        What::Unknown { .. } => {}
        What::Assume { is_so } => see(is_so),
    }
}

pub fn vals_at_end(end: &End, see: &mut impl FnMut(&Val)) {
    match end {
        End::Goto(jump) => jump.with.iter().for_each(see),
        End::If { when, yes, no } => [when].into_iter().chain(&yes.with).chain(&no.with).for_each(see),
        End::Switch { on, cases, other, .. } => [on].into_iter().chain(cases.iter().flat_map(|one| &one.1.with)).chain(&other.with).for_each(see),
        End::Give(val) => val.iter().for_each(see),
        End::Crash(_) | End::Never => {}
    }
}
