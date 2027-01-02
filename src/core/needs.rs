//! What does each function need from outside, itself and through others?
//!
//! Whoever mentions a function has its needs: whether it calls it, stores it or hands it on, somebody may call it. So a call through a pointer
//! needs nothing more, as long as the pointer comes from a place that this function or one below it has mentioned. If it came in from outside,
//! nobody here knows what it does, and the function is open. `follow.rs` finds that out, one function after the other, from below.
//!
//! **Two ways.** For a function of the library, there may be the table's words and its own code (`Look::own`). Both are true, so a function of the project is only open if both ways say so. The first way goes by the
//! words. Whoever is open by that is looked at once more by the code. On that second way, the words still count wherever the code says less: for a function that's open by its code and not by words, and for
//! everybody whom somebody without a body calls. He hands on all that he has, and nobody can follow code with that. And library functions that call what they're handed are a part of whoever calls them there
//! (`within.rs`).

use super::check::{BROKE_DOWN, on_all_threads};
use super::circles;
use super::between::{Old, Store};
use super::effects::{Effects, Known};
use super::follow::{Follow, Verdict};
use super::gate::{Asks, Gate, Ids};
use super::form::{End, Reg, SymId, Text, Thrown, Unit, Val, What, Who};
use super::program::{Fun, Glob, Program, Target, function, global, names_in};
use super::rooms::{Constants, Table};
use super::within;
use super::words::Needs;
use super::work::{TOO_MUCH, caught};
use crate::times::{Part, Timed};
use crate::alone;
use super::look::{Does, UNASKED};
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};

/// What's known about a function with all that it calls.
#[derive(Clone, Default, Debug)]
pub struct Whole {
    pub needs: Needs,
    pub open: Option<Text>,
    /// From `Unit::assumed`, sorted.
    pub assumes: Vec<Text>,
}

pub struct Found {
    pub whole: FxHashMap<Fun, Whole>,
    nodes: FxHashMap<Target, Node>,
    pub hidden: Hidden,
}

/// What a list says about functions with a body, and nobody has found in there.
#[derive(Clone, Default)]
pub struct Hidden {
    pub of: FxHashMap<Fun, Needs>,
    /// For every listed one that somebody has searched in, by its name: a proof that fetches the same body gives it another number (`Program::hidden_by`).
    pub named: FxHashMap<Text, Needs>,
}

/// With more functions than that which are open by words, there's no second way, and what the first one says counts. The second one takes as much memory again as the first one. In a project that large, both don't fit
/// into the 7.2 GB that there are on a machine with 16: then the process gets stopped and begins again, and nobody gets any answer. It's a count and not the memory that's left, so that each time the answer is the same.
pub const MOST_OPEN: usize = 1500;

/// What came out of the first way, for the second one.
struct Words<'a> {
    nodes: &'a FxHashMap<Target, Node>,
    /// Only of those that aren't open for everybody.
    known: &'a Known,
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
}

/// The same as `find`, for everybody outside of here. If that has broken down before, or takes too much memory, nobody knows anything, and this is why. `mark`: a number that's the same each
/// time that this process begins again with the same project.
pub fn search(mark: u64, program: &Program, asked: &[Fun], more: &[Fun], store: Option<&Store>) -> Result<Found, &'static str> {
    let before = alone::before();
    if before.greedy.contains(&mark) {
        return Err(TOO_MUCH);
    }
    if before.guilty.contains(&mark) {
        return Err(BROKE_DOWN);
    }
    caught(|| alone::searching(mark, || find(program, asked, more, store))).ok_or(BROKE_DOWN)
}

/// For the functions in `asked` and everything below them. `more` only get looked at as well. `store`: what earlier runs have found out, if that's kept.
fn find(program: &Program, asked: &[Fun], more: &[Fun], store: Option<&Store>) -> Found {
    if std::env::var_os("HOLDS_STACK").is_some() {
        // FOR MEASURING ONLY
        unsafe extern "C" {
            safe fn signal(which: i32, to: usize) -> usize;
        }
        extern "C" fn show(_: i32) {
            eprintln!("STACK\n{}\nEND", std::backtrace::Backtrace::force_capture());
        }
        signal(27, show as extern "C" fn(i32) as usize);
    }
    let Some(store) = store else { return both_ways(program, asked, more, None) };
    // If this breaks down over something that was kept, or that turns out to be wrong, nothing of it counts
    let found = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| both_ways(program, asked, more, Some(store))));
    if store.was_wrong(found.is_err()) {
        return both_ways(program, asked, more, None);
    }
    { let _timed = Timed::new(|| "writes what the search has found out".into()); store.write(); }
    found.unwrap_or_else(|_| unreachable!("then it was wrong"))
}

