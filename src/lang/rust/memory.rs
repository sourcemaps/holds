//! What the project brings along for others to call, with nothing in the text that shows it: an allocator (`#[global_allocator]`), a function with the name of
//! one of the system's (`#[no_mangle] extern "C" fn write`), or what it wants to have done at the end (`atexit`, and the `Drop` of a `thread_local`). A `String`
//! that goes out of reach runs such a one. What `library::does` says about memory stays true, whoever does it. What else it does isn't known from there.

use super::library::{self, Ways};
use crate::core::form::{Block, Compare, End, Function, Is, Jump, Kind, Place, Step, SymId, Text, Unit, Val, What, Who};
use crate::core::needs::{self, vals_at_end, vals_of};
use crate::core::program::{Fun, Program, names_in};
use crate::core::words::Needs;
use crate::lang::{Does, Look, Outside};
use rustc_hash::{FxHashMap, FxHashSet};
use std::collections::BTreeSet;
use std::sync::Arc;

/// The names of our functions that may do what one of the project's own does. Behind it stands instead of whom that one is there, and a number.
const OWN: &str = "holds::own ";
/// With the same behind it: a function that calls the project's own one, for `tell` to find out what that needs. Nobody calls it.
const ASKED: &str = "holds::asked ";
/// With the same behind it: what `tell` has found out.
const TOLD: &str = "holds::told ";
/// Asks for room that nobody uses. There may be none.
const MAYBE: &str = "holds::maybe";

/// Whoever calls the first ones hands over functions for whoever calls the last one.
const HANDED: [(&[&str], &str); 3] = [(&["atexit", "on_exit"], "exit"), (&["at_quick_exit"], "quick_exit"), (&["pthread_atfork"], "fork")];

/// Crates that do nothing else, only faster. Nobody can look into their C code.
const PLAIN: [&str; 4] = ["mimalloc", "tikv_jemallocator", "jemallocator", "snmalloc_rs"];

/// What this name of the compiler's is for: 1 gets memory, 2 the same with zeros, 4 makes it bigger or smaller, 8 gives it back.
fn kind(name: &str) -> u8 {
    match library::does(name) {
        Some(Does::Room { is_zero, .. }) => 1 + is_zero as u8,
        Some(Does::Resizes { .. }) => 4,
        Some(Does::Frees(_)) => 8,
        _ => 0,
    }
}

/// Whether somebody who calls `name` gets to the project's own `instead`: a name in C, or a number as in `kind`.
fn gets_to(name: &str, instead: &str) -> bool {
    let kinds = match instead {
        "malloc" => 1,
        "calloc" => 2,
        "posix_memalign" | "aligned_alloc" => 1 | 2 | 4,
        "realloc" => 4,
        "free" => 4 | 8,
        _ => instead.parse().unwrap_or(0),
    };
    name == instead || kinds > 0 && kind(name) & kinds > 0 || instead == "exit" && name.contains("4exit") && library::path_of(name) == "std::process::exit"
}

/// What runs at the end, or when the program splits in two. For each name of the system that leads there: the functions, and whether there are more that
/// nobody knows.
fn handed_over(unit: &Unit) -> Vec<(&'static str, Vec<SymId>, bool)> {
    let mut found = vec![];
    // The compiler only writes such a one if there's something to drop
    let is_dropping = |name: &str| name.contains("thread_local") && name.contains("destroy") && library::path_of(name).starts_with("std::sys::thread_local::");
    let locals: Vec<SymId> = unit.functions.iter().map(|one| one.symbol).filter(|one| is_dropping(unit.name(*one))).collect();
    if !locals.is_empty() {
        found.push(("exit", locals, false));
    }
    let asks: Vec<Option<&str>> = unit.symbols.iter().map(|one| HANDED.iter().find(|(names, _)| names.contains(&&*one.name)).map(|one| one.1)).collect();
    if asks.iter().all(Option::is_none) {
        return found;
    }
    for step in unit.functions.iter().flat_map(|one| &one.blocks).flat_map(|one| &one.steps) {
        if let What::Call { who: Who::Known(name), args, .. } = &step.what && let Some(instead) = asks[*name as usize] {
            // `on_exit` hands over some data as well
            let args = args.iter().map(|one| &one.0).take(if &**unit.name(*name) == "on_exit" { 1 } else { usize::MAX }).filter(|one| !matches!(one, Val::Num(0, _)));
            let known: Vec<Option<SymId>> = args.map(|one| if let Val::Sym(name, 0) = one { Some(*name) } else { None }).collect();
            found.push((instead, known.iter().flatten().copied().collect(), known.contains(&None)));
        }
    }
    found
}

pub fn is_own(name: &str) -> bool {
    name.starts_with(OWN)
}

