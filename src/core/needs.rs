//! What does each function need from outside, itself and through others?
//!
//! Whoever mentions a function has its needs: whether it calls it, stores it or hands it on, somebody may call it. So a call through a pointer
//! needs nothing more, as long as the pointer comes from a place that this function or one below it has mentioned. If it came in from outside,
//! nobody here knows what it does, and the function is open. To find that out, every value carries along which inputs it may come from.

use super::begins::may_lead;
use super::check::in_parallel;
use super::form::{self, End, Function, Kind, Reg, SymId, Text, Type, TypeId, Unit, Val, What, Who};
use super::program::{Fun, Glob, Program, Target, function, global, names_in};
use super::words::Needs;
use crate::alone;
use crate::lang::Does;
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::Arc;

/// What's known about a function with all that it calls.
#[derive(Clone, Default, Debug)]
pub struct Whole {
    pub needs: Needs,
    pub open: Option<Text>,
    /// From `Unit::assumed`, sorted.
    pub assumes: Vec<Text>,
}

/// Where a value may come from: one bit for each input, and one for places that others may change.
type From = u64;
const SHARED: From = 1 << 63;
/// Constant tables with functions in them, if the language wants those to count. Known functions, but not known to everybody.
const TABLE: From = 1 << 62;
/// What a call through a value may have written. That's one of the functions that are mentioned here, below here, or by whoever hands it over.
/// So it only matters if one of them writes something from a place that others may change.
const CALLED: From = 1 << 61;
/// What comes back from such a call. That matters if one of them gives such a thing.
const ANSWERED: From = 1 << 51;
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
const OTHERS: From = SHARED | TABLE | CALLED | NUMBER | MADE | MADE_AS_IT_CAME | LOADED | CAUGHT | STEADY | BY_OURS | NOWHERE | FIXED | FAR | ANSWERED | KEPT | AROUND;
/// It comes from an input, and no lead says from where in there.
const FAR: From = 1 << 50;
/// It leads to something new, but others have its address since. Only in what a function gives and writes, for whoever calls it.
const KEPT: From = 1 << 48;
/// A constant that leads to something that isn't one: `static struct box **const where = &kept`. What's loaded from there may be the address of that.
const AROUND: From = 1 << 47;
const INPUTS: u32 = 46;
/// An address with one of these can lead to anything whose address others have, also to what this function has made itself. One without them is an input just
/// as it came in, or the place of a global: neither can be something newer.
const ANYWHERE: From = LOADED | MADE | MADE_AS_IT_CAME | FIXED | CAUGHT | CALLED | ANSWERED;
/// What gets written to such an address may be seen by anybody, and not only by those who have handed over the inputs.
const ANYBODY: From = OTHERS & !(LOADED | FAR | BY_OURS | NOWHERE | TABLE | KEPT);

fn input(at: usize) -> From {
    1 << (at as u32).min(INPUTS)
}

/// Inputs, and how far behind them.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Reach {
    /// The address that comes in itself, or what lies right there.
    itself: From,
    /// Other addresses that lie there, and whatever they lead to.
    behind: From,
}

impl Reach {
    const ALL: Reach = Reach { itself: !0, behind: !0 };

    fn and(self, other: Reach) -> Reach {
        Reach { itself: self.itself | other.itself, behind: self.behind | other.behind }
    }

    /// One address further.
    fn further(self) -> Reach {
        Reach { itself: 0, behind: self.itself | self.behind }
    }
}

/// What a call of a function does with functions that it's handed.
#[derive(Clone, Default, PartialEq, Debug)]
struct Handing {
    /// It calls something out of these inputs, or hands them to somebody who may.
    calls: From,
    /// Only what gets called itself: these inputs, or something that lies behind them.
    runs: From,
    /// Where in memory that lies: so many bytes behind the address in this input. `is_far`: also further back, or nobody knows where.
    near: Leads,
    is_far: bool,
    /// What somebody gets who isn't known here, also if it's only a number. One of the functions that may be meant can make an address of it.
    hands: From,
    /// The places behind its inputs where it writes something: which input, how far behind it, how many bytes, and where that may come from.
    places: Vec<(usize, Option<i64>, u64, From)>,
    /// Its answer may come from these.
    gives: From,
    /// What it writes behind its inputs, or where others can see it. With `FAR`, a number from behind an input may lie where an address should.
    /// Numbers that are in `places` aren't in here.
    writes: From,
    /// Where it writes that, unless `places` says so, and the addresses that may be in there.
    into: Reach,
    lends: Reach,
    /// Where it may leave the address of something new, and whether its answer may be one.
    news: Reach,
    gives_new: bool,
    /// What it writes where anybody may see it, and where that can be in something that has got out from here: `kept->run = f`.
    leaves: From,
    /// Whose addresses get to where anybody may see them: `kept = &b`.
    lets_out: Reach,
    /// The project itself puts them where others look.
    shares: bool,
    /// Others may do something before it comes back, because it takes a lock, for instance. In something that has got out, there may be anything then.
    waits: bool,
    /// It does that before it crashes, so only whoever catches that sees it.
    crashes_later: bool,
    /// The inputs with the numbers that it makes addresses of, for `MADE_AS_IT_CAME`.
    makes: From,
    /// To addresses out of these inputs, it adds numbers out of those.
    bases: From,
    indexes: From,
}

impl Handing {
    fn without(self, what: From) -> Handing {
        let places = self.places.iter().map(|one| (one.0, one.1, one.2, one.3 & !what)).collect();
        Handing { calls: self.calls & !what, runs: self.runs & !what, gives: self.gives & !what, writes: self.writes & !what, leaves: self.leaves & !what, places, ..self }
    }