fn both_ways(program: &Program, asked: &[Fun], more: &[Fun], store: Option<&Store>) -> Found {
    let Some(all) = program.with_own() else { return one_way(program, &Arc::new(Ids::new(program)), asked, more, None, store).0 };
    let ids = { let _timed = Timed::new(|| "names for all functions".into()); Arc::new(Ids::new(&all)) };
    let (units, first) = (all.units(), program.units().len() as u32);
    // Somebody without a body may call each of them. Where the table has words, those count then, and all others have to be known by the first way
    let own = (first..).zip(&units[first as usize..]).flat_map(|(at, unit)| (0..unit.functions.len() as u32).map(move |one| Fun(at, one)));
    let more: Vec<Fun> = more.iter().copied().chain(own.filter(|one| !all.is_told(*one))).collect();
    let (mut found, known) = one_way(&all, &ids, asked, &more, None, store);
    let open: Vec<Fun> = asked.iter().copied().filter(|one| found.whole[one].open.is_some()).collect();
    if open.len() > MOST_OPEN && std::env::var_os("HOLDS_TIMES").is_some() {
        eprintln!("no second way: {} functions are open by words, {} aren't; {}", open.len(), asked.len() - open.len(), super::counts::memory_now());
    }
    if !open.is_empty() && open.len() <= MOST_OPEN {
        let mut all = all.clone();
        let (began, shows) = (std::time::Instant::now(), std::env::var_os("HOLDS_TIMES").is_some());
        if shows {
            eprintln!("before the second way: {}", super::counts::memory_now());
        }
        within::put_in(&mut all, &open, &within::MOST, within::MOST_IN_ALL);
        if shows {
            eprintln!("with the library in it: {}", super::counts::memory_now());
            eprintln!("{:7.1} ms to put the library into {} functions that are open by words, {} by code", began.elapsed().as_secs_f64() * 1e3, open.len(), asked.len() - open.len());
        }
        let (by_code, _) = one_way(&all, &ids, &open, &[], Some(&Words { nodes: &found.nodes, known: &known }), store);
        if shows {
            eprintln!("{:7.1} ms until the second way was over; {}", began.elapsed().as_secs_f64() * 1e3, super::counts::memory_now());
        }
        found.whole.extend(by_code.whole.into_iter().filter(|one| one.1.open.is_none()));
    }
    // Nobody outside of here knows the units with the library's code
    let is_there = |one: &Target| match one {
        Target::Fun(Fun(unit, _)) | Target::Glob(Glob(unit, _)) => *unit < first,
        Target::Outside => true,
    };
    found.nodes.retain(|one, _| is_there(one));
    for node in found.nodes.values_mut() {
        node.calls.retain(is_there);
        node.mentions.retain(is_there);
    }
    found
}