/// Whoever may get to one of the project's own functions through the library calls it. `foreign`: what its libraries in C define. `more`: names of ours from
/// other pieces, as they come out of here.
pub fn hand_on(units: &mut [Arc<Unit>], ways: &Ways, foreign: &FxHashSet<Text>, more: Vec<Text>) {
    let mut own = more;
    for (number, unit) in units.iter_mut().enumerate() {
        if unit.functions.iter().any(|one| is_own(unit.name(one.symbol))) {
            continue; // it has been here before, with others
        }
        for at in 0..unit.functions.len() {
            let symbol = &unit.symbols[unit.functions[at].symbol as usize];
            let instead = match kind(&symbol.name) {
                0 if !symbol.is_private && ways.system.contains(&symbol.name) => symbol.name.to_string(),
                0 => continue,
                kind => kind.to_string(),
            };
            let (behind, unit) = (format!("{instead} {}.{number}", own.len()), Arc::make_mut(unit));
            let called = called_by(unit, at);
            own.push(add(unit, unit.functions[at].place, &behind, called, false));
        }
        for (instead, called, has_more) in handed_over(unit) {
            let behind = format!("{instead} {}.{number}", own.len());
            own.push(add(Arc::make_mut(unit), NOWHERE, &behind, called, has_more));
        }
    }
    // Nobody can look into C, so these are open
    if let Some(unit) = units.first_mut() && !own.iter().any(|one| one.ends_with(" C")) {
        for one in foreign.iter().filter(|one| ways.system.contains(*one)) {
            let unit = Arc::make_mut(unit);
            let name = unit.symbol(one);
            own.push(add(unit, NOWHERE, &format!("{one} C"), vec![name], false));
        }
    }
    if own.is_empty() {
        return;
    }
    let mut uses: FxHashMap<Text, Vec<usize>> = FxHashMap::default();
    let instead = |one: &Text| one[OWN.len()..].split(' ').next().unwrap_or("").to_string();
    for (at, one) in own.iter().enumerate() {
        let instead = instead(one);
        if instead == "exit" || instead == "quick_exit" {
            continue; // nobody in the library ends the program for somebody else, except for `std::process::exit`
        }
        ways.leading_to(|name| gets_to(name, &instead)).into_iter().for_each(|name| uses.entry(name).or_default().push(at));
    }
    // How a thread begins only counts as `threads`, but the project's own ones do run there
    let is_asking = |one: &str| one.contains("env") && ["std::env::_var_os", "std::sys::env::", "std::sys::pal::unix::os::getenv"].iter().any(|what| library::path_of(one).starts_with(what));
    let asked: BTreeSet<usize> = uses.iter().filter(|one| is_asking(one.0)).flat_map(|one| one.1.iter().copied()).collect();
    uses.insert(library::QUIET.into(), asked.into_iter().collect());
    for unit in units {
        let of = |name: &Text| {
            // Who says the name itself gets to the body without us
            let mut all: BTreeSet<usize> = uses.get(name).into_iter().flatten().copied().filter(|at| **name != *instead(&own[*at]) || **name == *"fork").collect();
            all.extend((0..own.len()).filter(|at| (kind(name) > 0 || own[*at].contains("exit ") || own[*at].contains(" fork ")) && gets_to(name, &instead(&own[*at]))));
            all
        };
        let direct: Vec<BTreeSet<usize>> = unit.symbols.iter().map(|one| of(&one.name)).collect();
        // A table of functions has the one in it that drops something
        let mut inside = direct.clone();
        for _ in 0..3 {
            for (at, one) in unit.symbols.iter().enumerate() {
                if let Is::Global(global) = one.is {
                    let mut all = std::mem::take(&mut inside[at]);
                    unit.globals[global as usize].parts.iter().for_each(|one| names_in(&one.1, &mut |name| all.extend(&inside[name as usize])));
                    inside[at] = all;
                }
            }
        }
        let mut wanted = vec![];
        for (number, one) in unit.functions.iter().enumerate() {
            let name = unit.name(one.symbol);
            if [OWN, ASKED].iter().any(|one| name.starts_with(one)) || kind(name) > 0 {
                continue;
            }
            let mut seen = BTreeSet::new();
            for (at, block) in one.blocks.iter().enumerate() {
                for step in 0..=block.steps.len() {
                    let mut found = BTreeSet::new();
                    let mut see = |val: &Val| names_in(val, &mut |name| found.extend(&inside[name as usize]));
                    match block.steps.get(step) {
                        Some(said) => vals_of(&said.what, &mut see),
                        None => vals_at_end(&block.end, &mut see),
                    }
                    if let Some(Step { what: What::Call { who: Who::Known(name), .. }, .. }) = block.steps.get(step) {
                        found.extend(&direct[*name as usize]);
                    }
                    let new: Vec<usize> = found.into_iter().filter(|one| seen.insert(*one)).collect();
                    if !new.is_empty() {
                        wanted.push((number, at, step, new));
                    }
                }
            }
        }
        if wanted.is_empty() {
            continue;
        }
        let unit = Arc::make_mut(unit);
        for (number, at, step, all) in wanted.into_iter().rev() {
            let calls: Vec<SymId> = all.into_iter().map(|one| unit.symbol(&own[one])).collect();
            let one = &mut unit.functions[number];
            let place = one.blocks[at].steps.get(step).map_or(one.place, |one| one.place);
            one.blocks[at].steps.splice(step..step, calls.into_iter().map(|name| call(place, name)));
        }
    }
}