    /// If one of the addresses leads nowhere, it's the number that says where.
    fn of_numbers(self, leads_nowhere: impl Fn(From) -> bool) -> Handing {
        let more = |from: From| if from & self.bases & !OTHERS != 0 && leads_nowhere(from & self.bases & !OTHERS) { from | made_of(self.indexes, false) } else { from };
        let places = self.places.iter().map(|one| (one.0, one.1, one.2, more(one.3))).collect();
        let makes = self.makes | if leads_nowhere(self.bases & !OTHERS) { self.indexes & !OTHERS } else { 0 };
        Handing { calls: more(self.calls), runs: more(self.runs), gives: more(self.gives), writes: more(self.writes), leaves: more(self.leaves), makes, places, ..self }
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

/// If it comes from an input, no lead says from where in there.
fn far(from: From) -> From {
    from | if from & !OTHERS != 0 { FAR } else { 0 }
}

/// What lies in memory at a place that comes from there.
fn loaded(from: From) -> From {
    from | if from == 0 { 0 } else { LOADED | FAR }
}

/// What was a number that others may change is something that they may have put there, as soon as it's an address.
fn as_address(from: From) -> From {
    if from & NUMBER != 0 { from & !NUMBER | SHARED } else { from }
}

/// What the functions do that may get called through a value here.
#[derive(Clone, Copy, Default, PartialEq)]
struct Others {
    gives: From,
    writes: From,
    /// One of them calls what it gets, or takes a number for the address of a function.
    runs: bool,
    takes: bool,
    /// One of them calls something out of its inputs.
    calls: bool,
    /// One of them puts the address of something, or what it writes, where anybody may find it.
    keeps: bool,
    shares: bool,
    waits: bool,
    crashes_later: bool,
    /// A crash below here may bring along something that has functions of its own.
    throws: bool,
}

impl Others {
    fn new(one: &Handing, numbers_stay_numbers: bool) -> Others {
        let taken = SHARED | CAUGHT | CALLED | ANSWERED | if numbers_stay_numbers { 0 } else { NUMBER };
        // With `FAR`, a number that it gets comes out again
        let passes = |is_so: bool| if is_so && !numbers_stay_numbers { FAR } else { 0 };
        let there = one.places.iter().fold(0, |all, one| all | one.3);
        let runs = !numbers_stay_numbers && one.runs & BY_OURS != 0 && one.runs & !OTHERS != 0;
        Others {
            gives: one.gives & taken | passes(one.gives & !OTHERS != 0),
            writes: (one.writes | there) & taken | passes(one.writes & FAR != 0 || there & !OTHERS != 0),
            runs,
            takes: runs && one.runs & (LOADED | MADE) != 0,
            calls: (one.runs | one.hands) & !OTHERS != 0,
            keeps: one.lets_out != Reach::default() || one.leaves != 0 || (one.gives | one.writes | there) & KEPT != 0,
            shares: one.shares,
            waits: one.waits,
            crashes_later: one.crashes_later,
            throws: false,
        }
    }

    fn and(self, one: Others) -> Others {
        let (mut gives, mut writes) = (self.gives | one.gives, self.writes | one.writes);
        // One may write what another one has given, or the other way round
        if writes & ANSWERED != 0 {
            writes |= gives;
        }
        if gives & CALLED != 0 {
            gives |= writes;
        }
        Others { gives, writes, runs: self.runs || one.runs, takes: self.takes || one.takes, calls: self.calls || one.calls, keeps: self.keeps || one.keeps, shares: self.shares || one.shares, throws: self.throws || one.throws, waits: self.waits || one.waits, crashes_later: self.crashes_later || one.crashes_later }
    }

    /// What may be in something that comes from there.
    fn known(self, from: From) -> From {
        [(ANSWERED, self.gives), (CALLED, self.writes)].iter().filter(|one| from & one.0 != 0).fold(0, |all, one| all | one.1)
    }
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
    /// It mentions a function from outside that may keep what it gets, or wait for others.
    keeps: bool,
    waits: bool,
}

/// For the functions in `asked` and everything below them. `more` only get looked at as well.
pub fn find(program: &Program, asked: &[Fun], more: &[Fun]) -> Found {
    let units = program.units();
    let mut nodes: FxHashMap<Target, Node> = FxHashMap::default();
    let mut order: Vec<Target> = vec![];
    let mut todo: Vec<Target> = asked.iter().chain(more).map(|one| Target::Fun(*one)).collect();
    // Who sets what's in the globals before anybody reads it
    let begins = |unit: u32| units[unit as usize].begins.iter().map(move |one| (unit, *one));
    let assumes = units.iter().any(|one| !one.assumed.is_empty());
    todo.extend((0..units.len() as u32).filter(|_| assumes).flat_map(begins).map(|one| program.target(one.0, one.1)));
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
    for (unit, (name, text)) in units.iter().enumerate().flat_map(|one| one.1.assumed.iter().map(move |each| (one.0 as u32, each))) {
        let (mut todo, mut seen) = (vec![program.target(unit, *name)], FxHashSet::default());
        let is_global = matches!(todo[0], Target::Glob(_));
        while let Some(one) = todo.pop() {
            let Some(node) = nodes.get_mut(&one).filter(|_| seen.insert(one)) else { continue };
            node.whole.assumes.push(text.clone());
            // What one of these has set may come from there
            if let Target::Fun(fun) = one
                && units[fun.0 as usize].begins.iter().any(|begin| program.target(fun.0, *begin) == one)
            {
                if !is_global {
                    continue;
                }
                todo.extend((0..units[fun.0 as usize].globals.len() as u32).map(|at| Target::Glob(Glob(fun.0, at))));
            }
            todo.extend(above.get(&one).into_iter().flatten());
        }
    }
    let mut whole = FxHashMap::default();
    for &fun in asked {
        let node = &nodes[&Target::Fun(fun)];
        // What it reaches without going through another function of the project
        let is_ours = |one: &Target| matches!(one, Target::Fun(fun) if function(&units[fun.0 as usize], *fun).is_ours);
        let below = node.calls.iter().chain(&node.mentions).filter(|one| !is_ours(one)).filter_map(|one| nodes.get(one));
        let own = below.fold(node.own, |all, one| all | one.whole.needs);
        let mut one = node.whole.clone();
        one.assumes.sort();
        one.assumes.dedup();
        // To work with what is open already says nothing new next to what has opened it
        if one.needs.0 & Needs::OPENS.0 != 0 && (!own.has(Needs::OPEN) || own.0 & Needs::OPENS.0 != 0) {
            one.needs = one.needs.without(Needs::OPEN);
        }
        whole.insert(fun, one);
    }
    Found { whole, nodes }
}

/// If nobody knows who relies on what.
pub fn all_assumed(units: &[Arc<Unit>]) -> Vec<Text> {
    units.iter().flat_map(|one| &one.assumed).map(|one| one.1.clone()).collect()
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

fn writes_nothing(does: &Does) -> bool {
    matches!(does, Does::Answers | Does::ComparesBytes | Does::Frees(_) | Does::Room { .. } | Does::Ends)
}

fn see_outside(program: &Program, name: &Text, is_call: bool, node: &mut Node) {
    let whole = &mut node.whole;
    let Some(known) = program.outside(name) else {
        whole.open.get_or_insert_with(|| format!("calls `{}`, and nobody here can see what that does", program.shown(name)).into());
        return;
    };
    node.keeps |= !is_call && (known.calls_handed || !writes_nothing(&known.does));
    node.waits |= !is_call && program.waits(name);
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
/// It only ever gets to know more about the rooms of a call, and that ends after two or three looks. This is for something odd: it goes on with what it has then,
/// and the rounds around it look at it again.
const MOST_LOOKS: usize = 20;

/// Some blocks of a function that lead to each other, or a single one.
#[derive(Default)]
struct Part {
    blocks: Vec<usize>,
    is_circle: bool,
    /// From here, it gets to an end that gives something back. From all others, it only gets to a crash.
    comes_back: bool,
}

/// All blocks, in an order in which each one comes after all that lead to it, and first those from where it comes back.
fn parts_of(function: &Function) -> Vec<Part> {
    let next: Vec<Vec<usize>> = function.blocks.iter().map(|block| {
        let mut all = vec![];
        let mut see = |jump: &super::form::Jump| all.push(jump.to as usize);
        for step in &block.steps {
            if let What::Call { if_crash: Some(jump), .. } = &step.what {
                see(jump);
            }
        }
        match &block.end {
            End::Goto(jump) => see(jump),
            End::If { yes, no, .. } => [yes, no].into_iter().for_each(see),
            End::Switch { cases, other, .. } => cases.iter().map(|one| &one.1).chain([other]).for_each(see),
            End::Give(_) | End::Crash(_) | End::Never => {}
        }
        all
    }).collect();
    // The number of a circle is higher than all that it leads to
    let circles = super::circles::numbers(&next);
    let mut parts: Vec<Part> = vec![];
    parts.resize_with(circles.iter().max().map_or(0, |one| one + 1), Part::default);
    for (at, circle) in circles.iter().enumerate() {
        let part = &mut parts[*circle];
        part.is_circle |= !part.blocks.is_empty() || next[at].contains(&at);
        part.blocks.push(at);
    }
    for at in 0..parts.len() {
        parts[at].comes_back = parts[at].blocks.iter().any(|one| matches!(function.blocks[*one].end, End::Give(_)) || next[*one].iter().any(|to| parts[circles[*to]].comes_back));
    }
    parts.reverse();
    parts.sort_by_key(|one| !one.comes_back);
    parts
}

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
    let is_constant = |one: &Glob| global(&units[one.0 as usize], *one).is_constant;
    let mut todo: Vec<Target> = nodes.keys().filter(|one| matches!(one, Target::Glob(one) if !is_constant(one))).copied().collect();
    let mut around: FxHashSet<Glob> = FxHashSet::default();
    while let Some(one) = todo.pop() {
        for one in above.get(&one).into_iter().flatten() {
            if let Target::Glob(glob) = one
                && is_constant(glob)
                && around.insert(*glob)
            {
                todo.push(*one);
            }
        }
    }
    // What the ones that each one mentions, itself or through others, give or write of what isn't known here
    let mut odd: FxHashMap<Target, Others> = FxHashMap::default();
    let explains = std::env::var_os("HOLDS_WHY").is_some();
    // Whoever only calls what lies lower can't change anything there. So all that are equally high can be followed at the same time, and what comes out
    // doesn't depend on which one is done first
    let mut heights: FxHashMap<Target, usize> = FxHashMap::default();
    for one in order.iter().rev() {
        let below = nodes[one].calls.iter().chain(&nodes[one].mentions).filter_map(|below| heights.get(below)).max();
        let height = below.map_or(0, |one| one + 1);
        heights.insert(*one, height);
    }
    let mut waiting: Vec<Vec<Target>> = vec![vec![]; heights.values().max().map_or(0, |one| one + 1)];
    order.iter().for_each(|one| waiting[heights[one]].push(*one));
    let mut is_waiting: FxHashSet<Target> = order.iter().copied().collect();
    let mut same: FxHashMap<Fun, Vec<Reg>> = FxHashMap::default();
    // A big project takes its time. But if this went round in circles, somebody has to see it
    let mut most = 100 * order.len();
    let mut height = 0;
    while height < waiting.len() {
        let now = std::mem::take(&mut waiting[height]);
        now.iter().for_each(|one| _ = is_waiting.remove(one));
        if most > 0 && !now.is_empty() {
            alone::goes_on();
            most = most.saturating_sub(now.len());
        }
        let look = |one: &Target| {
            let mut open = nodes[one].whole.open.clone();
            let node = &nodes[one];
            let given = node.mentions.iter().filter(|below| mentioned.contains(below)).filter_map(|below| if let Target::Fun(fun) = below { handing.get(fun) } else { None });
            let given = given.map(|one| Others::new(one, program.numbers_stay_numbers)).chain(node.calls.iter().chain(&node.mentions).filter_map(|below| odd.get(below).copied()));
            let given = given.fold(Others { keeps: node.keeps, waits: node.waits, throws: node.throws, ..Others::default() }, Others::and);
            let mut followed = None;
            if let Target::Fun(fun) = *one
                && matters.contains(one)
            {
                let (now, rooms) = Flow::new(program, units, fun, &handing, &around, given, same.get(&fun)).follow();
                // What may be a number only counts where it gets called, and whoever gets it may do that as well
                let (runs, handed) = (given.known(now.runs), given.known(now.hands));
                let (calls, hands) = (now.calls | given.known(now.calls) & !NUMBER | runs, now.hands | handed);
                let is_called = calls & BY_OURS != 0 && (calls & NUMBER != 0 || runs & FAR != 0 && hands & NUMBER != 0);
                let is_number = is_called || hands & NUMBER != 0 && given.takes || handed & (NUMBER | FAR) != 0 && given.runs;
                if calls & SHARED != 0 || is_number || calls & CAUGHT != 0 && node.throws {
                    open.get_or_insert_with(|| "calls a function from a place that others may change".into());
                }
                if now.calls & TABLE != 0 {
                    open.get_or_insert_with(|| "hands something on that has functions of its own, and they get called there".into());
                }
                followed = Some((fun, now, rooms));
            }
            if explains && open.is_some() && node.whole.open.is_none() && let Target::Fun(fun) = *one {
                eprintln!("  open: {} {}", program.shown(units[fun.0 as usize].name(function(&units[fun.0 as usize], fun).symbol)), open.as_deref().unwrap_or_default());
            }
            let open = open.or_else(|| node.calls.iter().chain(&node.mentions).filter_map(|below| nodes.get(below)?.whole.open.clone()).next());
            (given, followed, open)
        };
        let is_much = now.iter().filter(|one| matters.contains(one)).count() > 4;
        let found = if is_much { in_parallel(&now, look) } else { now.iter().map(look).collect() };
        for (one, (given, followed, open)) in std::iter::zip(now, found) {
            let mut has_changed = given != odd.get(&one).copied().unwrap_or_default();
            if has_changed {
                odd.insert(one, given);
            }
            if let Some((fun, now, rooms)) = followed {
                if handing.get(&fun) != Some(&now) {
                    handing.insert(fun, now);
                    has_changed = true;
                }
                if !rooms.is_empty() {
                    same.insert(fun, rooms);
                }
            }
            if open.is_some() != nodes[&one].whole.open.is_some() {
                nodes.get_mut(&one).unwrap().whole.open = open;
                has_changed = true;
            }
            for above in above.get(&one).into_iter().flatten().filter(|_| has_changed) {
                if is_waiting.insert(*above) {
                    waiting[heights[above]].push(*above);
                    height = height.min(heights[above]);
                }
            }
        }
        if waiting[height].is_empty() {
            height += 1;
        }
    }
    // What it calls out of its inputs is only open for itself. Whoever calls it knows what they hand over, and that has been followed
    for (fun, _) in handing.iter().filter(|one| one.1.calls & !OTHERS != 0) {
        let open = &mut nodes.get_mut(&Target::Fun(*fun)).unwrap().whole.open;
        open.get_or_insert_with(|| "calls something that it's handed".into());
    }
}

/// The inputs of a function that may have code in them, by their types. With `is_wide`, also an address that nobody promises anything about, such as a `void *`,
/// can be the one of a function.
fn code_in(unit: &Unit, function: &Function, is_wide: bool) -> From {
    let Ok(all) = &function.inputs else { return !0 };
    let mut found = OTHERS & !(TABLE | NUMBER);
    for one in all.iter().filter(|one| has_code(unit, one.ty, is_wide, &mut vec![])) {
        for part in &one.parts {
            let (super::form::Part::Loaded(at, _) | super::form::Part::Address(at)) = part;
            found |= input(*at as usize);
        }
    }
    found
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
    /// For `AROUND`.
    around: &'a FxHashSet<Glob>,
    /// All functions that are mentioned here or below.
    others: Others,
    /// See `code_in`: without and with `is_wide`.
    code: From,
    code_or_any: From,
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
    /// The rooms whose addresses others have are one group, together with one more room that stands for all others: what gets written to an address that nobody
    /// knows may lie in each of them. This is 1 if only those have them who have handed over an input, 2 if somebody outside has got them who may keep them,
    /// and 3 if they're where others look: only then another thread writes in there. What's too small for an address and a number by its type is kept on its own, because
    /// nobody who reads an address there finds that.
    out: u8,
    small: From,
    /// `SHARED`, if others look there, and have been able to do something while this function had to wait. Then that's in there, too.
    waited: From,
    /// It only looks once more at what it writes. By then, more has got out than when it had to wait.
    is_done: bool,
    /// The inputs that are numbers, if numbers can become addresses.
    numbers: From,
    /// Behind the room for strangers, each room has a second one, for everything new that a call leaves in there, or gives as this register. If one call
    /// leaves something in two of them, it may be the same thing. Then they share one, which stands here for both, and everything is worked out again.
    same: Vec<Reg>,
    is_stale: bool,
    /// Something has changed in a room.
    has_moved: bool,
    /// See `Part`, for the block that it looks at. And the blocks where a crash gets to before which others could do something.
    comes_back: bool,
    waits_at: FxHashSet<usize>,
    now: Handing,
    has_changed: bool,
}

/// With this bit, it's no room, but the group that this room is in.
const GROUP: Reg = 1 << 31;
const NO_GROUP: Reg = Reg::MAX;
/// With this bit, it's no room either, but what lies behind the input with that number. With both of them, it's no address, but what lies there.
const BEHIND_INPUT: Reg = 1 << 29;
const LIES_THERE: Reg = 1 << 30 | BEHIND_INPUT;
const BEHIND: Reg = LIES_THERE;

type Leads = Vec<(Reg, Option<i64>)>;

/// The width of something in memory if nobody knows it.
const ANY_SIZE: u64 = i64::MAX as u64;

impl<'a> Flow<'a> {
    fn new(program: &'a Program, units: &'a [Arc<Unit>], fun: Fun, handing: &'a FxHashMap<Fun, Handing>, around: &'a FxHashSet<Glob>, others: Others, same: Option<&Vec<Reg>>) -> Self {
        let unit = &units[fun.0 as usize];
        let function = function(unit, fun);
        let now = handing.get(&fun).cloned().unwrap_or_default();
        let is_number = |kind: &Kind| !program.numbers_stay_numbers && matches!(kind, Kind::Num(64..));
        let numbers = function.params.iter().enumerate().filter(|one| is_number(&one.1.1)).fold(0, |all, one| all | input(one.0));
        let same = same.cloned().unwrap_or_else(|| (0..=function.registers).collect());
        let mut flow = Flow { program, units, fun, function, handing, around, others, code: code_in(unit, function, false), code_or_any: code_in(unit, function, true), from: vec![], rooms: vec![], inside: FxHashMap::default(), groups: vec![], out: 0, small: 0, waited: 0, is_done: false, numbers, same, is_stale: false, has_moved: false, comes_back: true, waits_at: FxHashSet::default(), behind: FxHashMap::default(), whole: FxHashMap::default(), now, has_changed: true };
        flow.begin();
        flow
    }

    /// Nothing is known but the inputs.
    fn begin(&mut self) {
        let many = self.function.registers as usize;
        (self.from, self.rooms) = (vec![0; many], vec![vec![]; many]);
        for (at, (reg, kind)) in self.function.params.iter().enumerate() {
            let is_plain = self.program.numbers_stay_numbers && (!may_lead(kind) || self.code & input(at) == 0);
            if !is_plain {
                (self.from[*reg as usize], self.rooms[*reg as usize]) = (input(at), vec![(at as Reg | BEHIND_INPUT, Some(0))]);
            }
        }
        (self.groups, self.out, self.small, self.waited) = (vec![NO_GROUP; 2 * (many + 1)], 0, 0, 0);
        [&mut self.behind, &mut self.whole].into_iter().for_each(FxHashMap::clear);
        self.inside.clear();
        self.bring_together(&vec![(self.strangers(), None)]);
        (self.is_stale, self.has_changed) = (false, true);
    }

    /// The second answer is `same`, for the next time. It's empty if no two rooms share anything.
    fn follow(mut self) -> (Handing, Vec<Reg>) {
        let parts = parts_of(self.function);
        let (back, lost) = parts.split_at(parts.partition_point(|one| one.comes_back));
        while self.settle(back) && self.settle(lost) {
            if !self.is_stale {
                let is_shared = self.same.iter().zip(0..).any(|one| *one.0 != one.1);
                return (self.now, if is_shared { self.same } else { vec![] });
            }
            self.begin(); // only as often as there are two rooms to share
        }
        // It goes further than anybody wants to follow
        let all = !OTHERS | SHARED | MADE | LOADED;
        (Handing { calls: all, runs: all, gives: all, writes: all, hands: all, into: Reach::ALL, lends: Reach::ALL, news: Reach::ALL, gives_new: true, waits: true, crashes_later: true, leaves: all, lets_out: Reach::ALL, shares: true, makes: !OTHERS, bases: !OTHERS, indexes: !OTHERS, near: vec![], is_far: true, places: vec![] }, vec![])
    }

    /// False if that never ends.
    fn settle(&mut self, parts: &[Part]) -> bool {
        for part in parts {
            // Each round takes everything at least one block further
            let mut most = 50 + part.blocks.len();
            self.has_changed = true;
            while std::mem::take(&mut self.has_changed) {
                self.go_once(part);
                self.has_changed &= part.is_circle;
                if most == 0 {
                    return false;
                }
                most -= 1;
            }
        }
        if !self.is_stale {
            // What it writes, and where, is what's there at the end: `*a = r; r->run = f`. But what it calls is what was there at that time
            let before = Handing { places: vec![], ..self.now.clone() };
            self.is_done = true;
            parts.iter().for_each(|one| self.go_once(one));
            self.is_done = false;
            self.now = Handing { writes: self.now.writes, places: std::mem::take(&mut self.now.places), into: self.now.into, lends: self.now.lends, news: self.now.news, leaves: self.now.leaves, lets_out: self.now.lets_out, shares: self.now.shares, makes: self.now.makes, bases: self.now.bases, indexes: self.now.indexes, ..before };
        }
        true
    }

    fn go_once(&mut self, part: &Part) {
        for at in &part.blocks {
            let block = &self.function.blocks[*at];
            self.comes_back = part.comes_back;
            if self.waits_at.contains(at) {
                self.wait();
            }
            for step in &block.steps {
                // What a call has written somewhere may be what it calls then
                for _ in 0..if matches!(step.what, What::Call { .. }) { MOST_LOOKS } else { 1 } {
                    self.has_moved = false;
                    self.step(&step.what);
                    if !self.has_moved {
                        break;
                    }
                }
            }
            match &block.end {
                End::Goto(jump) => self.jump(jump),
                End::If { yes, no, .. } => [yes, no].into_iter().for_each(|jump| self.jump(jump)),
                End::Switch { cases, other, .. } => cases.iter().map(|one| &one.1).chain([other]).for_each(|jump| self.jump(jump)),
                End::Give(Some(val)) => {
                    let (from, rooms) = self.val_as(val, &Kind::Address);
                    let (inside, more) = self.all_inside(&rooms);
                    let from = from | inside | self.kept(&more);
                    let is_new = rooms.iter().any(|one| one.0 & BEHIND == 0);
                    self.has_changed |= self.now.gives | from != self.now.gives || is_new && !self.now.gives_new;
                    self.now.gives |= from;
                    self.now.gives_new |= is_new;
                }
                _ => {}
            }
        }
    }

    /// Something gets called that comes from there. If it lay in memory behind an input, whoever hands that over wants to know where.
    fn runs_at(&mut self, from: From, leads: &Leads) {
        if from & LOADED == 0 || from & !OTHERS == 0 {
            return;
        }
        // Whoever walks along a list by calling itself always finds one more
        let there = leads.iter().filter(|one| one.0 & BEHIND == LIES_THERE).map(|one| (one.0 & !BEHIND, one.1)).collect();
        self.has_changed |= join(&mut self.now.near, &there);
        if from & FAR != 0 && !self.now.is_far {
            self.now.is_far = true;
            self.has_changed = true;
        }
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
                (if self.units[one.0 as usize].steady.contains(&global.symbol) { STEADY } else if global.may_get_code { SHARED } else if global.is_constant { is_table as From * TABLE | self.around.contains(&one) as From * AROUND } else { NUMBER }, vec![])
            }
            Val::Unknown(kind, _) => (self.unknown(kind), vec![]),
            _ => (0, vec![]),
        }
    }

    /// Where something may come from that the reader has no words for. Many numbers at once, such as in the library's search tables, are no function, and
    /// neither is a decimal from `sin`, or a number with less bits than an address. Only the project itself may put one together from them.
    fn unknown(&self, kind: &Kind) -> From {
        let is_plain = !self.function.is_ours && match kind {
            Kind::Many(all, _) => all.iter().all(|one| matches!(one.1, Kind::Num(_) | Kind::Float(_))),
            _ => matches!(kind, Kind::Float(_) | Kind::Num(..64)),
        };
        if self.carries(kind) && !is_plain { SHARED | LOADED } else { 0 }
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
                None => self.inside.get(&room).into_iter().flat_map(|one| one.values()).for_each(&mut see),
            }
            if self.is_out(room) {
                from |= self.small | self.waited;
            }
        }
        (from, found)
    }

    /// The group that a room belongs to, or what has become of a group.
    fn group_of(&self, room: Reg) -> Option<Reg> {
        if room & BEHIND != 0 {
            return None;
        }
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
            self.has_moved |= own.is_none() || all.is_some();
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
            self.go_out(group);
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
        for (room, at) in rooms.iter().filter(|one| one.0 & BEHIND == 0) {
            let group = self.group_of(*room);
            let mut is_new = false;
            if let Some(group) = group {
                let beyond = self.beyond(group, leads);
                is_new = add_to(self.whole.entry(group).or_default(), from, &beyond);
                if room & GROUP != 0 {
                    is_new |= add_to(self.behind.entry(group).or_default(), from, &beyond);
                }
            }
            if room & GROUP == 0 {
                is_new |= add_to(self.inside.entry(*room).or_default().entry((*at, size)).or_default(), from, leads);
            }
            self.has_changed |= is_new;
            self.has_moved |= is_new;
            if let Some(group) = group.filter(|_| is_new) {
                self.go_out(group);
            }
        }
    }

    /// What lies there, so many bytes from this place on.
    fn load(&self, rooms: &Leads, size: u64) -> (From, Leads) {
        let mut all = (0, vec![]);
        for (room, at) in rooms {
            if let Some(group) = self.group_of(*room) {
                // Somebody may have written that there without knowing which room it is
                let (from, leads) = if room & GROUP != 0 { &self.whole[&group] } else { &self.behind[&group] };
                // In Java and .NET, the class of an object stands at its beginning, and nobody can change that
                let is_class = self.program.numbers_stay_numbers && *at == Some(0);
                add_to(&mut all, *from | if self.is_out(*room) && !is_class { self.waited } else { 0 }, leads);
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

    /// The room that stands for everything that others may have written into those that are out.
    fn strangers(&self) -> Reg {
        self.function.registers
    }

    fn is_out(&self, room: Reg) -> bool {
        self.out > 0 && room & BEHIND == 0 && self.group_of(room) == self.group_of(self.strangers())
    }

    /// Others have the addresses of these rooms from now on.
    fn let_out(&mut self, rooms: &Leads, how: u8) {
        let mut all: Leads = rooms.iter().copied().filter(|one| one.0 & BEHIND == 0).collect();
        if how == 0 || all.is_empty() {
            return;
        }
        if how > self.out {
            (self.out, self.has_changed, self.has_moved) = (how, true, true);
        }
        all.insert(0, (self.strangers(), None));
        if let Some(group) = self.bring_together(&all) {
            self.go_out(group);
        }
    }

    /// Something has changed in that group. If it's what's out, then so is all that this leads to.
    fn go_out(&mut self, group: Reg) {
        if self.group_of(self.strangers()) != Some(group) {
            return;
        }
        let (from, mut leads) = self.whole[&group].clone();
        if self.out > 1 {
            self.lets_out(self.reach(from | self.small | self.waited, &leads));
        }
        leads.retain(|one| one.0 & BEHIND == 0);
        if !leads.is_empty() {
            leads.insert(0, (group, None));
            self.bring_together(&leads); // and that comes here again
        }
    }

    /// Others get to do something here. What they have the address of may have anything in it then.
    fn wait(&mut self) {
        let told = if self.comes_back { &mut self.now.waits } else { &mut self.now.crashes_later };
        self.has_changed |= !std::mem::replace(told, true);
        if self.out > 2 && self.waited == 0 && !self.is_done {
            (self.waited, self.has_changed, self.has_moved) = (SHARED, true, true);
        }
    }

    /// The room for what's new in all of these.
    fn new_in(&mut self, rooms: impl Iterator<Item = Reg>) -> Option<Reg> {
        let mut all = None;
        for room in rooms {
            let mut one = room & !GROUP;
            if one > self.strangers() {
                one -= self.strangers() + 1;
            }
            while self.same[one as usize] != one {
                one = self.same[one as usize];
            }
            let first = *all.get_or_insert(one);
            if first != one {
                self.same[one as usize] = first;
                self.is_stale = true;
            }
        }
        all.map(|one| one + self.strangers() + 1)
    }

    /// Something new gets written there.
    fn is_new_at(&mut self, there: Reach) {
        let all = self.now.news.and(there);
        self.has_changed |= all != self.now.news;
        self.now.news = all;
    }

    fn shares(&mut self, is_so: bool) {
        self.has_changed |= is_so && !self.now.shares;
        self.now.shares |= is_so;
    }

    fn lets_out(&mut self, more: Reach) {
        let all = self.now.lets_out.and(more);
        self.has_changed |= all != self.now.lets_out;
        self.now.lets_out = all;
    }

    /// May anybody have the address of one of these?
    fn kept(&self, rooms: &Leads) -> From {
        if self.out > 1 && rooms.iter().any(|one| self.is_out(one.0)) { KEPT } else { 0 }
    }

    /// Something gets written to an address that comes from there, together with the addresses of these rooms.
    fn sent(&mut self, to: From, size: u64, from: From, leads: &Leads, more: &Leads, lends: Reach) {
        self.sent_as(self.shared(to), to, size, from, leads, more, lends);
    }

    /// How far that gets out which gets written to this address. What a library of Java or .NET keeps for itself is seen by nobody else, and what the
    /// functions that get called here have left somewhere only leads to others if one of them has it from there.
    fn shared(&self, to: From) -> u8 {
        let to = to | self.others.known(to);
        // The library has made an address of a number that it got: whoever hands that over knows whether it is one
        let made = if to & BY_OURS == 0 { MADE | MADE_AS_IT_CAME } else { 0 };
        let inside = CALLED | ANSWERED | made | if self.others.throws { 0 } else { CAUGHT };
        let is_seen = to & ANYBODY & !inside != 0;
        if is_seen && (self.function.is_ours || !self.program.numbers_stay_numbers) { 3 } else { 2 }
    }

    fn sent_as(&mut self, how: u8, to: From, size: u64, from: From, leads: &Leads, more: &Leads, lends: Reach) {
        let is_open = to & ANYBODY != 0;
        // One that comes out of the own rooms leads to where they say, and nowhere else
        let is_other = is_open || to & !OTHERS != 0;
        self.let_out(more, if is_open { how } else { is_other as u8 });
        if is_open {
            self.lets_out(lends);
            // The address of a function leads to nothing that anybody could change
            self.shares(how == 3 && (!more.is_empty() || lends != Reach::default()));
        }
        if to & ANYWHERE != 0 && is_other {
            let plain = if size >= 8 || from & (MADE | MADE_AS_IT_CAME) != 0 { 0 } else { from & !self.code_or_any & !TABLE };
            self.has_changed |= self.small | plain != self.small;
            self.small |= plain;
            self.left(from & !plain, leads, is_open);
        }
    }

    /// Others may have written this into what's out by now.
    fn left(&mut self, from: From, leads: &Leads, is_open: bool) {
        if is_open {
            self.has_changed |= self.now.leaves | from != self.now.leaves;
            self.now.leaves |= from;
        }
        let leads: Leads = leads.iter().copied().filter(|one| one.0 & BEHIND == 0).collect();
        let anywhere = self.group_of(self.strangers()).map(|one| (one, None)).into_iter().collect();
        self.put(&anywhere, ANY_SIZE, from & !KEPT, &leads);
    }

    /// Where the addresses may come from that lie right behind this one. What `read` has put there is none, and neither is what others keep in a global.
    fn addresses(&self, (from, rooms): &(From, Leads)) -> From {
        let there = rooms.iter().filter_map(|one| self.inside.get(&one.0)).flatten().filter(|one| one.0.1 == 8);
        there.fold(if from & (ANYWHERE | !OTHERS) != 0 { *from } else { 0 }, |all, one| all | one.1.0)
    }

    /// What lies at this address.
    fn found(&self, from: From, rooms: &Leads, size: u64) -> (From, Leads) {
        let (inside, mut leads) = self.load(rooms, size);
        let from = if from & (NOWHERE | FIXED) != 0 { followed(from) } else { from };
        if from & (LOADED | FAR) != 0 {
            return (loaded(from) | inside | if from & AROUND != 0 && from & LOADED != 0 { NUMBER } else { 0 }, leads);
        }
        let there = rooms.iter().filter(|one| one.0 & BEHIND == BEHIND_INPUT).map(|one| (one.0 | LIES_THERE, one.1)).collect();
        join(&mut leads, &there);
        (loaded(from) & !FAR | inside, leads)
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
                    origin |= self.address_of(number);
                }
                if origin & !OTHERS != 0 && number != 0 {
                    let (bases, indexes) = (self.now.bases | origin & !OTHERS, self.now.indexes | number);
                    self.has_changed |= (bases, indexes) != (self.now.bases, self.now.indexes);
                    (self.now.bases, self.now.indexes) = (bases, indexes);
                }
                origin |= number & (SHARED | CALLED | ANSWERED | CAUGHT);
                let rooms = rooms.into_iter().map(|(room, at)| (room, at.filter(|at| by.is_empty() && at.abs() < 4096).map(|at| at + plus))).collect();
                self.set(*to, origin, rooms);
            }
            What::Load { to, at, kind, .. } => {
                let (from, rooms) = self.val_as(at, &Kind::Address);
                let small = if *kind != Kind::Address && rooms.iter().any(|one| self.is_out(one.0)) { self.small } else { 0 };
                let (from, leads) = self.found(from, &rooms, kind.size());
                let from = from | small;
                // A number that went in there, and comes out as an address: that's `union`, or `memcpy`. A closure of Rust in a box has its numbers next to its
                // functions, and after some calls nobody can tell them apart. Then it's no sign of that
                let is_mixed = self.program.tables_are_open && from & FAR != 0;
                let numbers = if is_mixed { 0 } else { from & self.numbers };
                let made = if *kind == Kind::Address && numbers != 0 { self.address_of(numbers) } else { 0 };
                self.set(*to, self.read_as(kind, from | made), leads);
            }
            What::Store { val, at, kind, .. } => {
                let (from, leads) = self.val_as(val, kind);
                let (to, rooms) = self.val(at);
                self.put(&rooms, kind.size(), from, &leads);
                if to != 0 {
                    // behind an input, or where others can see it
                    let (inside, more) = self.all_inside(&leads);
                    let lends = self.reach(from | inside, &more);
                    if more.iter().any(|one| one.0 & BEHIND == 0) {
                        self.is_new_at(self.reach(to, &rooms));
                    }
                    self.sent(to, kind.size(), far(from), &leads, &more, lends);
                    // A number like 7 is no address, although it may have come out of a room that has some
                    let kept = if matches!(kind.size(), 2 | 4) { 0 } else { self.kept(&more) };
                    self.write_to((to, &rooms), kind.size(), from | inside | kept, lends);
                }
            }
            What::Copy { to, from, .. } => {
                let (origin, rooms) = self.val(from);
                let lends = self.reach(origin, &rooms).further();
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
                    let lends = lends.and(self.reach(inside, &leads));
                    self.sent(target, ANY_SIZE, far(origin | inside), &leads, &leads, lends);
                    if leads.iter().any(|one| one.0 & BEHIND == 0) {
                        self.is_new_at(self.reach(target, &into));
                    }
                    self.write(origin | inside | self.kept(&leads), lends, self.reach(target, &into));
                }
            }
            What::Fill { at, byte, .. } => {
                let (from, (to, rooms)) = (self.val(byte).0, self.val(at));
                if to != 0 {
                    self.sent(to, ANY_SIZE, from, &vec![], &vec![], Reach::default());
                    self.write(from, Reach::default(), self.reach(to, &rooms));
                }
                let anywhere = rooms.into_iter().map(|one| (one.0, None)).collect();
                self.put(&anywhere, ANY_SIZE, from, &vec![]);
            }
            What::Call { to, who, args, kind, if_crash } => {
                let crashes_later = self.call(to.filter(|_| self.carries(kind)), kind, who, args);
                match if_crash {
                    Some(jump) if crashes_later => self.has_changed |= self.waits_at.insert(jump.to as usize),
                    None => self.now.crashes_later |= crashes_later,
                    _ => {}
                }
                if_crash.iter().for_each(|jump| self.jump(jump));
            }
            What::Unknown { to: Some(to), why, .. } if **why == *form::CAUGHT => self.set(*to, CAUGHT, vec![(*to, None)]),
            What::Unknown { to: None, is_harmless: true, .. } => self.wait(),
            What::Unknown { to: Some(to), kind, .. } => {
                let from = self.unknown(kind);
                if from != 0 {
                    self.set(*to, from, vec![(*to, None)]);
                }
            }
            What::Choose { to, yes, no, .. } => {
                // What it depends on is no part of what comes out
                // Java says that nobody knows an object if it's of another class. It's still the same one, and it comes from where that comes from
                let is_same = |one: &&&Val| !(self.program.numbers_stay_numbers && matches!(one, Val::Unknown(Kind::Address, _)));
                for (from, rooms) in [yes, no].iter().filter(is_same).map(|one| self.val(one)).collect::<Vec<_>>() {
                    self.set(*to, from, rooms);
                }
            }
            What::Turn { to, into: Kind::Address, a, .. } => {
                let (from, rooms) = self.val(a);
                // One that's put together here, maybe bit by bit from another one, can be the address of anything
                let is_anything = from == 0 && self.function.is_ours && !self.program.numbers_stay_numbers && matches!(a, Val::Reg(_));
                let made = if is_anything { FIXED } else { self.address_of(from) };
                self.set(*to, made, rooms);
            }
            other => {
                let (mut from, mut rooms) = (0, vec![]);
                let is_math = matches!(other, What::Math { .. });
                vals_of(other, &mut |val| {
                    let one = self.val(val);
                    from |= one.0;
                    join(&mut rooms, &one.1.into_iter().map(|one| (one.0, one.1.filter(|_| !is_math))).collect());
                });
                if let Some(to) = written(other) {
                    self.set(to, from, rooms);
                }
            }
        }
    }

    /// Somebody makes an address of a number from there.
    fn address_of(&mut self, number: From) -> From {
        let made = made_of(number, self.function.is_ours);
        let makes = self.now.makes | if made & MADE_AS_IT_CAME != 0 { number & !OTHERS } else { 0 };
        self.has_changed |= makes != self.now.makes;
        self.now.makes = makes;
        made
    }

    fn has_functions(&self, unit: u32, global: &super::form::Global) -> bool {
        let is_ours = |one| matches!(self.program.target(unit, one), Target::Fun(fun) if function(&self.units[fun.0 as usize], fun).is_ours);
        let mut found = false;
        global.parts.iter().for_each(|one| names_in(&one.1, &mut |name| found |= is_ours(name)));
        found
    }

    /// Something gets written to an address that comes from there. If it's clear where that is, only that place has it.
    fn write_to(&mut self, (to, rooms): (From, &Leads), size: u64, from: From, lends: Reach) {
        let places: Vec<_> = rooms.iter().filter(|one| one.0 & BEHIND == BEHIND_INPUT).map(|one| ((one.0 & !BEHIND) as usize, one.1, size)).collect();
        let is_known = to & OTHERS == 0 && self.reach(to, rooms).behind == 0 && self.now.places.len() + places.len() <= 32;
        // Whoever reads a number out of a global knows by itself that others may change it
        if !is_known && to & !(SHARED | NUMBER | STEADY | TABLE) != 0 {
            return self.write(far(from), lends, self.reach(to, rooms));
        }
        self.write(from & !(NUMBER | FAR), lends, Reach::default());
        for (input, at, size) in places {
            let known = self.now.places.iter().position(|one| (one.0, one.1, one.2) == (input, at, size));
            let place = known.unwrap_or(self.now.places.len());
            if known.is_none() {
                self.now.places.push((input, at, size, 0));
            }
            let old = &mut self.now.places[place].3;
            self.has_changed |= known.is_none() || *old | from != *old;
            *old |= from;
        }
    }

    fn write(&mut self, from: From, lends: Reach, into: Reach) {
        if from == 0 {
            return;
        }
        let new = (self.now.writes | from, self.now.lends.and(lends), self.now.into.and(into));
        if new != (self.now.writes, self.now.lends, self.now.into) {
            (self.now.writes, self.now.lends, self.now.into) = new;
            self.has_changed = true;
        }
    }

    /// Where this address comes from. If no lead says so, it can be anywhere behind these inputs.
    fn reach(&self, from: From, leads: &Leads) -> Reach {
        let of = |bits: Reg| leads.iter().filter(|one| one.0 & BEHIND == bits).fold(0, |all, one| all | input((one.0 & !BEHIND) as usize));
        let (itself, behind) = (of(BEHIND_INPUT), of(LIES_THERE));
        let unknown = from & !OTHERS & if from & FAR != 0 { !0 } else { !(itself | behind) };
        Reach { itself: itself | unknown, behind: behind | unknown }
    }

    /// The rooms that this value leads to, and those that lie behind them, with how far that is behind the own inputs. `inside`: what lies in all of them.
    fn both_ways(&self, (from, leads): &(From, Leads), inside: &(From, Leads)) -> [(Leads, Reach); 2] {
        let own = |leads: &Leads| leads.iter().filter(|one| one.0 & BEHIND == 0).map(|one| (one.0, None)).collect::<Leads>();
        let (rooms, reach) = (own(leads), self.reach(*from, leads));
        let mut there = vec![];
        for one in &rooms {
            join(&mut there, &self.load(&vec![*one], ANY_SIZE).1);
        }
        if there.is_empty() {
            return [(rooms, reach), (vec![], reach.further().and(self.reach(inside.0, &vec![])))];
        }
        let more = self.all_inside(&there).1;
        [(rooms, reach), (own(&more), reach.further().and(self.reach(inside.0, &more)))]
    }

    /// True if it crashes after others may have done something.
    fn call(&mut self, to: Option<Reg>, kind: &Kind, who: &Who, args: &[(Val, Kind)]) -> bool {
        let each: Vec<(From, Leads)> = args.iter().map(|(val, kind)| self.val_as(val, kind)).collect();
        let carry: Vec<bool> = args.iter().map(|one| self.carries(&one.1)).collect();
        let unit = &self.units[self.fun.0 as usize];
        // what each input brings along, with everything behind it
        let insides: Vec<(From, Leads)> = each.iter().map(|one| self.all_inside(&one.1)).collect();
        let brings: Vec<From> = std::iter::zip(std::iter::zip(&each, &insides), &carry).map(|((one, inside), carries)| if *carries { one.0 | inside.0 } else { 0 }).collect();
        let all = brings.iter().fold(0, |all, one| all | one);
        let itself = |inputs: From| std::iter::zip(&each, &carry).enumerate().filter(|(at, (_, carries))| inputs & input(*at) != 0 && **carries).fold(0, |all, (_, (one, _))| all | one.0);
        let translate = |inputs: From| {
            let of_inputs = brings.iter().enumerate().filter(|(at, _)| inputs & input(*at) != 0).fold(0, |all, one| all | one.1);
            // It's as it came there, but maybe not here any more
            let further = if inputs & LOADED != 0 && itself(inputs) & AROUND != 0 { NUMBER } else { 0 };
            of_inputs | further | inputs & OTHERS | if inputs & MADE_AS_IT_CAME != 0 && itself(inputs) & LOADED != 0 { MADE } else { 0 }
        };
        // A closure can have a number in it that it has caught. That's not what gets called, unless the one below makes an address of a number, or the
        // number lies where the called address should
        let called = |all: From, inputs: From, there: From| {
            let itself = itself(inputs);
            let is_number = (itself | there) & NUMBER != 0 || inputs & MADE != 0 && all & (NUMBER | STEADY) != 0 || inputs & MADE_AS_IT_CAME != 0 && itself & STEADY != 0;
            all & !NUMBER | if is_number { SHARED } else { 0 }
        };
        // Otherwise it can only be one of the functions that are mentioned here or below
        let is_unknown = |one: From| one & !(LOADED | BY_OURS | NOWHERE) != 0;
        let mut to_ours = 0;
        // What gets called itself. Its type says less than that
        let mut runs = 0;
        let mut hands = 0;
        // Whose rooms it may leave the address of somewhere else: `next` writes where the element is into its answer. And where it may write
        let (mut lends, mut into, mut news) = (Reach::ALL, Reach::ALL, Reach::ALL);
        // Whose addresses anybody may have then, and what gets written where that can be. `target`: where what's handed over may get written
        let (mut lets_out, mut leaves, mut target, mut by_others) = (Reach::default(), 0, 0, 0);
        let (mut is_quiet, mut gives_new, mut shares, mut made_there, mut waits, mut crashes_later, mut runs_others) = (false, true, false, 0, false, false, false);
        // The numbers that it makes addresses of
        let mut makes: From = !0;
        let (calls, gives, writes) = match who {
            Who::Value(val) => {
                // Nobody knows which one it is, so everything that it gets may come back, or lie in what it gets. But a number is no function
                let gives = all & self.code_or_any | all & TABLE;
                runs = followed(self.val_as(val, &Kind::Address).0) | if self.function.is_ours { BY_OURS } else { 0 };
                self.runs_at(runs, &self.val(val).1);
                hands = all;
                if self.others.keeps || is_unknown(runs) {
                    (lets_out, by_others) = (Reach::ALL, CALLED | LOADED);
                    (shares, runs_others) = (self.others.shares, true); // and if it's an input, whoever hands that over knows
                }
                (runs | all & !NUMBER, gives | ANSWERED | LOADED, gives | CALLED | LOADED)
            }
            Who::Known(name) => match body(self.program, self.units, self.fun.0, *name) {
                Some(Target::Fun(fun)) => {
                    let mut below = self.handing.get(&fun).cloned().unwrap_or_default().of_numbers(|bases| itself(bases) & (NOWHERE | FIXED) != 0);
                    // Rust makes an address of 8 for a list without any elements. If all of the numbers stand there like that, no address comes in with them
                    let numbers = std::iter::zip(args, &each).enumerate().filter(|one| below.makes & input(one.0) != 0);
                    let is_plain = |(val, one): (&(Val, Kind), &(From, Leads))| one.0 == 0 && one.1.is_empty() && !matches!(val.0, Val::Num(4096.., _));
                    if numbers.map(|one| one.1).all(is_plain) {
                        below = below.without(MADE_AS_IT_CAME);
                    }
                    makes = below.makes;
                    let all_makes = self.now.makes | itself(makes) & !OTHERS;
                    self.has_changed |= all_makes != self.now.makes;
                    self.now.makes = all_makes;
                    (lends, into, news, lets_out) = (below.lends, below.into, below.news, below.lets_out);
                    (gives_new, waits, crashes_later) = (below.gives_new, below.waits, below.crashes_later);
                    runs_others = (below.runs | below.hands) & !OTHERS != 0;
                    shares = below.shares || self.others.shares && runs_others;
                    let gone = if shares { 3 } else { 2 };
                    leaves = translate(below.leaves) & if below.leaves & FAR == 0 { !NUMBER } else { !0 } | below.leaves & NUMBER;
                    // What lies where it finds the address that it calls
                    let mut there = if below.is_far { translate(below.runs) } else { 0 };
                    self.runs_at(if below.is_far { there | FAR } else { 0 }, &vec![]);
                    let moved = |rooms: &Leads, by: Option<i64>| rooms.iter().map(|one| (one.0, one.1.zip(by).map(|(at, by)| at + by))).collect();
                    let made = |from: From| if from & MADE != 0 && from & BY_OURS != 0 && from & (NUMBER | STEADY) != 0 { from | SHARED } else { from };
                    for (input, at, size, from) in below.places {
                        let Some((to, rooms)) = each.get(input) else { continue };
                        let (from, rooms) = (made(translate(from)), moved(rooms, at));
                        self.let_out(&rooms, if from & KEPT != 0 { gone } else { 0 });
                        self.put(&rooms, size, from & !KEPT, &vec![]);
                        if *to != 0 {
                            self.sent(*to, size, from, &vec![], &vec![], Reach::default());
                            target |= *to;
                            self.write_to((*to, &rooms), size, from, Reach::default());
                        }
                    }
                    for (input, at) in below.near {
                        let Some((from, rooms)) = each.get(input as usize) else { continue };
                        let rooms = moved(rooms, at);
                        let (found, leads) = self.found(*from, &rooms, 8);
                        self.runs_at(found, &leads);
                        there |= found;
                    }
                    // It's one of the places that are known, or the input itself
                    let is_near = !below.is_far && below.runs & (MADE | MADE_AS_IT_CAME) == 0;
                    let its_runs = if is_near { itself(below.runs) | there | below.runs & OTHERS } else { translate(below.runs) };
                    // It takes a number of ours for an address, out of a `union` for instance
                    if below.runs & LOADED != 0 && below.runs & BY_OURS != 0 && its_runs & self.numbers != 0 {
                        made_there = self.address_of(its_runs & self.numbers);
                    }
                    if self.program.numbers_stay_numbers || below.runs & BY_OURS == 0 {
                        there = 0;
                    }
                    if below.is_far && itself(below.runs) & AROUND != 0 {
                        there |= NUMBER;
                    }
                    let calls = called(translate(below.calls), below.calls, there);
                    let its_runs = called(its_runs, below.runs, there);
                    hands = translate(below.hands);
                    runs = its_runs & if below.runs & MADE != 0 && below.runs & BY_OURS != 0 {
                        !0
                    } else if below.runs & LOADED == 0 {
                        itself(below.runs) | OTHERS
                    } else {
                        itself(below.runs) & if below.runs & MADE_AS_IT_CAME != 0 { !0 } else { 0 } | its_runs & if below.runs & BY_OURS != 0 { self.code_or_any } else { self.code } | OTHERS
                    };
                    let bases = self.now.bases | itself(below.bases) & !OTHERS;
                    if bases != self.now.bases || below.bases != 0 && translate(below.indexes) & !self.now.indexes != 0 && itself(below.bases) & !OTHERS != 0 {
                        (self.now.bases, self.now.indexes) = (bases, self.now.indexes | translate(below.indexes));
                        self.has_changed = true;
                    }
                    if function(&self.units[fun.0 as usize], fun).is_ours {
                        to_ours = calls & TABLE;
                    }
                    // What lies further back than the value that comes back is still known by the rooms that it leads to
                    let gives = if below.gives & LOADED == 0 { itself(below.gives) | below.gives & OTHERS } else { translate(below.gives) };
                    let writes = translate(below.writes) & if below.writes & FAR == 0 { !NUMBER } else { !0 } | below.writes & NUMBER;
                    (calls, made(gives), made(writes))
                }
                _ => match self.program.outside(unit.name(*name)) {
                    Some(known) if known.does == Does::Crashes => {
                        (lends, into, news) = (Reach::default(), Reach::default(), Reach::default());
                        lets_out = Reach::ALL; // whoever catches it has that
                        (0, 0, 0)
                    }
                    Some(known) => {
                        // It takes no number for an address
                        let numbers = args.iter().enumerate().take(INPUTS as usize).filter(|one| matches!(one.1.1, Kind::Num(_))).fold(0, |all, one| all | input(one.0));
                        into = Reach { itself: !numbers, behind: !numbers };
                        if known.does == Does::Anything {
                            lets_out = Reach::ALL;
                        }
                        // One that calls nobody only writes to where its inputs lead
                        by_others = if known.calls_handed && (self.others.keeps || is_unknown(all)) { CALLED | LOADED } else { 0 };
                        shares = known.calls_handed && self.others.shares;
                        // `Thread.sleep(20)`: in C, nobody may count on what others do in the meantime
                        waits = self.program.waits(unit.name(*name)) || self.program.numbers_stay_numbers && known.needs.has(Needs::WAITS);
                        runs_others = known.calls_handed;
                        is_quiet = !known.calls_handed;
                        let writes_nothing = is_quiet && writes_nothing(&known.does);
                        if writes_nothing {
                            (lends, into, news) = (Reach::default(), Reach::default(), Reach::default());
                        } else if is_quiet && known.does == Does::Nothing {
                            (lends, into, news) = (Reach::default(), Reach { itself: input(0), behind: input(0) }, Reach::default());
                        }
                        let is_ours = self.function.is_ours && itself(!0) & (CALLED | ANSWERED) != 0;
                        hands = if known.calls_handed { all } else { 0 };
                        if known.calls_handed && is_ours {
                            runs = itself(!0) & (CALLED | ANSWERED) | BY_OURS;
                        }
                        if known.brings_numbers && let ([(to, rooms), ..], [_, (Val::Num(size, _), _), ..]) = (&each[..], args) {
                            let size = u64::try_from(*size).unwrap_or(ANY_SIZE);
                            self.put(rooms, size, NUMBER, &vec![]);
                            if *to != 0 {
                                self.sent(*to, size, NUMBER, &vec![], &vec![], Reach::default());
                                self.write_to((*to, rooms), size, NUMBER, Reach::default());
                            }
                        }
                        // It takes no number for an address, neither one that it gets nor one that lies somewhere
                        let all: From = std::iter::zip(&brings, std::iter::zip(&each, args)).filter(|one| one.1.1.1 == Kind::Address).fold(0, |all, (from, (own, _))| all | from & !NUMBER | own.0);
                        let given = loaded(all & self.code_or_any);
                        (if known.calls_handed { all | if is_ours { BY_OURS } else { 0 } } else { 0 }, match kind {
                            // Nobody here has chosen that number
                            Kind::Num(_) | Kind::Float(_) if self.function.is_ours => {
                                gives_new = false;
                                NUMBER
                            }
                            // `strchr(text, ':') + 1`: whoever works with addresses like that may find more there than the type of `text` says
                            Kind::Address if self.function.is_ours && !self.program.numbers_stay_numbers => loaded(all | if known.gives_kept { SHARED } else { 0 }),
                            _ => given,
                        }, if writes_nothing { 0 } else { given & !FAR })
                    }
                    None => {
                        waits = true;
                        (all & !NUMBER, all | SHARED | LOADED, all | SHARED | LOADED)
                    }
                },
            },
        };
        // An input that can't have a function in it is no danger where it's only handed on. But it is if somebody here has made an address of it
        let made = each.iter().chain(&insides).filter(|one| one.0 & MADE != 0 && one.0 & BY_OURS != 0).fold(made_there, |all, one| all | one.0);
        let calls = calls & (self.code | made) | runs;
        let mut calls = calls & !(TABLE | STEADY | AROUND) | to_ours | if calls & STEADY != 0 && calls & BY_OURS != 0 { SHARED } else { 0 };
        calls &= !(NOWHERE | FIXED);
        if calls & !BY_OURS == 0 {
            calls = 0;
        }
        runs &= calls;
        if (self.now.calls | calls, self.now.runs | runs, self.now.hands | hands) != (self.now.calls, self.now.runs, self.now.hands) {
            (self.now.calls, self.now.runs, self.now.hands) = (self.now.calls | calls, self.now.runs | runs, self.now.hands | hands);
            self.has_changed = true;
        }
        let (mut anywhere, mut lent, mut written): (Leads, Leads, Leads) = (vec![], vec![], vec![]);
        let mut seen = target;
        let (mut its_lends, mut its_into) = (Reach::default(), Reach::default());
        let (mut gone, mut fresh): (Leads, Leads) = (vec![], vec![]);
        for (at, (one, inside)) in std::iter::zip(&each, &insides).enumerate().filter(|one| one.1.0.0 != 0 || !one.1.0.1.is_empty()) {
            for (is_behind, (rooms, reach)) in [false, true].into_iter().zip(self.both_ways(one, inside)) {
                join(&mut anywhere, &rooms);
                let is_in = |some: Reach| input(at) & if is_behind { some.behind } else { some.itself } != 0;
                if is_in(into) && !matches!(args[at].1, Kind::Num(..64) | Kind::Float(_)) {
                    let there = match is_behind {
                        false => one.0,
                        true if is_quiet => loaded(self.addresses(one)),
                        true => loaded(one.0 | inside.0),
                    };
                    target |= there;
                    // The number of a thread is no address where others look
                    seen |= if matches!(args[at].1, Kind::Num(_)) && makes & input(at) == 0 { there & !NUMBER } else { there };
                }
                if is_in(lets_out) {
                    join(&mut gone, &rooms);
                    self.lets_out(reach);
                    self.shares(shares && reach != Reach::default());
                }
                if is_in(news) {
                    join(&mut fresh, &rooms);
                    self.is_new_at(reach);
                }
                for (below, found, own) in [(lends, &mut lent, &mut its_lends), (into, &mut written, &mut its_into)] {
                    if input(at) & if is_behind { below.behind } else { below.itself } != 0 {
                        join(found, &rooms);
                        *own = own.and(reach);
                    }
                }
            }
        }
        let its = if shares { 3 } else { 2 };
        self.let_out(&gone, its);

        // One of the functions that are mentioned may do that. And if it's an input, whoever calls this one looks
        waits |= runs_others && self.others.waits;
        crashes_later |= waits || runs_others && self.others.crashes_later;
        if waits {
            self.wait();
        }
        self.left(leaves & !(NOWHERE | FIXED), &gone, true);
        // It may have written something to where the inputs lead, and left the address of something new there, which may also be what comes back
        let how = if target & ANYBODY != 0 { self.shared(seen) } else { its };
        target |= by_others;
        self.sent_as(how, target, ANY_SIZE, writes & !(NOWHERE | FIXED), &lent, &lent, its_lends);
        let how = if gives & KEPT != 0 { how.max(its) } else if target & ANYBODY != 0 { how } else { (target & !OTHERS != 0) as u8 };
        let new = self.new_in(fresh.iter().map(|one| one.0).chain(to.filter(|_| gives_new))).map(|one| (one, None));
        self.let_out(&new.into_iter().collect(), if writes & KEPT != 0 { how.max(its) } else { how });
        let (its_writes, writes, gives) = (writes, far(writes & !KEPT), far(gives & !KEPT));
        // Null somewhere in there doesn't make a null of each address, and only an address can be one
        let (writes, gives) = (writes & !(NOWHERE | FIXED), if *kind == Kind::Address { gives } else { gives & !(NOWHERE | FIXED) });
        let group = self.bring_together(&lent).map(|one| (one, None));
        anywhere.retain(|one| group.is_none() || self.group_of(one.0) != group.map(|one| one.0));
        if let Some(group) = group {
            anywhere.iter().chain([&group]).for_each(|room| self.put(&vec![*room], ANY_SIZE, 0, &vec![group]));
        }
        // It may also have made something new and left its address there, twice even, as `channel` does. And something new may lead to more that's new
        fresh.extend(new);
        self.put(&fresh, ANY_SIZE, 0, &new.into_iter().collect());
        self.put(&written, ANY_SIZE, writes, &vec![]);
        anywhere.extend(group);
        if all & !TABLE != 0 {
            self.write(its_writes, its_lends, its_into); // it may have written that behind one of this function's own inputs
        }
        if let Some(to) = to {
            anywhere.extend(new);
            self.set(to, if *kind == Kind::Address { gives } else { self.read_as(kind, gives) }, anywhere);
        }
        crashes_later
    }
}

fn add_to(all: &mut (From, Leads), from: From, leads: &Leads) -> bool {
    let is_new = all.0 | from != all.0;
    all.0 |= from;
    join(&mut all.1, leads) || is_new
}

/// True if there was something new.
fn join(all: &mut Leads, more: &Leads) -> bool {
    let mut is_new = false;
    for one in more {
        if all.contains(one) || all.contains(&(one.0, None)) {
            continue;
        }
        if one.1.is_none() {
            all.retain(|old| old.0 != one.0);
        }
        all.push(*one);
        is_new = true;
    }
    if all.len() > 24 {
        // too many places: then it's anywhere in each room
        all.iter_mut().for_each(|one| one.1 = None);
        all.sort_unstable();
        all.dedup();
    }
    is_new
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