/// `words`: what came out of the first way, if this is the second one.
fn one_way(program: &Program, ids: &Arc<Ids>, asked: &[Fun], more: &[Fun], words: Option<&Words>, store: Option<&Store>) -> (Found, Known) {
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
            Target::Fun(fun) => of_function(program, &units, fun, words.is_none()),
            Target::Glob(glob) => of_global(program, &units, glob, words.is_none()),
            Target::Outside => continue,
        };
        todo.extend(node.calls.iter().chain(&node.mentions).copied());
        nodes.insert(one, node);
        order.push(one);
    }
    let order = from_below(&nodes, &order);
    let (known, by_words) = find_open(program, ids, &units, &order, &mut nodes, words, store);
    let mut above: FxHashMap<Target, Vec<Target>> = FxHashMap::default();
    for (one, node) in &nodes {
        for below in node.calls.iter().chain(&node.mentions) {
            above.entry(*below).or_default().push(*one);
        }
    }
    grow(&mut nodes, &above, order.clone());
    let hidden = if program.has_list() { see_list(program, &mut nodes, &above) } else { Hidden::default() };
    let assumed = units.iter().enumerate().flat_map(|one| one.1.assumed.iter().map(move |each| (one.0 as u32, each)));
    let mut assumed: Vec<(Target, Text)> = assumed.map(|(unit, (name, text))| (program.target(unit, *name), text.clone())).collect();
    // Nobody has looked below these once more
    for fun in &by_words {
        let mut all: Vec<Text> = words.and_then(|words| words.nodes.get(&Target::Fun(*fun))).map_or(vec![], |one| one.whole.assumes.clone());
        all.sort();
        all.dedup();
        assumed.extend(all.into_iter().map(|one| (Target::Fun(*fun), one)));
    }
    for (begin, text) in &assumed {
        let (mut todo, mut seen) = (vec![*begin], FxHashSet::default());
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
        if one.needs.meets(Needs::OPENS) && (!own.has(Needs::OPEN) || own.meets(Needs::OPENS)) {
            one.needs = one.needs.without(Needs::OPEN);
        }
        whole.insert(fun, one);
    }
    super::counts::answers(program, &units, &whole);
    (Found { whole, nodes, hidden }, known)
}

/// Everybody has the needs of those below. Needs only ever grow, so going around until nothing changes ends. From below, most of them only take one look.
fn grow(nodes: &mut FxHashMap<Target, Node>, above: &FxHashMap<Target, Vec<Target>>, mut todo: Vec<Target>) {
    let mut waiting: FxHashSet<Target> = todo.iter().copied().collect();
    while let Some(one) = todo.pop() {
        waiting.remove(&one);
        let node = &nodes[&one];
        let mut needs = node.whole.needs;
        for below in node.calls.iter().chain(&node.mentions).filter_map(|below| nodes.get(below)) {
            needs |= below.whole.needs;
        }
        let node = nodes.get_mut(&one).unwrap();
        if node.whole.needs != needs {
            node.whole.needs = needs;
            todo.extend(above.get(&one).into_iter().flatten().filter(|above| waiting.insert(**above)));
        }
    }
}