/// `look.outside` gets what the project's own ones need. One may get to another, so that goes on until nothing new comes.
pub fn tell(look: &mut Look) {
    let mut asked = vec![];
    for (at, unit) in look.units.iter().enumerate() {
        asked.extend((0..).zip(&unit.functions).filter_map(|(fun, one)| Some((Fun(at as u32, fun), Text::from(format!("{TOLD}{}", unit.name(one.symbol).strip_prefix(ASKED)?))))));
    }
    let funs: Vec<Fun> = asked.iter().map(|one| one.0).collect();
    let mut known = vec![(Needs::NOTHING, None); asked.len()];
    while !asked.is_empty() {
        let table = Arc::make_mut(&mut look.outside);
        table.insert(MAYBE.into(), Outside { does: Does::Room { size: 0, is_zero: false, may_fail: true }, ..Outside::default() });
        for ((_, name), (needs, open)) in asked.iter().zip(&known) {
            table.insert(name.clone(), Outside { needs: *needs, open: open.clone(), does: Does::Ends, ..Outside::default() });
        }
        let found = needs::find(&Program::new(look), &funs, &[]).whole;
        let new = funs.iter().map(|one| found.get(one).map_or((Needs::NOTHING, None), |one| (one.needs, one.open.clone()))).collect();
        if new == known {
            break;
        }
        known = new;
    }
}

fn call(place: Place, name: SymId) -> Step {
    Step { place, what: What::Call { to: None, kind: Kind::Nothing, who: Who::Known(name), args: vec![], if_crash: None } }
}

/// Whom to ask about this function. What the compiler writes for an allocator only hands on, and the core takes its name for what's known about it.
fn called_by(unit: &Unit, at: usize) -> Vec<SymId> {
    let itself = unit.functions[at].symbol;
    if kind(unit.name(itself)) == 0 {
        return vec![itself];
    }
    let called = unit.functions[at].blocks.iter().flat_map(|one| &one.steps).filter_map(|one| if let What::Call { who: Who::Known(name), .. } = one.what { Some(name) } else { None });
    called.filter(|one| !PLAIN.contains(&library::path_of(unit.name(*one)).split("::").next().unwrap_or(""))).collect()
}

const NOWHERE: Place = Place { file: 0, line: 0 };

/// A function that may do what the project's own one does, or not: nobody knows whether it gets that far. Its name comes back.
fn add(unit: &mut Unit, place: Place, behind: &str, called: Vec<SymId>, has_more: bool) -> Text {
    let (name, told) = (Text::from(format!("{OWN}{behind}")), unit.symbol(&format!("{TOLD}{behind}")));
    let to = |to| Jump { to, with: vec![] };
    // A proof looks at both ways, but an example always gets its room, so what's certain without us stays certain
    let asks_for_room = What::Call { to: Some(0), kind: Kind::Address, who: Who::Known(unit.symbol(MAYBE)), args: vec![(Val::Num(1, 64), Kind::Num(64))], if_crash: None };
    let is_null = What::Compare { to: 1, op: Compare::Equal, bits: 64, a: Val::Reg(0), b: Val::Num(0, 64) };
    let first = [asks_for_room, is_null].map(|what| Step { place, what }).into();
    let either = End::If { when: Val::Reg(1), yes: to(1), no: to(2) };
    let block = |steps, end| Block { params: vec![], steps, end };
    let more = What::Unknown { to: None, kind: Kind::Nothing, why: "runs a function that was handed over for that, and nobody can see which one".into(), is_harmless: false };
    let asks = called.into_iter().map(|one| call(place, one)).chain(has_more.then_some(Step { place, what: more }));
    let asks = vec![block(asks.collect(), End::Give(None))];
    let does = vec![block(first, either), block(vec![call(place, told)], End::Never), block(vec![], End::Give(None))];
    for (name, registers, blocks) in [(format!("{ASKED}{behind}"), 0, asks), (name.to_string(), 2, does)] {
        let symbol = unit.symbol(&name);
        unit.add_function(Function { symbol, place, is_ours: false, params: vec![], inputs: Ok(vec![]), answer: None, registers, blocks: blocks.into() });
    }
    name
}
