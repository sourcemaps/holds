//! What people see: every function with its lines and with what the compiler has made from it, and everything that would stay without an answer otherwise.

use super::super::{Fits, Limit, Listed, Look, Loose, On, Source, Trouble};
use super::library;
use super::read::{Function, Item, Read, bare};
use super::rounds::{Asked, By, Crate, NO_KIND, OF_TRAIT, Rounds};
use super::units::{Places, is_check, is_later, limit_later};
use crate::core::form::{Is, Text, Unit};
use rustc_hash::{FxHashMap, FxHashSet};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Puts everything about these crates into `look`. `debug`: the pieces of the debug build.
pub fn list(look: &mut Look, rounds: &Rounds<'_>, crates: &mut [Crate<'_>], debug: &[Arc<Unit>]) {
    let debug_places = Places::new(debug);
    crates.iter_mut().for_each(|one| functions(look, rounds, one, debug, &debug_places));
    let crates = &*crates;
    let mut words: FxHashMap<PathBuf, Vec<(String, u32)>> = FxHashMap::default();
    let mut files: BTreeMap<&Path, Vec<(&Crate<'_>, &Arc<Read>)>> = BTreeMap::new();
    for one in crates {
        for (file, name, line) in &one.words {
            words.entry(file.clone()).or_default().push((name.clone(), *line));
        }
        std::iter::zip(&one.files, &one.reads).for_each(|(path, read)| files.entry(path).or_default().push((one, read)));
        look.troubles.extend(one.troubles.iter().cloned());
        for said in one.made.as_ref().err().into_iter().flatten() {
            let name = if said.file.as_os_str().is_empty() { "Cargo.toml".into() } else { rounds.name(&said.file) };
            look.troubles.push(Trouble { file: name, line: said.line, what: said.what.clone(), is_note: false });
        }
    }
    // Compiled in one crate, and left out in another one
    let has_bodies: FxHashSet<(Text, u32, String)> = look.functions.iter().filter(|one| !one.bodies.is_empty()).map(|one| (one.file.clone(), one.first, one.name.clone())).collect();
    look.functions.retain(|one| one.is_value || !one.bodies.is_empty() || one.hidden.as_deref() == Some(NO_KIND) || !has_bodies.contains(&(one.file.clone(), one.first, one.name.clone())));
    look.loose.extend(rounds.elsewhere.iter().cloned());
    let macros: FxHashSet<&str> = files.values().flat_map(|all| &all[0].1.macros).map(|one| &*one.name).collect();
    let used: FxHashSet<&str> = crates.iter().flat_map(|one| one.reads.iter().flat_map(|read| read.uses_of_macros(&macros, &*one.is_set)).map(|one| one.name)).collect();
    for (path, all) in files {
        let ((first, read), said) = (all[0], words.remove(path).unwrap_or_default());
        // Would the compiler have said it if somebody here means one of them? Not if it has left that out. And cargo itself has compiled the crates that a
        // build script uses, so our marks aren't in there
        let is_marked = |one: &Crate<'_>| !one.call.is_linked || !crates.iter().any(|other| one.call.uses.contains(&other.call.stem));
        let is_asked = |at: usize, name: &str| {
            let mut all = all.iter().map(|one| one.0).filter(|one| one.is_built() && read.why_left_out(at, &*one.is_set).is_none()).peekable();
            let is_said = || said.iter().any(|one| one.0 == name && one.1 == read.code().token(at).line);
            all.peek().is_some() && (is_said() || !rounds.unmarked.contains(name) && all.any(is_marked))
        };
        let mut words = read.words(&rounds.limited, &said, is_asked);
        words.sort();
        let is_unused = |at: usize| all.iter().flat_map(|one| &one.0.unused).any(|one| one.0 == path && (one.1.0..one.1.1).contains(&at));
        let mut left_out = read.left_out(&*first.is_set);
        left_out.extend(why_not(rounds, first).filter(|_| !all.iter().any(|one| one.0.is_built())).map(|why| (1, u32::MAX, why)));
        source(look, rounds, read, words, left_out, |at| read.macro_at(at).is_some_and(|name| !used.contains(name)) || is_unused(at));
    }
}

/// If this crate doesn't compile. The error may stand in another file than the one that somebody has asked about.
fn why_not(rounds: &Rounds<'_>, one: &Crate<'_>) -> Option<Text> {
    let said = one.made.as_ref().err()?.first()?;
    let place = if said.file.as_os_str().is_empty() { String::new() } else { format!(" in line {} of `{}`", said.line, rounds.name(&said.file)) };
    Some(format!("its crate doesn't compile{place}: {}", said.what).into())
}

fn functions(look: &mut Look, rounds: &Rounds<'_>, one: &mut Crate<'_>, debug: &[Arc<Unit>], debug_places: &Places) {
    let why_not = why_not(rounds, one);
    let checks: FxHashMap<usize, Text> = one.units.iter().flat_map(|one| &one.symbols).filter(|one| one.name.contains(&rounds.letters) && one.is != Is::Elsewhere).filter_map(|symbol| {
        let path = library::path_of(&symbol.name);
        Some((path.rsplit("::").next()?.strip_prefix(&rounds.letters)?.parse().ok()?, symbol.name.clone()))
    }).collect();
    let name = |units: &[Arc<Unit>], at: (usize, usize)| units[at.0].name(units[at.0].functions[at.1].symbol).clone();
    let mut taken: FxHashSet<Text> = FxHashSet::default();
    let mut asked: FxHashMap<(usize, usize), Vec<&Asked>> = FxHashMap::default();
    one.asked.iter().for_each(|one| asked.entry((one.file, one.function)).or_default().push(one));
    for (file, read) in one.reads.iter().enumerate() {
        let path = &one.files[file];
        let is_near = (path.starts_with(&rounds.plan.base) || one.call.is_member) && !path.starts_with(&**rounds.kept);
        for (at, of) in read.functions.iter().enumerate().filter(|one| one.1.has_body) {
            let found = one.places.of(&one.units, &read.file, of);
            // A macro in front of it may have written it anew, and then it begins there
            let first = found.iter().map(|at| one.units[at.0].functions[at.1].place.line).min().map_or(of.first, |line| line.min(of.first));
            let bodies: Vec<Text> = found.iter().map(|at| name(&one.units, *at)).collect();
            let of_debug: Vec<Text> = debug_places.of(debug, &read.file, of).into_iter().map(|at| name(debug, at)).collect();
            taken.extend(bodies.iter().chain(&of_debug).cloned());
            let (mut limits, mut later) = (vec![], vec![]);
            for asked in asked.remove(&(file, at)).unwrap_or_default() {
                let fits = match &asked.by {
                    By::Refused => continue,
                    By::Nothing(why) => Fits::Unknown(why.clone()),
                    By::Ranges(all) => Fits::Ranges(all.clone()),
                    By::Check(number) => checks.get(number).map_or(Fits::Unknown("the compiler has made nothing from it".into()), |one| Fits::Asks(one.clone())),
                };
                let limit = |on, fits| Limit { line: asked.line.line, on, what: asked.line.what.clone(), fits };
                let is_known = |at: &(usize, usize)| matches!(&asked.by, By::Ranges(all) if limit_later(Arc::make_mut(&mut one.units[at.0]), at.1, &asked.line.value, all));
                if matches!(asked.line.on, On::Input(_)) && !std::iter::zip(&found, &bodies).filter(|one| is_later(one.1)).map(|one| one.0).all(is_known) {
                    later.push(limit(On::Input(0), Fits::Ranges(vec![]))); // what it gets first is no number
                }
                limits.push(limit(asked.line.on, fits));
            }
            // Nobody asks about what lies outside of the project, or about what a build script writes. So these only count if they say something, or if they
            // rely on what somebody says
            if !is_near && limits.is_empty() && of.uses.is_none() && !read.mentions_in(of, &rounds.limited) {
                continue;
            }
            let listed = Listed { gives_nothing: !of.gives && !of.is_async, file: read.file.clone(), name: of.name.clone(), first, last: of.last, uses: of.uses, limits, ..Listed::default() };
            let why = read.why_left_out(of.at(), &*one.is_set).or(why_not.clone());
            // Its values are those of the release build. If that doesn't have it, nobody knows them
            let only_debug = bodies.is_empty() && !of_debug.is_empty();
            let unknown = |one: Limit| Limit { fits: Fits::Unknown(why.clone().unwrap_or("only a debug build has it".into())), ..one };
            let of_values = if only_debug { listed.limits.iter().cloned().map(unknown).collect() } else { listed.limits.iter().filter(|one| matches!(one.on, On::Input(_))).cloned().collect() };
            if !of_debug.is_empty() {
                push(&mut look.functions, of, Listed { limits: of_values, only_needs: true, ..listed.clone() }, of_debug, &[], None);
            }
            if !only_debug {
                push(&mut look.functions, of, listed, bodies, &later, why);
            }
        }
        let body_of = |at: usize| {
            let end = format!("{}v{file}_{at}", rounds.letters);
            let symbols = one.units.iter().flat_map(|one| &one.symbols).filter(|one| one.is != Is::Elsewhere && one.name.contains(&end));
            symbols.map(|one| &one.name).find(|one| library::path_of(one).ends_with(&format!("::{end}"))).cloned()
        };
        // If one stands in the other, and both begin in the same line, nobody can tell whose a closure is. So the outer one answers for both
        let is_in = |one: &Item, other: &Item| other.first == one.first && other.value.0 <= one.part.0 && one.part.1 <= other.value.1;
        for (at, value) in read.values.iter().enumerate().filter(|one| read.has_one_of(one.1.part, &rounds.limited)) {
            if read.values.iter().any(|other| is_in(value, other)) {
                continue;
            }
            let all = read.values.iter().enumerate().filter(|one| one.0 == at || is_in(one.1, value));
            let bodies: Vec<Text> = all.filter_map(|one| body_of(one.0)).collect();
            taken.extend(bodies.iter().cloned());
            look.functions.push(Listed { file: read.file.clone(), name: value.name.clone(), first: value.first, last: value.last, bodies, is_value: true, ..Listed::default() });
        }
    }
    for (places, units, only_needs) in [(&one.places, &one.units[..], false), (debug_places, debug, true)] {
        made_by_macros(look, rounds, one, places, units, &taken, only_needs);
    }
}

/// `why`: why there may be no body. `later`: what the body of an `async` function can't know about its inputs, because it gets them in another way.
fn push(all: &mut Vec<Listed>, one: &Function, listed: Listed, bodies: Vec<Text>, later: &[Limit], why: Option<Text>) {
    let mut add = |listed: Listed| {
        let (bodies, now): (Vec<Text>, Vec<Text>) = listed.bodies.iter().cloned().partition(|one| is_later(one));
        if !bodies.is_empty() {
            all.push(Listed { bodies, limits: later.to_vec(), ..listed.clone() });
        }
        all.push(Listed { bodies: now, ..listed });
    };
    if one.in_trait {
        let mut owners: BTreeMap<String, Vec<Text>> = BTreeMap::new();
        for body in bodies {
            let path = library::path_of(&body);
            let owner = path.split("::{closure").next().and_then(|one| one.rsplit("::").nth(1)).unwrap_or("").to_string();
            owners.entry(owner).or_default().push(body);
        }
        owners.into_iter().for_each(|(owner, bodies)| add(Listed { name: format!("{owner}::{}", bare(&one.short)), bodies, ..listed.clone() }));
        return add(Listed { hidden: Some(OF_TRAIT.into()), ..listed });
    }
    let has_body = !one.is_async || bodies.iter().any(|one| is_later(one));
    let hidden = if one.is_generic {
        Some(NO_KIND.into())
    } else if bodies.is_empty() {
        Some(why.unwrap_or("the compiler has made nothing from it".into()))
    } else {
        (!has_body).then(|| "is async, and the compiler hasn't made its body yet".into())
    };
    add(Listed { bodies, hidden, ..listed });
}

/// Functions that only the compiler has seen. They stand where the macro is used.
fn made_by_macros(look: &mut Look, rounds: &Rounds<'_>, one: &Crate<'_>, places: &Places, units: &[Arc<Unit>], taken: &FxHashSet<Text>, only_needs: bool) {
    let mut found: BTreeMap<(Text, u32, String), (u32, Vec<Text>)> = BTreeMap::new();
    let mut values: BTreeSet<(Text, u32, String)> = BTreeSet::new();
    for ((file, line), at) in places.all() {
        let (unit, fun) = (&units[at.0], &units[at.0].functions[at.1]);
        let symbol = unit.name(fun.symbol);
        let Some(read) = one.reads.iter().find(|one| one.file == *file).filter(|_| !taken.contains(symbol)) else { continue };
        let (path, shown) = (library::path_of(symbol), library::shown(symbol));
        let owner = |what: &str| path[..path.find(what)?].rsplit("::").next();
        // What stands in a `thread_local!`, or a closure somewhere outside of a function
        let of_local = LOCAL_BEGINS.iter().find_map(|one| owner(one)).filter(|name| read.values.iter().any(|one| one.name == *name));
        let is_closure = path.rsplit("::").next().is_some_and(|one| one.starts_with("{closure"));
        if let Some(name) = of_local.or_else(|| owner("::{closure").filter(|_| is_closure)) {
            if !rounds.limited.is_empty() && !name.starts_with(&rounds.letters) {
                values.insert((file.clone(), *line, name.into()));
            }
            continue;
        }
        let is_derived = read.derives.iter().any(|lines| (lines.0..=lines.1).contains(line)) && shown.starts_with('<');
        let is_std = |text: &str| ["core::", "std::", "alloc::"].iter().any(|one| text.starts_with(one));
        if path.contains("::{shim") || is_std(&path) || is_check(&path, &rounds.letters) || is_derived && shown.split(" as ").nth(1).is_some_and(is_std) {
            continue;
        }
        let mut names = path.rsplit("::");
        let short = names.next().unwrap_or("").to_string();
        let name = if shown.starts_with('<') { format!("{}::{short}", names.next().unwrap_or("")) } else { short };
        let last = fun.blocks.iter().flat_map(|one| &one.steps).filter(|one| unit.files[one.place.file as usize] == *file).map(|one| one.place.line).max().unwrap_or(0);
        let one = found.entry((file.clone(), *line, name)).or_default();
        one.0 = one.0.max(last).max(*line);
        one.1.push(symbol.clone());
    }
    for ((file, first, name), (last, mut bodies)) in found {
        bodies.sort();
        bodies.dedup();
        look.functions.push(Listed { file, name, first, last, bodies, only_needs, ..Listed::default() });
    }
    values.retain(|(file, line, name)| !look.functions.iter().any(|one| one.file == *file && (one.first..=one.last).contains(line) && (!one.is_value || one.name == *name || one.first < one.last)));
    look.functions.extend(values.into_iter().map(|(file, first, name)| Listed { file, name, first, last: first, is_value: true, only_needs, ..Listed::default() }));
}

/// The function with what stands in a `thread_local!`: the first one in 1.85 and 1.86, the second one in 1.97.1 and later.
const LOCAL_BEGINS: [&str; 2] = ["::__init", "::__rust_std_internal_init_fn"];

/// `words`: all places that need an answer. `is_unused`: does nobody use the macro with this token in it?
fn source(look: &mut Look, rounds: &Rounds<'_>, read: &Read, words: Vec<(Text, u32)>, mut left_out: Vec<(u32, u32, Text)>, is_unused: impl Fn(usize) -> bool) {
    let mut loose = read.loose.clone();
    let mut say = |line: u32, name: Option<&str>, what: String, why: &str| loose.push(Loose { file: read.file.clone(), line, name: name.map(String::from), what, why: why.into() });
    for (at, name, one) in read.in_macros(&rounds.limited).filter(|one| is_unused(one.0)) {
        say(read.code().token(at).line, Some(one), format!("calls {name}"), "it stands in a macro that nobody uses here");
    }
    let mut each = words.clone();
    each.dedup();
    let listed: Vec<(u32, u32)> = look.functions.iter().filter(|one| one.file == read.file).map(|one| (one.first, one.last)).collect();
    let is_listed: FxHashSet<u32> = listed.into_iter().flat_map(|one| one.0..=one.1).collect();
    for (word, line) in &each {
        if !is_listed.contains(line) {
            let why = left_out.iter().find(|one| (one.0..=one.1).contains(line)).map_or("it stands in no function, and nobody checks it there", |one| &one.2);
            say(*line, None, format!("calls {word}"), why);
        }
    }
    for one in &read.aliases {
        if let Some((line, pattern)) = one.pattern.as_ref().filter(|one_| !rounds.on_functions.contains(&(read.file.clone(), one_.0))) {
            say(*line, Some(&one.name), format!("is {pattern}"), "no function takes or gives it");
        }
    }
    look.loose.extend(loose);
    look.troubles.extend(read.troubles.iter().cloned());
    // The innermost one says more
    let open = read.functions.iter().rev().filter(|one| one.is_generic || one.in_trait);
    left_out.extend(open.map(|one| (one.first, one.last, if one.is_generic { NO_KIND } else { OF_TRAIT }.into())));
    look.sources.push(Arc::new(Source { file: read.file.clone(), words, left_out }));
}

/// Files that nobody has compiled, and why.
pub fn list_unbuilt(look: &mut Look, rounds: &Rounds<'_>, reads: &[(Arc<Read>, Text)]) {
    let own = reads.iter().flat_map(|one| &one.0.functions).filter(|one| one.lines.iter().any(|one| matches!(one.on, On::Input(_)))).map(|one| bare(&one.short).to_string());
    let limited: FxHashSet<String> = rounds.limited.iter().cloned().chain(own).collect();
    for (read, why) in reads {
        for of in read.functions.iter().filter(|one| one.has_body) {
            let limits = of.lines.iter().map(|one| Limit { line: one.line, on: one.on, what: one.what.clone(), fits: Fits::Unknown(why.clone()) }).collect();
            look.functions.push(Listed { file: read.file.clone(), name: of.name.clone(), first: of.first, last: of.last, hidden: Some(why.clone()), uses: of.uses, limits, ..Listed::default() });
        }
        source(look, rounds, read, read.words(&limited, &[], |_, _| false), vec![(1, u32::MAX, why.clone())], |at| read.macro_at(at).is_some());
    }
}