/// What a list says about functions of the library counts beside what's been found in their bodies. It gives what nobody has found there: a proof can look into the body and see nothing of that,
/// so it has to hear about it (`Program::hidden`).
fn see_list(program: &Program, nodes: &mut FxHashMap<Target, Node>, above: &FxHashMap<Target, Vec<Target>>) -> Hidden {
    let (mut hidden, mut changed) = (Hidden::default(), vec![]);
    for (one, node) in nodes.iter_mut() {
        let Some((fun, says)) = Fun::of(*one).map(|fun| (fun, program.list_says(fun))).filter(|one| one.1 != Needs::NOTHING) else { continue };
        let more = says.without(node.whole.needs);
        if more != Needs::NOTHING {
            hidden.of.insert(fun, more);
        }
        if let Some((name, says)) = program.list_names(fun) {
            *hidden.named.entry(name).or_default() |= says.without(node.whole.needs);
        }
        node.whole.needs |= says;
        changed.extend(above.get(one).into_iter().flatten());
    }
    grow(nodes, above, changed);
    hidden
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

fn of_global(program: &Program, units: &[Arc<Unit>], one: Glob, by_words: bool) -> Node {
    let mut node = Node::default();
    if program.is_outer(one) {
        let name = units[one.0 as usize].name(global(&units[one.0 as usize], one).symbol);
        match program.outside(name) {
            Some(known) => (node.whole.needs, node.whole.open) = (known.needs, known.open.clone()),
            None if program.is_unasked(name) => node.whole.open = Some(why_unasked(program, name)),
            None => {}
        }
    }
    for (_, val, _) in &global(&units[one.0 as usize], one).parts {
        names_in(val, &mut |name| match program.target(one.0, name) {
            Target::Outside => see_outside(program, units[one.0 as usize].name(name), &mut node),
            Target::Fun(fun) if by_words && program.is_told(fun) => see_outside(program, units[one.0 as usize].name(name), &mut node),
            target @ (Target::Fun(_) | Target::Glob(_)) => node.mentions.push(target),
        });
    }
    node.own = node.whole.needs;
    node
}

/// The body that counts, or None if the language part knows better, or if there's no body. `by_words`: also if it only knows as much.
fn body(program: &Program, units: &[Arc<Unit>], unit: u32, name: SymId, by_words: bool) -> Option<Target> {
    match program.target(unit, name) {
        Target::Outside => None,
        Target::Glob(one) => Some(Target::Glob(one)),
        Target::Fun(one) => {
            let is_ours = function(&units[one.0 as usize], one).is_ours;
            (is_ours || program.outside(units[unit as usize].name(name)).is_none() && !(by_words && program.is_told(one))).then_some(Target::Fun(one))
        }
    }
}

fn why_unasked(program: &Program, name: &Text) -> Text {
    format!("works with `{}`, and {UNASKED}", program.shown(name)).into()
}

fn see_outside(program: &Program, name: &Text, node: &mut Node) {
    let whole = &mut node.whole;
    let Some(known) = program.outside(name).or_else(|| program.words(name)) else {
        let why = || if program.is_unasked(name) { why_unasked(program, name) } else { format!("calls `{}`, and nobody here can see what that does", program.shown(name)).into() };
        whole.open.get_or_insert_with(why);
        return;
    };
    if known.does == Does::Crashes {
        return; // what a crash does on its way isn't what the function does
    }
    whole.needs |= known.needs;
    if whole.open.is_none() {
        whole.open = known.open.clone();
    }
}

fn of_function(program: &Program, units: &[Arc<Unit>], one: Fun, by_words: bool) -> Node {
    let unit = &units[one.0 as usize];
    let function = function(unit, one);
    let mut node = Node::default();
    let mut mentioned: Vec<SymId> = vec![];
    for block in &function.blocks {
        for step in &block.steps {
            match &step.what {
                What::Call { who: Who::Known(name), .. } => match body(program, units, one.0, *name, by_words) {
                    Some(target) => node.calls.push(target),
                    None => see_outside(program, unit.name(*name), &mut node),
                },
                What::Unknown { why, is_harmless: false, .. } => {
                    node.whole.open.get_or_insert_with(|| why.clone());
                }
                What::Math { .. } | What::Compare { .. } | What::FloatMath { .. } | What::FloatCompare { .. } | What::Turn { .. } | What::Choose { .. } | What::Pick { .. } | What::Put { .. } | What::Room { .. } | What::Free { .. } | What::Move { .. } | What::Load { .. } | What::Store { .. } | What::Copy { .. } | What::Fill { .. } | What::Call { .. } | What::Unknown { .. } | What::Assume { .. } => {}
            }
            vals_of(&step.what, &mut |val| names_in(val, &mut |name| mentioned.push(name)));
        }
        vals_at_end(&block.end, &mut |val| names_in(val, &mut |name| mentioned.push(name)));
    }
    mentioned.sort_unstable();
    mentioned.dedup();
    for name in mentioned {
        match body(program, units, one.0, name, by_words) {
            Some(target) => node.mentions.push(target),
            None => see_outside(program, unit.name(name), &mut node),
        }
    }
    node.calls.sort_unstable();
    node.calls.dedup();
    node.own = node.whole.needs;
    node
}

/// Why a function is open that everybody else knows enough of.
const STRANGE: &str = "calls a function, and `holds` couldn't find out which one. That by itself is no fault in the code, and it may be a gap of this version";
const UNSAID: &str = "hands a function to something of the library, and nobody has said what becomes of it there";
const TABLE: &str = "hands something on that has functions of its own, and they get called there";
const MUCH: &str = "does more with functions in values than `holds` can follow. That's a gap of this version, and by itself no fault in the code";
const HANDED: &str = "calls something that it's handed";

/// Some functions that lead to each other, or a single one.
struct Circle {
    /// By their places in the order: functions, and globals between them.
    nodes: Vec<usize>,
    members: Vec<Fun>,
    /// It leads to itself.
    is_circle: bool,
    /// Who has to wait for this one, and how many it waits for itself.
    above: Vec<usize>,
    waits_for: AtomicUsize,
}

/// Which functions call something that nobody here knows? It also gives what each of them does that isn't open for everybody, and those for which the table's words have to do on the second way.
fn find_open(program: &Program, ids: &Arc<Ids>, units: &[Arc<Unit>], order: &[Target], nodes: &mut FxHashMap<Target, Node>, words: Option<&Words>, store: Option<&Store>) -> (Known, Vec<Fun>) {
    let constants: Constants = order.iter().filter_map(|one| match one {
        Target::Glob(one) if global(&units[one.0 as usize], *one).is_constant => Some((*one, Table::new(program, units, *one))),
        Target::Glob(_) | Target::Fun(_) | Target::Outside => None,
    }).collect();
    let places: FxHashMap<Target, usize> = order.iter().enumerate().map(|(at, one)| (*one, at)).collect();
    let next: Vec<Vec<usize>> = order.iter().map(|one| nodes[one].calls.iter().chain(&nodes[one].mentions).filter_map(|below| places.get(below).copied()).collect()).collect();
    // Whatever a circle leads to has a smaller number
    let numbers = circles::numbers(&next);
    let mut all: Vec<Circle> = (0..numbers.iter().max().map_or(0, |one| one + 1)).map(|_| Circle { nodes: vec![], members: vec![], is_circle: false, above: vec![], waits_for: AtomicUsize::new(0) }).collect();
    for (at, one) in order.iter().enumerate() {
        let number = numbers[at];
        all[number].nodes.push(at);
        if let Target::Fun(fun) = one {
            all[number].members.push(*fun);
        }
        for below in &next[at] {
            if numbers[*below] == number {
                all[number].is_circle = true;
            } else {
                all[numbers[*below]].above.push(number);
                *all[number].waits_for.get_mut() += 1;
            }
        }
    }
    // The order in a circle can matter for what comes out. So it may only depend on what's in there, and not on the numbers
    for (number, circle) in all.iter_mut().enumerate().filter(|one| one.1.nodes.len() > 1) {
        circle.nodes.sort_by_key(|at| ids.of(order[*at]));
        let (mut done, mut seen) = (vec![], FxHashSet::default());
        let mut todo: Vec<(usize, bool)> = circle.nodes.iter().rev().map(|at| (*at, false)).collect();
        while let Some((at, is_done)) = todo.pop() {
            if is_done {
                done.push(at);
            } else if seen.insert(at) {
                todo.push((at, true));
                let mut below: Vec<usize> = next[at].iter().copied().filter(|one| numbers[*one] == number).collect();
                below.sort_by_key(|at| std::cmp::Reverse(ids.of(order[*at])));
                todo.extend(below.into_iter().map(|one| (one, false)));
            }
        }
        done.reverse();
        circle.members = done.iter().filter_map(|at| Fun::of(order[*at])).collect();
        circle.nodes = done;
    }
    let known = Known::new(units, ids.clone(), store.is_some());
    super::counts::graph(program, units, order, |one| (nodes[&one].calls.clone(), nodes[&one].mentions.clone(), nodes[&one].whole.open.is_some()));
    let graph = Graph { next: &next, numbers: &numbers, order, is_open: order.iter().map(|one| nodes[one].whole.open.is_some()).collect(), opens: order.iter().map(|_| AtomicBool::new(false)).collect() };
    let (verdicts, by_words) = follow_all(program, ids, units, &constants, &known, &all, &graph, words, store);
    super::counts::end();
    // These do what they do by words, and that has been looked at already. So nothing below them counts here
    for &fun in &by_words {
        // What the table has words for needs what these say, and nobody has looked at it on the first way
        let told = program.is_told(fun).then(|| program.words(units[fun.0 as usize].name(function(&units[fun.0 as usize], fun).symbol))).flatten().map(|one| (one.needs, one.needs));
        let old = words.and_then(|words| words.nodes.get(&Target::Fun(fun))).map(|one| (one.whole.needs, one.own));
        let (needs, own) = told.or(old).unwrap_or_default();
        nodes.insert(Target::Fun(fun), Node { calls: vec![], mentions: vec![], whole: Whole { needs, ..Whole::default() }, own });
    }
    // Whoever leads to somebody open is open as well
    let explains = std::env::var_os("HOLDS_WHY").is_some();
    for circle in &all {
        let members = &circle.nodes;
        for fun in &circle.members {
            let verdict = verdicts.get(fun).copied().unwrap_or_default();
            let open = &mut nodes.get_mut(&Target::Fun(*fun)).unwrap().whole.open;
            if let Some(why) = why_open(verdict).filter(|_| open.is_none()) {
                *open = Some(why.into());
                if explains {
                    eprintln!("  open: {} {why}", program.shown(units[fun.0 as usize].name(function(&units[fun.0 as usize], *fun).symbol)));
                }
            }
        }
        loop {
            let mut is_new = false;
            for at in members {
                let node = &nodes[&order[*at]];
                if node.whole.open.is_none()
                    && let Some(why) = node.calls.iter().chain(&node.mentions).find_map(|below| nodes.get(below)?.whole.open.clone())
                {
                    nodes.get_mut(&order[*at]).unwrap().whole.open = Some(why);
                    is_new = true;
                }
            }
            if !is_new || members.len() == 1 {
                break;
            }
        }
    }
    // What it calls out of its inputs is only open for itself. Whoever calls it knows what they hand over, and that has been followed
    for (fun, _) in verdicts.iter().filter(|one| one.1.is_handed) {
        nodes.get_mut(&Target::Fun(*fun)).unwrap().whole.open.get_or_insert_with(|| HANDED.into());
    }
    for (fun, open) in by_words.iter().filter_map(|one| Some((*one, words?.nodes.get(&Target::Fun(*one))?.whole.open.clone()?))) {
        nodes.get_mut(&Target::Fun(fun)).unwrap().whole.open = Some(open);
    }
    (known, by_words)
}

/// Who leads to whom.
struct Graph<'a> {
    next: &'a [Vec<usize>],
    /// The circle of each one.
    numbers: &'a [usize],
    order: &'a [Target],
    /// Does it lead to somebody without a body that nobody knows?
    is_open: Vec<bool>,
    /// Is it open for everybody who leads to it? As soon as its circle is done.
    opens: Vec<AtomicBool>,
}

impl Graph<'_> {
    /// Is this one open, or somebody below its circle?
    fn is_bad(&self, at: usize) -> bool {
        self.is_open[at] || self.next[at].iter().any(|below| self.numbers[*below] != self.numbers[at] && self.opens[*below].load(Ordering::Relaxed))
    }

    /// Of a circle that's open, everything is open that isn't known by words. It gives those that are.
    fn open(&self, program: &Program, circle: &Circle, words: Option<&Words>, known: &Known) -> Vec<Fun> {
        let mut by_words = vec![];
        for at in &circle.nodes {
            let Target::Fun(fun) = self.order[*at] else { continue };
            if words.is_some() && program.is_told(fun) {
                known.set_told(fun);
            } else if !words.is_some_and(|words| known.set_as(fun, words.known)) {
                known.set_open(fun);
                self.opens[*at].store(true, Ordering::Relaxed);
                continue;
            }
            by_words.push(fun);
        }
        // A global is as open as what it leads to, and some of these lead to each other
        loop {
            let leads = |at: usize| self.next[at].iter().any(|below| self.opens[*below].load(Ordering::Relaxed));
            let new: Vec<usize> = circle.nodes.iter().copied().filter(|at| !matches!(self.order[*at], Target::Fun(_)) && !self.opens[*at].load(Ordering::Relaxed) && (self.is_open[*at] || leads(*at))).collect();
            if new.is_empty() {
                return by_words;
            }
            new.into_iter().for_each(|at| self.opens[at].store(true, Ordering::Relaxed));
        }
    }
}

/// Each circle as soon as everything that it leads to is known, several at the same time.
fn follow_all(program: &Program, ids: &Ids, units: &[Arc<Unit>], constants: &Constants, known: &Known, all: &[Circle], graph: &Graph, words: Option<&Words>, store: Option<&Store>) -> (FxHashMap<Fun, Verdict>, Vec<Fun>) {
    let Some(first) = all.iter().flat_map(|one| &one.members).next().copied() else { return (FxHashMap::default(), vec![]) };
    // Those that wait for nobody any more, and how many aren't done yet
    let ready: Vec<usize> = (0..all.len()).filter(|one| all[*one].waits_for.load(Ordering::Relaxed) == 0).rev().collect();
    let (todo, more) = (Mutex::new((ready, all.len())), Condvar::new());
    let found: Mutex<(FxHashMap<Fun, Verdict>, Vec<Fun>)> = Mutex::default();
    let is_timed = std::env::var_os("HOLDS_TIMES").is_some();
    let explains = std::env::var_os("HOLDS_WHY").is_some();
    let gate = Gate::new(program, units, constants, ids, words.is_some(), store);
    let old = store.map(Old::new);
    let run = || {
        let asks = Asks::new(&gate, known, words.map(|one| one.known));
        let mut follow = Follow::new(&asks, words.is_some(), first);
        let (mut mine, mut by_words) = (vec![], vec![]);
        let (mut own, mut count): (Vec<usize>, usize) = (vec![], 0);
        loop {
            let one = match own.pop() {
                Some(one) => one,
                None => {
                    let mut now = todo.lock().unwrap();
                    now.1 -= std::mem::take(&mut count);
                    if now.1 == 0 {
                        more.notify_all();
                        break;
                    }
                    match now.0.pop() {
                        Some(one) => one,
                        None => {
                            drop(more.wait(now).unwrap());
                            continue;
                        }
                    }
                }
            };
            let circle = &all[one];
            // If somebody in here or below is open for everybody, nobody has to look at what these do: all who might ask are open as well
            let mut is_open = circle.nodes.iter().any(|at| graph.is_bad(*at));
            let begun = mine.len();
            if !circle.members.is_empty() && !is_open {
                let began = is_timed.then(std::time::Instant::now);
                if is_timed && std::env::var_os("HOLDS_SIZES").is_some() {
                    let name = |one: &Fun| program.shown(units[one.0 as usize].name(function(&units[one.0 as usize], *one).symbol)).to_string();
                    eprintln!("BEGIN {} functions: {}", circle.members.len(), circle.members.iter().take(3).map(name).collect::<Vec<_>>().join(", "));
                }
                is_open = kept_or_solved(&mut follow, &asks, old.as_ref(), circle, &mut mine);
                if let Some(time) = began.map(|one| one.elapsed().as_millis()).filter(|time| *time >= 100) {
                    let name = |one: &Fun| program.shown(units[one.0 as usize].name(function(&units[one.0 as usize], *one).symbol)).to_string();
                    eprintln!("{time:8} ms for {} functions: {}", circle.members.len(), circle.members.iter().take(3).map(name).collect::<Vec<_>>().join(", "));
                }
            }
            count += 1;
            if is_open {
                let all = graph.open(program, circle, words, known);
                let new = mine.split_off(begun);
                if explains {
                    for fun in &all {
                        let why = new.iter().find(|one| one.0 == *fun).map_or("somebody below is open".into(), |one| format!("{:?}", one.1));
                        eprintln!("  by words: {}: {why}", program.shown(units[fun.0 as usize].name(function(&units[fun.0 as usize], *fun).symbol)));
                    }
                }
                mine.extend(new.into_iter().filter(|one| !all.contains(&one.0)));
                by_words.extend(all);
            }
            let mut free: Vec<usize> = circle.above.iter().copied().filter(|above| all[*above].waits_for.fetch_sub(1, Ordering::AcqRel) == 1).collect();
            // One for itself, and the others for whoever has nothing to do
            own.extend(free.pop());
            if !free.is_empty() {
                todo.lock().unwrap().0.append(&mut free);
                more.notify_all();
            }
        }
        let mut found = found.lock().unwrap();
        found.0.extend(mine);
        found.1.extend(by_words);
    };
    on_all_threads(&run);
    found.into_inner().unwrap()
}

/// So often, those of a circle get looked at again.
const MOST_ROUNDS: usize = 40;
/// See `Follow::goes_far`.
const MANY_ROUNDS: usize = 6;
/// So much work for all of a circle together before fewer things stay apart, and before it's too much. See `Sets::work`.
const MOST_WORK: [u64; 2] = [20_000_000, 200_000_000];

/// As `solve`, but if an earlier run has found it out and nothing of what it goes by has changed, that's it.
fn kept_or_solved(follow: &mut Follow, asks: &Asks, old: Option<&Old>, circle: &Circle, into: &mut Vec<(Fun, Verdict)>) -> bool {
    let Some(old) = old else { return solve(follow, circle, asks.known, into) };
    let before = { let _timed = Part::new("asks again what an earlier run has asked", 0); old.kept(asks, &circle.members, circle.is_circle) };
    if let Some(kept) = before.as_ref().filter(|one| !one.is_test()) {
        circle.members.iter().zip(&kept.results).for_each(|(one, (mark, text))| asks.known.set_kept(*one, *mark, text.clone()));
        into.extend(circle.members.iter().copied().zip(kept.verdicts.iter().map(|one| Verdict::of_bits(*one))));
        return kept.is_open;
    }
    asks.begin();
    let begun = into.len();
    let is_open = { let _timed = Part::new(if before.is_some() { "searches anew what still counts, as a test" } else { "searches" }, 0); solve(follow, circle, asks.known, into) };
    let _timed = Part::new("keeps what came out", 0);
    let verdicts: Vec<u8> = into[begun..].iter().map(|one| one.1.bits()).collect();
    old.keep(asks, &circle.members, circle.is_circle, is_open, &verdicts, before);
    is_open
}

/// It gives whether they're open for everybody. If not, it's `known` what they do.
fn solve(follow: &mut Follow, circle: &Circle, known: &Known, into: &mut Vec<(Fun, Verdict)>) -> bool {
    alone::goes_on();
    if let ([fun], false) = (&circle.members[..], circle.is_circle) {
        let (effects, verdict) = follow.follow(*fun);
        into.push((*fun, verdict));
        let is_open = why_open(verdict).is_some();
        if !is_open {
            known.set(*fun, Arc::new(effects));
        }
        return is_open;
    }
    follow.circle = circle.members.iter().map(|one| (*one, vec![])).collect();
    follow.spent = 0;
    let mut verdicts: Vec<Verdict> = vec![Verdict::default(); circle.members.len()];
    // What has come out for each one in the rounds before, once it takes that many, and which of those that count now came out last
    let mut before: FxHashMap<Fun, Vec<Arc<Effects>>> = FxHashMap::default();
    let mut last: FxHashMap<Fun, usize> = FxHashMap::default();
    'all: for round in 0.. {
        follow.goes_far = round >= MANY_ROUNDS;
        let mut is_new = false;
        // Those that get called come last
        for (fun, verdict) in circle.members.iter().zip(&mut verdicts).rev() {
            alone::goes_on();
            follow.is_coarse = follow.spent > MOST_WORK[0];
            let (effects, now) = follow.follow(*fun);
            *verdict = now;
            verdict.is_much |= follow.spent > MOST_WORK[1];
            // All of them lead to this one, so all of them are open
            if follow.rooms.is_done || verdict.is_much {
                break 'all;
            }
            let all = follow.circle.entry(*fun).or_default();
            if let Some(at) = all.iter().position(|one| **one == effects) {
                last.insert(*fun, at);
                continue;
            }
            is_new = true;
            // Two ways to say the same can follow each other forever, each of them out of the other one: a tree's child through this room or through that one. As soon as one comes back, whoever calls this
            // function gets any of those since then. What it does with one call more inside is in what comes out of following it with all of them. So it's settled once that's one of them
            let (new, old) = (Arc::new(effects), before.entry(*fun).or_default());
            if all.len() > 1 {
                all.push(new);
            } else if let Some(at) = old.iter().position(|one| *one == new) {
                *all = old.split_off(at);
            } else {
                if round + 1 >= MANY_ROUNDS {
                    old.push(new.clone());
                }
                *all = vec![new];
            }
        }
        if !is_new {
            break;
        }
        if round >= MOST_ROUNDS {
            verdicts.iter_mut().for_each(|one| one.is_much = true);
            break;
        }
    }
    let is_open = verdicts.iter().any(|one| why_open(*one).is_some());
    for (fun, mut all) in std::mem::take(&mut follow.circle).into_iter().filter(|_| !is_open) {
        let at = last.get(&fun).copied().unwrap_or(0);
        known.set(fun, if at < all.len() { all.swap_remove(at) } else { Arc::new(Effects::default()) });
    }
    follow.is_coarse = false;
    into.extend(circle.members.iter().copied().zip(verdicts));
    is_open
}

/// Why it's open for everybody, if it is.
fn why_open(verdict: Verdict) -> Option<&'static str> {
    if verdict.is_strange { Some(STRANGE) } else if verdict.is_unsaid { Some(UNSAID) } else if verdict.is_table { Some(TABLE) } else if verdict.is_much { Some(MUCH) } else { None }
}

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
        End::Crash(_, Thrown::This(val)) => see(val),
        End::Crash(_, Thrown::Caught | Thrown::Plain | Thrown::Nothing) | End::Never => {}
    }
}
