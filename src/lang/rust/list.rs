//! What people see: every function with its lines and with what the compiler has made from it, and everything that would stay without an answer otherwise.

use super::super::{Fits, Limit, Listed, Look, Loose, On, Source, Trouble};
use super::build;
use super::library;
use super::plan::{Call, Plan, rust_files};
use super::read::{self, Drops, Function, Item, Read, bare};
use super::room::Sizes;
use super::rounds::{Asked, By, Crate, Debug, NO_KIND, OF_TRAIT, Rounds, Where};
use super::share;
use super::units::{Heads, Places, is_check, is_default, is_later, limit_later};
use crate::core::check::in_parallel;
use crate::core::form::{Is, Math, SymId, Text, Type, Unit, Val, What, Who};
use crate::core::needs::{vals_at_end, vals_of};
use crate::core::program::names_in;
use crate::core::rules::names_of;
use rustc_hash::{FxHashMap, FxHashSet};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Puts everything about these crates into `look`. `debug`: the pieces of the debug build.
/// `left_out`: files that none of them has in it.
pub fn list(look: &mut Look, rounds: &Rounds<'_>, crates: &mut [Crate<'_>], (debug, debug_heads, _): &Debug, left_out: &[(Arc<Read>, Text)]) {
    let debug_places = Places::new(debug);
    // What's in a library as well can get other kinds from whoever uses that
    let in_libraries: FxHashSet<PathBuf> = crates.iter().filter(|one| !is_bin(&one.call.args)).flat_map(|one| one.files.iter().cloned()).collect();
    // The crate that calls something generic of another one has its body
    let elsewhere: Vec<Elsewhere> = if crates.len() > 1 { crates.iter().map(|one| (one.units.clone(), one.heads.clone(), Places::of_others(&one.units, &one.reads))).collect() } else { vec![] };
    crates.iter_mut().for_each(|one| functions(look, rounds, one, (debug, debug_heads, &debug_places), &elsewhere, left_out, &in_libraries));
    let crates = &*crates;
    // Several crates can have the same file, and it's still the same text
    let mut words: FxHashMap<&PathBuf, FxHashMap<(&str, u32), usize>> = FxHashMap::default();
    let mut files: BTreeMap<&Path, Vec<(&Crate<'_>, &Arc<Read>)>> = BTreeMap::new();
    for one in crates {
        let mut own: FxHashMap<(&PathBuf, &str, u32), usize> = FxHashMap::default();
        one.words.iter().for_each(|(file, name, line)| *own.entry((file, name, *line)).or_default() += 1);
        for ((file, name, line), count) in own {
            let most = words.entry(file).or_default().entry((name, line)).or_default();
            *most = count.max(*most);
        }
        std::iter::zip(&one.files, &one.reads).for_each(|(path, read)| files.entry(path).or_default().push((one, read)));
        look.troubles.extend(one.troubles.iter().cloned());
        for said in one.made.as_ref().err().into_iter().flatten() {
            let name = if said.file.as_os_str().is_empty() { "Cargo.toml".into() } else { rounds.name(&said.file) };
            look.troubles.push(Trouble { file: name, line: said.line, what: said.what.clone(), is_note: false });
        }
    }
    // Compiled in one crate, and another one that may have it as well doesn't compile. Nobody knows what it does there
    for (one, why) in crates.iter().filter_map(|one| Some((one, why_not(rounds, one)?))) {
        let all = share::may_have(&one.call.source, &one.call.package);
        let names: FxHashSet<Text> = files.keys().filter(|one| std::fs::canonicalize(one).is_ok_and(|one| all.contains(&one))).map(|one| rounds.name(one)).collect();
        look.functions.iter_mut().filter(|one| !one.bodies.is_empty() && names.contains(&one.file)).for_each(|one| _ = one.hidden.get_or_insert_with(|| why.clone()));
    }
    // Compiled in one crate, and left out in another one
    let has_bodies: FxHashSet<(Text, u32, String)> = look.functions.iter().filter(|one| !one.bodies.is_empty()).map(|one| (one.file.clone(), one.first, one.name.clone())).collect();
    look.functions.retain(|one| one.is_value || !one.bodies.is_empty() || one.hidden.as_deref() == Some(NO_KIND) || !has_bodies.contains(&(one.file.clone(), one.first, one.name.clone())));
    look.loose.extend(rounds.elsewhere.iter().cloned());
    let of_generic: std::collections::BTreeSet<_> = crates.iter().flat_map(|one| &one.of_generic).collect();
    look.loose.extend(of_generic.into_iter().map(|(file, name, line)| Loose { file: rounds.name(file), line: *line, name: None, what: format!("calls {name}"), why: NO_KIND.into() }));
    let used: FxHashSet<&str> = crates.iter().flat_map(|one| one.reads.iter().flat_map(|read| read.macros_used(&*one.is_set))).collect();
    // What a macro written as a program makes stands nowhere
    let is_safe = |one: &Call| !one.is_macro() && (one.is_linked || build::is_safe(rounds.kept, one));
    look.is_safe = rounds.plan.calls.iter().all(is_safe);
    let reads: Vec<&Read> = files.values().map(|one| &**one[0].1).collect();
    // `m!(shelf::days(13))` in a program means the library beside it, and `Cargo.toml` may have another name for that
    let is_ours = |path: &str| crates.iter().any(|one| path.contains(&*one.call.stem));
    let called = crates.iter().flat_map(|one| &one.call.args).filter_map(|one| one.split_once('=')).filter(|one| is_ours(one.1)).map(|one| one.0.rsplit([':', ',']).next().unwrap_or(one.0));
    let given: FxHashSet<&str> = reads.iter().flat_map(|one| one.names_given()).chain(crates.iter().map(|one| &*one.call.name)).chain(called).collect();
    let drops = macros_that_drop(crates);
    let heard: FxHashSet<(&PathBuf, usize)> = crates.iter().flat_map(|one| one.heard(crates)).collect();
    for (path, all) in files {
        let (first, read) = all[0];
        let said: Vec<(String, u32)> = words.get(&path.to_path_buf()).into_iter().flatten().flat_map(|(one, count)| std::iter::repeat_n((one.0.to_string(), one.1), *count)).collect();
        // Would the compiler have said it if somebody here means one of them? Not if it has left that out. And cargo itself has compiled the crates that a
        // build script uses, so our marks aren't in there
        let is_marked = |one: &Crate<'_>| !one.call.is_linked || !crates.iter().any(|other| one.call.uses.contains(&other.call.stem));
        let is_unused = |at: usize| {
            let is_part = all.iter().flat_map(|one| &one.0.unused).any(|one| one.0 == path && (one.1.0..one.1.1).contains(&at));
            is_part || read.macro_at(at).is_some_and(|name| !used.contains(name))
        };
        let own = path.to_path_buf();
        let is_asked = |at: usize, name: &str| {
            // A macro can drop what it gets, or leave out a part of its own text. Only the compiler knows, and it says what it has seen
            if read.path_to(at).any(|at| heard.contains(&(&own, at))) {
                return true;
            }
            // `Vec::new()`, if only `Month::new` has limits. But nobody knows whose method it is
            let is_of_others = || {
                let mut around = read.path_to(at).rev().skip(1).map(|at| read.code().word(at)).peekable();
                around.peek().is_some() && !around.any(|one| ["$", "crate", "self", "super", "Self"].contains(&one) || given.contains(bare(one)))
            };
            let how = read.macros_with(at).chain(read.macro_at(at)).map(|one| drops_of(&drops, one)).max().unwrap_or(Drops::No);
            if how != Drops::No && !is_of_others() && (how == Drops::Yes || read.code().word(at - 1) != ".") {
                return false;
            }
            let mut all = all.iter().map(|one| one.0).filter(|one| one.is_built() && read.why_left_out(at, &*one.is_set).is_none()).peekable();
            let is_said = || said.iter().any(|one| one.0 == name && one.1 == read.code().token(at).line);
            all.peek().is_some() && (is_said() || !rounds.unmarked.contains(name) && all.any(is_marked))
        };
        let mut words = read.words(&rounds.limited, &rounds.renamed, &said, is_asked);
        words.sort();
        if in_libraries.contains(path) {
            leave_to_others(look, read, &reads, &words);
        }
        let mut left_out = read.left_out(&*first.is_set);
        left_out.extend(why_not(rounds, first).filter(|_| !all.iter().any(|one| one.0.is_built())).map(|why| (1, u32::MAX, why)));
        source(look, rounds, read, words, left_out, is_unused);
    }
}

/// Each macro of the project, and whether something that it gets can be missing in this build but not in another one.
fn macros_that_drop<'a>(crates: &'a [Crate<'_>]) -> FxHashMap<&'a str, Drops> {
    let all: Vec<(&str, Drops, Vec<&str>)> = crates.iter().flat_map(|one| one.reads.iter().flat_map(|read| read.macros_that_drop(&*one.is_set))).collect();
    let mut drops: FxHashMap<&str, Drops> = FxHashMap::default();
    all.iter().for_each(|one| _ = drops.entry(one.0).and_modify(|old| *old = one.1.max(*old)).or_insert(one.1));
    // Whoever hands it on to such a one does the same. Each can only get worse, so nobody is looked at more often than that
    let mut users: FxHashMap<&str, Vec<&str>> = FxHashMap::default();
    all.iter().for_each(|one| one.2.iter().for_each(|used| users.entry(used).or_default().push(one.0)));
    let mut todo: Vec<&str> = users.keys().copied().collect();
    while let Some(used) = todo.pop() {
        let how = drops_of(&drops, used);
        for user in &users[used] {
            if let Some(old) = drops.get_mut(user).filter(|old| how > **old) {
                *old = how;
                todo.extend(users.contains_key(user).then_some(*user));
            }
        }
    }
    drops
}

fn drops_of(all: &FxHashMap<&str, Drops>, name: &str) -> Drops {
    all.get(name).copied().unwrap_or(if share::MACROS.contains(&name) { Drops::No } else { Drops::Maybe })
}

/// What a function of a trait calls in a type of somebody else's is as open as in a generic one. For the types that are here, each has its own answer.
fn leave_to_others(look: &mut Look, read: &Read, reads: &[&Read], words: &[(Text, u32)]) {
    for one in look.functions.iter_mut().filter(|one| one.file == read.file && one.hidden.as_deref() == Some(OF_TRAIT) && !one.is_value && !one.only_needs) {
        let of = read.functions.iter().find(|of| of.in_trait && of.name == one.name && (of.first..=of.last).contains(&one.last));
        if of.is_some_and(|of| !read.depends_on_type(of) || !read.is_for_others(of, reads)) {
            continue;
        }
        let mut all: Vec<&(Text, u32)> = words.iter().filter(|word| (one.first..=one.last).contains(&word.1) && of.is_none_or(|of| read.may_name(of, &word.0, word.1))).collect();
        all.dedup();
        // Not about an input: nobody who calls this function has to keep to anything
        let limit = |word: &(Text, u32)| Limit { line: word.1, on: On::Answer, what: format!("calls {}", word.0), fits: Fits::Unknown(OF_TRAIT.into()) };
        one.limits.extend(all.into_iter().map(limit));
    }
}

/// If this crate doesn't compile. The error may stand in another file than the one that somebody has asked about.
fn why_not(rounds: &Rounds<'_>, one: &Crate<'_>) -> Option<Text> {
    let Some(said) = one.made.as_ref().err()?.first() else { return Some("its crate doesn't compile".into()) };
    if said.code == build::NOT_ITS_OWN {
        return Some(said.what.as_str().into());
    }
    let place = if said.file.as_os_str().is_empty() { String::new() } else { format!(" in line {} of `{}`", said.line, rounds.name(&said.file)) };
    Some(format!("its crate doesn't compile{place}: {}", said.what).into())
}

/// What another crate has compiled.
type Elsewhere = (Vec<Arc<Unit>>, Vec<Arc<Heads>>, Places);

fn functions(look: &mut Look, rounds: &Rounds<'_>, one: &mut Crate<'_>, (debug, debug_heads, debug_places): (&[Arc<Unit>], &[Arc<Heads>], &Places), others: &[Elsewhere], left_out: &[(Arc<Read>, Text)], in_libraries: &FxHashSet<PathBuf>) {
    // What's in a file that nobody could read can use anything with kinds of its own
    let (why_not, is_bin) = (why_not(rounds, one), is_bin(&one.call.args) && one.reads.iter().all(|one| one.unread.is_none()));
    let elsewhere = if is_bin { used_elsewhere(one, left_out) } else { FxHashSet::default() };
    let bin = (is_bin && !rounds.limited.is_empty() && one.reads.iter().flat_map(|r| &r.functions).any(|f| f.has_body && f.is_generic && !f.in_trait))
        .then(|| BinIndex::new(one, debug, debug_places));
    let checks: FxHashMap<usize, Text> = one.units.iter().flat_map(|one| &one.symbols).filter(|one| one.name.contains(&rounds.letters) && one.is != Is::Elsewhere).filter_map(|symbol| {
        let path = library::path_of(&symbol.name);
        Some((path.rsplit("::").next()?.strip_prefix(&rounds.letters)?.parse().ok()?, symbol.name.clone()))
    }).collect();
    let name = |units: &[Arc<Unit>], at: (usize, usize)| units[at.0].name(units[at.0].functions[at.1].symbol).clone();
    let mut taken: FxHashSet<Text> = FxHashSet::default();
    let mut lost: Option<Vec<(String, Text)>> = None;
    let mut asked: FxHashMap<(usize, usize), Vec<&Asked>> = FxHashMap::default();
    one.asked.iter().for_each(|one| asked.entry((one.file, one.function)).or_default().push(one));
    for (file, read) in one.reads.iter().enumerate() {
        let path = &one.files[file];
        let is_near = (path.starts_with(&rounds.plan.base) || one.call.is_member) && !path.starts_with(&**rounds.kept);
        for (at, of) in read.functions.iter().enumerate().filter(|one| one.1.has_body) {
            let found = one.places.of(&one.units, &read.file, of);
            // A macro in front of it may have written it anew, and then it begins there
            let first = found.iter().map(|at| one.units[at.0].functions[at.1].place.line).filter(|line| *line >= of.top).min().map_or(of.first, |line| line.min(of.first));
            let bodies: Vec<Text> = found.iter().map(|at| name(&one.units, *at)).collect();
            let of_debug: Vec<Text> = debug_places.of(debug, &read.file, of).into_iter().map(|at| name(debug, at)).collect();
            let mut of_others: Vec<Text> = others.iter().flat_map(|(units, _, places)| places.of(units, &read.file, of).into_iter().map(|at| name(units, at))).filter(|one| !bodies.contains(one)).collect();
            of_others.sort();
            of_others.dedup();
            taken.extend(bodies.iter().chain(&of_debug).chain(&of_others).cloned());
            let in_others = others.iter().flat_map(|(units, heads, places)| places.of(units, &read.file, of).into_iter().map(move |at| (&units[..], &heads[..], at)));
            let in_debug = debug_places.of(debug, &read.file, of).into_iter().map(|at| (debug, debug_heads, at));
            let all_heads: Vec<_> = found.iter().map(|at| (&one.units[..], &one.heads[..], *at)).chain(in_debug).chain(in_others).filter(|(units, _, at)| !is_later(&name(units, *at))).map(|(units, heads, at)| (&units[at.0].functions[at.1], heads[at.0].get(&at.1))).collect();
            // A macro can make a generic one from what looks like any other here
            let is_generic = of.is_generic || !of.in_trait && all_heads.iter().any(|one| one.1.is_some_and(|one| one.has_kinds));
            let asked = asked.remove(&(file, at)).unwrap_or_default();
            // A macro may have written it anew, and nobody knows from which use. Whoever calls something with this name may then call this one
            let has_limits = asked.iter().any(|one| matches!(one.line.on, On::Input(_)));
            if found.is_empty() && has_limits && why_not.is_none() && read.why_left_out(of.at(), &*one.is_set).is_none() {
                let bodies: Vec<Text> = lost.get_or_insert_with(|| bodies_of_nobody(one)).iter().filter(|one| one.0 == bare(&of.short)).map(|one| one.1.clone()).collect();
                if !bodies.is_empty() {
                    let limits = asked.iter().map(|one| Limit { line: one.line.line, on: one.line.on, what: one.line.what.clone(), fits: Fits::Unknown(WRITTEN_ANEW.into()) }).collect();
                    taken.extend(bodies.iter().cloned());
                    look.functions.push(Listed { gives_nothing: !of.gives && !of.is_async, file: read.file.clone(), name: of.name.clone(), first, last: of.last, uses: of.uses, limits, bodies, hidden: Some(WRITTEN_ANEW.into()), ..Listed::default() });
                    continue;
                }
            }
            let spots: Vec<Where> = asked.iter().map(|asked| one.input_of(asked, &all_heads)).collect();
            drop(all_heads);
            let (mut limits, mut later) = (vec![], vec![]);
            for (asked, spot) in std::iter::zip(asked, spots) {
                let (on, is_there) = match (asked.line.on, spot) {
                    (On::Input(at), Where::Gone) => {
                        let why = read.why_gone(&of.inputs[at]);
                        // Several crates can have the same file
                        if !look.loose.iter().any(|one| (&one.file, one.line, &one.what, &one.why) == (&read.file, asked.line.line, &asked.line.what, &why)) {
                            look.loose.push(Loose { file: read.file.clone(), line: asked.line.line, name: Some(of.name.clone()), what: asked.line.what.clone(), why });
                        }
                        continue;
                    }
                    (On::Input(_), Where::Here(at)) => (On::Input(at), true),
                    (on, _) => (on, on == On::Answer),
                };
                let fits = match &asked.by {
                    By::Ranges(_) | By::Check(_) if !is_there => Fits::Unknown("a macro or a `cfg` may have changed the inputs, and nobody can tell which one this is about".into()),
                    By::Refused => continue,
                    By::Nothing(why) => Fits::Unknown(why.clone()),
                    By::Ranges(all) => Fits::Ranges(all.clone()),
                    By::Check(number) => checks.get(number).map_or(Fits::Unknown("the compiler has made nothing from it".into()), |one| Fits::Asks(one.clone())),
                };
                let limit = |on, fits| Limit { line: asked.line.line, on, what: asked.line.what.clone(), fits };
                let is_known = |at: &(usize, usize)| matches!(&asked.by, By::Ranges(all) if is_there && limit_later(Arc::make_mut(&mut one.units[at.0]), at.1, &asked.line.value, all));
                if matches!(asked.line.on, On::Input(_)) && !std::iter::zip(&found, &bodies).filter(|one| is_later(one.1)).map(|one| one.0).all(is_known) {
                    later.push(limit(On::Input(0), Fits::Ranges(vec![]))); // what it gets first is no number
                }
                limits.push(limit(on, fits));
            }
            // Nobody asks about what lies outside of the project, or about what a build script writes. So these only count if they say something, or if they
            // rely on what somebody says
            if !is_near && limits.is_empty() && of.uses.is_none() && !read.mentions_in(of, &rounds.limited) {
                continue;
            }
            let bodies: Vec<Text> = bodies.into_iter().chain(of_others).collect();
            let listed = Listed { gives_nothing: !of.gives && !of.is_async, file: read.file.clone(), name: of.name.clone(), first, last: of.last, uses: of.uses, limits, ..Listed::default() };
            let why = read.why_left_out(of.at(), &*one.is_set).or(why_not.clone());
            // Its values are those of the release build. If that doesn't have it, nobody knows them
            let only_debug = bodies.is_empty() && !of_debug.is_empty();
            let unknown = |one: Limit| Limit { fits: Fits::Unknown(why.clone().unwrap_or("only a debug build has it".into())), ..one };
            let of_values = if only_debug { listed.limits.iter().cloned().map(unknown).collect() } else { listed.limits.iter().filter(|one| matches!(one.on, On::Input(_))).cloned().collect() };
            let can_close = is_bin && is_generic == of.is_generic && !of.is_const && !in_libraries.contains(path) && !of.name.split("::").any(|one| elsewhere.contains(bare(one))) && bin.as_ref().is_none_or(|b| b.can_close(one, path, read, of, &bodies, &of_debug, &rounds.limited));
            let in_debug = Listed { limits: of_values, only_needs: true, ..listed.clone() };
            // The release build says more, so its reasons come first
            if !only_debug {
                push(&mut look.functions, &one.reads, (of, is_generic), listed, bodies, &later, why, can_close);
            }
            if !of_debug.is_empty() {
                push(&mut look.functions, &one.reads, (of, is_generic), in_debug, of_debug, &[], None, can_close);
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
            let hidden = all.clone().find_map(|one| one.1.open).map(Text::from);
            let bodies: Vec<Text> = all.filter_map(|one| body_of(one.0)).collect();
            taken.extend(bodies.iter().cloned());
            look.functions.push(Listed { file: read.file.clone(), name: value.name.clone(), first: value.first, last: value.last, bodies, hidden, is_value: true, ..Listed::default() });
        }
    }
    for (places, units, heads, only_needs) in [(&one.places, &one.units[..], &one.heads[..], false), (debug_places, debug, debug_heads, true)] {
        made_by_macros(look, rounds, one, (places, units, heads), &taken, only_needs);
    }
}

const WRITTEN_ANEW: &str = "a macro has written it anew, and nobody can tell which function it is";

/// What this crate has compiled of its own that belongs to no function in the text: its name, and its symbol.
fn bodies_of_nobody(one: &Crate<'_>) -> Vec<(String, Text)> {
    let known: FxHashSet<(usize, usize)> = one.reads.iter().flat_map(|read| read.functions.iter().filter(|of| of.has_body).flat_map(|of| one.places.of(&one.units, &read.file, of))).collect();
    let each = one.units.iter().enumerate().flat_map(|(at, unit)| (0..unit.functions.len()).map(move |number| (at, number, unit.name(unit.functions[number].symbol))));
    let named = each.filter(|one| !known.contains(&(one.0, one.1))).filter_map(|(_, _, symbol)| {
        let path = library::path_of(symbol);
        let (first, rest) = path.split_once("::")?;
        let short = rest.strip_suffix("::{closure#0}").unwrap_or(rest).rsplit("::").next()?;
        (first.trim_start_matches('<') == one.call.name).then(|| (short.to_string(), symbol.clone()))
    });
    named.collect()
}

/// A binary crate has no callers or trait implementations outside of itself.
fn is_bin(args: &[String]) -> bool {
    let (mut has_bin, mut all) = (false, args.iter());
    while let Some(one) = all.next() {
        if one == "--test" {
            return false;
        }
        let kinds = if one == "--crate-type" { all.next().map(String::as_str) } else { one.strip_prefix("--crate-type=") };
        if let Some(kinds) = kinds {
            for kind in kinds.split(',') {
                if kind != "bin" {
                    return false;
                }
                has_bin = true;
            }
        }
    }
    has_bin
}

/// The names that tests and other code use that this build leaves out. That code can have kinds of its own, so what's generic and has such a name is never
/// all known. Whatever is generic hands its kinds on to what it names.
fn used_elsewhere(one: &Crate<'_>, left_out: &[(Arc<Read>, Text)]) -> FxHashSet<String> {
    let here = one.reads.iter().flat_map(|read| read.names_left_out(&*one.is_set));
    let mut found: FxHashSet<String> = here.chain(left_out.iter().flat_map(|one| one.0.names())).map(String::from).collect();
    let mut open: Vec<_> = one.reads.iter().flat_map(|read| read.hands_on().into_iter().map(move |one| (read, one))).collect();
    while !found.is_empty() && let Some(at) = open.iter().position(|(_, one)| one.0.iter().any(|name| found.contains(*name))) {
        let (read, (_, part)) = open.swap_remove(at);
        found.extend(read.names_in(part).map(String::from));
    }
    found
}

/// Each piece has a `vtable.0` of its own.
fn name_among(number: usize, unit: &Unit, one: SymId) -> Text {
    let symbol = &unit.symbols[one.at()];
    if symbol.is_private && matches!(symbol.is, Is::Global(_)) { format!("{number}:{}", symbol.name).into() } else { symbol.name.clone() }
}

/// Where each name stands in these pieces.
pub struct Index {
    units: Vec<Arc<Unit>>,
    functions: FxHashMap<Text, (usize, usize)>,
    globals: FxHashMap<Text, (usize, usize)>,
    named_by: FxHashMap<Text, Vec<Text>>,
    /// Of each function and global in the first two.
    about: FxHashMap<Text, InBody>,
}

/// What's asked about a body again and again. Most of them are packed, so each gets opened only once for all of that.
#[derive(Default)]
struct InBody {
    names: Vec<Text>,
    /// Those that it doesn't call itself: it gives them to others.
    handed: Vec<Text>,
    calls_unknown: bool,
    calculates: bool,
}

impl InBody {
    fn of_function(number: usize, unit: &Unit, one: &crate::core::form::Function) -> Self {
        let (one, mut about) = (one.opened(), InBody::default());
        names_of(&one, &mut |name| about.names.push(name_among(number, unit, name)));
        let mut see = |val: &Val| names_in(val, &mut |name| about.handed.push(name_among(number, unit, name)));
        for block in &one.blocks {
            block.steps.iter().for_each(|step| vals_of(&step.what, &mut see));
            vals_at_end(&block.end, &mut see);
        }
        let any = |is_one: fn(&What) -> bool| one.blocks.iter().flat_map(|one| &one.steps).any(|one| is_one(&one.what));
        about.calls_unknown = any(|one| matches!(one, What::Call { who: Who::Value(_), .. }));
        about.calculates = any(|one| matches!(one, What::Math { op: Math::Add | Math::Sub | Math::Mul | Math::Shl | Math::ShrU | Math::ShrS, bits: 2.., .. }));
        about
    }

    fn of_global(number: usize, unit: &Unit, one: usize) -> Self {
        let mut names = vec![];
        unit.globals[one].parts.iter().for_each(|one| names_in(&one.1, &mut |name| names.push(name_among(number, unit, name))));
        InBody { names, ..InBody::default() }
    }
}

impl Index {
    pub fn new(units: Vec<Arc<Unit>>) -> Self {
        let (mut functions, mut globals) = (FxHashMap::default(), FxHashMap::default());
        for (number, unit) in units.iter().enumerate() {
            unit.functions.iter().enumerate().for_each(|one| _ = functions.entry(unit.name(one.1.symbol).clone()).or_insert((number, one.0)));
            unit.globals.iter().enumerate().for_each(|one| _ = globals.entry(name_among(number, unit, one.1.symbol)).or_insert((number, one.0)));
        }
        // A function goes before a global of the same name
        let all: Vec<(Text, (usize, usize), bool)> = functions.iter().map(|one| (one.0.clone(), *one.1, true)).chain(globals.iter().filter(|one| !functions.contains_key(one.0)).map(|one| (one.0.clone(), *one.1, false))).collect();
        let parts: Vec<&[(Text, (usize, usize), bool)]> = all.chunks(1024).collect();
        let of = |(_, (number, at), is_function): &(Text, (usize, usize), bool)| {
            let unit = &units[*number];
            if *is_function { InBody::of_function(*number, unit, &unit.functions[*at]) } else { InBody::of_global(*number, unit, *at) }
        };
        let about: Vec<InBody> = in_parallel(&parts, |part| part.iter().map(of).collect::<Vec<_>>()).into_iter().flatten().collect();
        let mut named_by: FxHashMap<Text, Vec<Text>> = FxHashMap::default();
        for (one, about) in std::iter::zip(&all, &about) {
            about.names.iter().for_each(|name| named_by.entry(name.clone()).or_default().push(one.0.clone()));
        }
        let about = std::iter::zip(all, about).map(|(one, about)| (one.0, about)).collect();
        Index { units, functions, globals, named_by, about }
    }

    pub fn has(&self, function: &Text) -> bool {
        self.functions.contains_key(function)
    }

    pub fn defines(&self, one: &Text) -> bool {
        self.has(one) || self.globals.contains_key(one)
    }

    /// What this function or global names.
    pub fn names_in(&self, one: &Text) -> Vec<Text> {
        self.about.get(one).map_or(vec![], |one| one.names.clone())
    }

    /// What somebody can call without saying its name: it stands in some global, such as a table for something `dyn`, or a function gives it to others.
    pub fn handed(&self) -> FxHashSet<Text> {
        let of_globals = self.globals.keys().filter_map(|one| self.about.get(one)).flat_map(|one| &one.names);
        of_globals.chain(self.functions.keys().filter_map(|one| self.about.get(one)).flat_map(|one| &one.handed)).cloned().collect()
    }

    /// Is this the library's own body, or has it none here?
    pub fn is_std(&self, one: &Text) -> bool {
        self.functions.get(one).is_none_or(|at| library::is_std_file(&self.units[at.0].files[self.units[at.0].functions[at.1].place.file as usize]))
    }

    pub fn functions(&self) -> impl Iterator<Item = &Text> {
        self.functions.keys()
    }

    pub fn body(&self, one: &Text) -> Option<(&Unit, std::borrow::Cow<'_, crate::core::form::Function>)> {
        self.functions.get(one).map(|at| (&*self.units[at.0], self.units[at.0].functions[at.1].opened()))
    }

    pub fn naming(&self, one: &Text) -> &[Text] {
        self.named_by.get(one).map_or(&[], |all| all)
    }

    /// Every name that somebody mentions.
    pub fn named(&self) -> impl Iterator<Item = &Text> {
        self.named_by.keys()
    }

    /// The functions that call something of which only the running program knows what it is.
    pub fn calling_unknown(&self) -> impl Iterator<Item = &Text> {
        self.functions.keys().filter(|one| self.about[*one].calls_unknown)
    }

    /// Functions outside of Rust's own library that calculate something. In a debug build that's a panic if the result is too big.
    pub fn calculating(&self) -> impl Iterator<Item = &Text> {
        self.functions.keys().filter(|one| self.about[*one].calculates && !self.is_std(one))
    }

    /// Functions outside of Rust's own library that ask it for room for a number of things that may be anything. If it's too big, that's a panic.
    pub fn asking_for_room(&self, sizes: &Sizes) -> impl Iterator<Item = &Text> {
        let all: Vec<(&Text, &(usize, usize))> = self.functions.iter().filter(|one| !self.is_std(one.0)).collect();
        let parts: Vec<&[(&Text, &(usize, usize))]> = all.chunks(1024).collect();
        let asks = |one: &&(&Text, &(usize, usize))| sizes.asks_for_any(&self.units[one.1.0], &self.units[one.1.0].functions[one.1.1].opened());
        in_parallel(&parts, |part| part.iter().filter(asks).map(|one| one.0).collect::<Vec<_>>()).into_iter().flatten()
    }

    /// Everything that names one of these, or something else that gets to one of them. `counts`: whether what the first one names, the second one, says anything about it.
    pub fn leading_to<'t>(&'t self, ends: impl Iterator<Item = &'t Text>, counts: impl Fn(&Text, &Text) -> bool) -> FxHashSet<&'t Text> {
        let (mut todo, mut found): (Vec<&Text>, _) = (ends.collect(), FxHashSet::default());
        while let Some(one) = todo.pop() {
            todo.extend(self.naming(one).iter().filter(|by| counts(by, one) && found.insert(*by)));
        }
        found
    }
}

/// Only tests bring `unsafe` along, and nothing in the files that are `safe`. Which of these functions may get to it? Those whose file has it, those that
/// lead to one of these, and those that use a macro that may write it.
pub fn gets_to_unsafe(index: &Index, all: &[Listed], plan: &Plan, kept: &Path, safe: &FxHashSet<Text>) -> Vec<bool> {
    let path = |file: &Text| plan.base.join(&**file);
    let files: FxHashSet<&Text> = index.units.iter().flat_map(|unit| unit.functions.iter().map(|one| &unit.files[one.place.file as usize])).chain(all.iter().map(|one| &one.file)).collect();
    let bad: FxHashSet<&Text> = files.into_iter().filter(|one| !safe.contains(*one) && !library::is_std_file(one) && !build::says_nothing_unsafe(&path(one))).collect();
    let in_bad = |unit: &Arc<Unit>| unit.functions.iter().filter(|one| bad.contains(&unit.files[one.place.file as usize])).map(|one| unit.name(one.symbol).clone()).collect::<Vec<_>>();
    let ends: Vec<Text> = index.units.iter().flat_map(in_bad).collect();
    let leading = index.leading_to(ends.iter(), |_, _| true);
    let crates: Vec<&Call> = plan.calls.iter().filter(|one| !plan.known.contains(&one.stem) && (one.is_macro() || !one.is_linked && !build::is_safe(kept, one))).collect();
    // One macro may use another one
    let mut macros: FxHashSet<String> = FxHashSet::default();
    let is_in = |macros: &FxHashSet<String>, text: &str| macros.iter().any(|one| text.contains(&format!("{one}!")) || text.contains(&format!("{one} as ")));
    let files: Vec<PathBuf> = crates.iter().flat_map(|one| rust_files(&one.package)).collect();
    let mut texts: Vec<(PathBuf, String)> = files.iter().filter_map(|one| Some((one.clone(), build::text_of(one)?))).collect();
    while let Some(at) = texts.iter().position(|(file, text)| text.contains("macro_rules!") && (is_in(&macros, text) || !build::says_nothing_unsafe(file))) {
        let (_, text) = texts.swap_remove(at);
        macros.extend(text.split("macro_rules!").skip(1).filter_map(|one| one.split(|one: char| one.is_whitespace() || one == '{' || one == '(').find(|one| !one.is_empty())).map(String::from));
    }
    // In which lines these stand. Outside of all functions, it can be another macro that uses them, and nobody knows where
    let mut lines: FxHashMap<&Text, (Vec<u32>, bool)> = FxHashMap::default();
    for one in all.iter().filter(|one| !safe.contains(&one.file) && !macros.is_empty()) {
        lines.entry(&one.file).or_insert_with(|| {
            let text = build::text_of(&path(&one.file)).unwrap_or_default();
            let own: Vec<u32> = (1..).zip(text.lines()).filter(|one| is_in(&macros, one.1)).map(|one| one.0).collect();
            let is_outside = own.iter().any(|line| !all.iter().any(|other| other.file == one.file && (other.first..=other.last).contains(line)));
            (own, is_outside)
        });
    }
    let uses_macro = |one: &Listed| lines.get(&one.file).is_some_and(|(lines, is_outside)| *is_outside || lines.iter().any(|line| (one.first..=one.last).contains(line)));
    // Nobody knows what a macro writes that's a program itself, or that stands where nobody can read it
    let has_program = crates.iter().any(|one| one.is_macro()) || files.iter().any(|one| build::may_say(one, |_| false));
    all.iter().map(|one| has_program || bad.contains(&one.file) || uses_macro(one) || one.bodies.iter().any(|one| leading.contains(one))).collect()
}

/// What a binary crate needs to tell whether a generic function can safely drop `NO_KIND`
/// without hiding a handed-in closure or a type-dispatched call to a limited function from `core::rules`.
struct BinIndex {
    units: Vec<Arc<Unit>>,
    concrete: FxHashSet<Text>,
    funcs: FxHashMap<Text, (usize, usize)>,
    globs: FxHashMap<Text, (usize, usize)>,
}

impl BinIndex {
    fn new(one: &Crate<'_>, debug: &[Arc<Unit>], debug_places: &Places) -> Self {
        let mut concrete = FxHashSet::default();
        for read in &one.reads {
            for of in read.functions.iter().filter(|f| f.has_body && !f.is_generic && !f.in_trait) {
                for &(u, f) in &one.places.of(&one.units, &read.file, of) {
                    concrete.insert(one.units[u].name(one.units[u].functions[f].symbol).clone());
                }
                for &(u, f) in &debug_places.of(debug, &read.file, of) {
                    concrete.insert(debug[u].name(debug[u].functions[f].symbol).clone());
                }
            }
        }
        let units: Vec<Arc<Unit>> = one.units.iter().chain(debug.iter()).cloned().collect();
        let (mut funcs, mut globs) = (FxHashMap::default(), FxHashMap::default());
        for (u, unit) in units.iter().enumerate() {
            for (f, fun) in unit.functions.iter().enumerate() {
                funcs.entry(unit.name(fun.symbol).clone()).or_insert((u, f));
            }
            for (g, glob) in unit.globals.iter().enumerate() {
                globs.entry(unit.name(glob.symbol).clone()).or_insert((u, g));
            }
        }
        BinIndex { units, concrete, funcs, globs }
    }

    fn can_close(&self, one: &Crate<'_>, path: &Path, read: &Read, of: &Function, bodies: &[Text], debug: &[Text], limited: &FxHashSet<String>) -> bool {
        if !of.is_generic || of.in_trait {
            return true;
        }
        let all = bodies.iter().chain(debug);
        if all.clone().any(|sym| {
            let s = library::shown(sym);
            s.contains("{closure") || s.contains("{async") || s.contains("{coroutine")
        }) {
            return false;
        }
        let mut todo: Vec<(Text, bool)> = all.map(|sym| (sym.clone(), true)).collect();
        let mut seen: FxHashSet<Text> = todo.iter().map(|s| s.0.clone()).collect();
        for unit in &self.units {
            for fun in unit.functions.iter().filter(|f| f.is_ours && unit.files[f.place.file as usize] == read.file && (of.first..=of.last).contains(&f.place.line)) {
                let sym = unit.name(fun.symbol);
                if seen.insert(sym.clone()) {
                    todo.push((sym.clone(), false));
                }
            }
        }
        let has_word = |name: &str| one.words.iter().any(|w| w.0 == path && w.1 == name && (of.first..=of.last).contains(&w.2));
        let visit = |sym: &Text, is_root: bool, todo: &mut Vec<(Text, bool)>, seen: &mut FxHashSet<Text>| -> bool {
            let sym_path = library::path_of(sym);
            let last = bare(sym_path.rsplit("::").next().unwrap_or(""));
            if limited.contains(last) && (!is_root || !has_word(last)) {
                return false;
            }
            if !self.concrete.contains(sym) && seen.insert(sym.clone()) {
                todo.push((sym.clone(), false));
            }
            true
        };
        while let Some((sym, is_root)) = todo.pop() {
            if let Some(&(u, f)) = self.funcs.get(&sym) {
                let (unit, fun) = (&self.units[u], &self.units[u].functions[f]);
                let mut ok = true;
                names_of(&fun.opened(), &mut |id| ok &= visit(unit.name(id), is_root, &mut todo, &mut seen));
                if !ok {
                    return false;
                }
            } else if let Some(&(u, g)) = self.globs.get(&sym) {
                let (unit, glob) = (&self.units[u], &self.units[u].globals[g]);
                let mut ok = true;
                for (_, val, _) in &glob.parts {
                    names_in(val, &mut |id| ok &= visit(unit.name(id), false, &mut todo, &mut seen));
                }
                if !ok {
                    return false;
                }
            }
        }
        true
    }
}

const NOT_MADE: &str = "is async, and the compiler hasn't made its body yet";

/// `why`: why there may be no body. `later`: what the body of an `async` function can't know about its inputs, because it gets them in another way.
fn push(all: &mut Vec<Listed>, reads: &[Arc<Read>], (one, is_generic): (&Function, bool), listed: Listed, bodies: Vec<Text>, later: &[Limit], why: Option<Text>, can_close: bool) {
    let mut add = |listed: Listed| {
        let (bodies, now): (Vec<Text>, Vec<Text>) = listed.bodies.iter().cloned().partition(|one| is_later(one));
        if !bodies.is_empty() {
            all.push(Listed { bodies, limits: later.to_vec(), ..listed.clone() });
        }
        all.push(Listed { bodies: now, ..listed });
    };
    if bodies.is_empty() && why.is_some() {
        return add(Listed { hidden: why, ..listed });
    }
    if one.in_trait {
        let mut owners: BTreeMap<String, (Vec<Text>, bool)> = BTreeMap::new();
        for body in bodies {
            // `<Shelf<u8> as Has<u8>>::get::<u8>`: who knows whether `Shelf<T>` has it, too, and each `T` can do something else
            let (path, shown) = (library::path_of(&body), library::shown(&body));
            let owner = path.split("::{closure").next().and_then(|one| one.rsplit("::").nth(1)).unwrap_or("").to_string();
            let shown = shown.split("::{closure").next().unwrap_or("");
            let (ty, of) = shown.split_once(" as ").unwrap_or((shown, "<"));
            let is_plain = || {
                let name = of.split(['<', '>']).next().and_then(|one| one.rsplit("::").next()).unwrap_or("");
                let mut all = reads.iter().flat_map(|one| one.impls_of(name, &owner)).peekable();
                all.peek().is_some() && all.all(|is_generic| !is_generic)
            };
            let is_open = !can_close && (shown.ends_with('>') || (ty.trim_start_matches('<').contains('<') || of.contains('<')) && !is_plain());
            let here = owners.entry(owner).or_default();
            here.0.push(body);
            here.1 |= is_open;
        }
        let has_owners = !owners.is_empty();
        owners.into_iter().for_each(|(owner, (bodies, is_open))| {
            let hidden = if is_open { Some(NO_KIND.into()) } else { (one.is_async && !bodies.iter().any(|one| is_later(one))).then(|| NOT_MADE.into()) };
            add(Listed { name: format!("{owner}::{}", bare(&one.short)), bodies, hidden, ..listed.clone() })
        });
        if !(can_close && has_owners) {
            add(Listed { hidden: Some(OF_TRAIT.into()), ..listed });
        }
        return;
    }
    let has_body = !one.is_async || bodies.iter().any(|one| is_later(one));
    let hidden = if is_generic && !(can_close && !bodies.is_empty()) {
        Some(NO_KIND.into())
    } else if bodies.is_empty() {
        Some(why.unwrap_or("the compiler has made nothing from it".into()))
    } else {
        (!has_body).then(|| NOT_MADE.into())
    };
    add(Listed { bodies, hidden, ..listed });
}

/// `Shape::area` if this is what a trait has for all types that have nothing of their own.
fn default_of(symbol: &str) -> Option<String> {
    if ["_RNC", "_RINC"].iter().any(|one| symbol.starts_with(one)) || !is_default(symbol) {
        return None;
    }
    let shown = library::shown(symbol);
    let (of, name) = shown.split_once(" as ")?.1.split_once(">::")?;
    Some(format!("{}::{}", of.split('<').next()?.rsplit("::").next()?, name.split("::<").next()?))
}

/// Functions that only the compiler has seen. They stand where the macro is used.
fn made_by_macros(look: &mut Look, rounds: &Rounds<'_>, one: &Crate<'_>, (places, units, heads): (&Places, &[Arc<Unit>], &[Arc<Heads>]), taken: &FxHashSet<Text>, only_needs: bool) {
    let mut found: BTreeMap<(Text, u32, String), (u32, Vec<Text>, Option<Text>)> = BTreeMap::new();
    let mut values: BTreeMap<(Text, u32, String), Option<Text>> = BTreeMap::new();
    let mut inside: Vec<((Text, u32, String), u32)> = vec![];
    // What `async` functions do when somebody waits for them, by the path of the function
    let mut later: FxHashMap<String, Vec<Text>> = FxHashMap::default();
    for (_, at) in places.all() {
        let symbol = units[at.0].name(units[at.0].functions[at.1].symbol);
        if let Some(path) = library::path_of(symbol).strip_suffix("::{closure#0}") {
            later.entry(path.into()).or_default().push(symbol.clone());
        }
    }
    let is_test = one.call.args.iter().any(|one| one == "--test");
    let known: FxHashSet<String> = taken.iter().map(|one| library::path_of(one)).collect();
    // What a type has from its trait gets that type as its kind, and that's no reason: each type has its own answer
    let hidden = |at: &(usize, usize), symbol: &str, shown: &str| {
        let has_kinds = heads[at.0].get(&at.1).is_none_or(|one| one.has_kinds);
        (has_kinds && !(is_default(symbol) && shown.matches('<').count() == 1)).then(|| NO_KIND.into())
    };
    for ((file, line), at) in places.all() {
        let (unit, fun) = (&units[at.0], &units[at.0].functions[at.1]);
        let symbol = unit.name(fun.symbol);
        let Some(read) = one.reads.iter().find(|one| one.file == *file).filter(|_| !taken.contains(symbol)) else { continue };
        let (path, shown) = (library::path_of(symbol), library::shown(symbol));
        let owner = |what: &str| path[..path.find(what)?].rsplit("::").next();
        // What stands in a `thread_local!`, or a closure somewhere outside of a function
        let last = fun.blocks.iter().flat_map(|one| &one.steps).filter(|one| unit.files[one.place.file as usize] == *file).map(|one| one.place.line).max().unwrap_or(0);
        let of_local = LOCAL_BEGINS.iter().find_map(|one| owner(one)).filter(|name| read.values.iter().any(|one| one.name == *name));
        let is_closure = path.rsplit("::").next().is_some_and(|one| one.starts_with("{closure"));
        if let Some(name) = of_local.or_else(|| owner("::{closure").filter(|_| is_closure)) {
            // An attribute further up has written it into a function that stands here
            let is_known = path.find("::{closure").is_some_and(|at| known.contains(&path[..at]));
            if !rounds.limited.is_empty() && !name.starts_with(&rounds.letters) && !is_known {
                values.insert((file.clone(), *line, name.into()), hidden(at, symbol, &shown));
                inside.push(((file.clone(), *line, name.into()), last));
            }
            continue;
        }
        let is_std = |text: &str| ["core::", "std::", "alloc::"].iter().any(|one| text.starts_with(one));
        // What the compiler puts around tests
        let is_harness = path.split_once("::").is_some_and(|one| one.1 == "main") && is_test && !read.functions.iter().any(|one| one.name == "main");
        if is_harness || path.contains("::{shim") || is_std(&path) && !shown.contains(" as ") || is_check(&path, &rounds.letters) || read.is_derived(*line, &shown) && shown.split(" as ").nth(1).is_some_and(is_std) {
            continue;
        }
        let mut names = path.rsplit("::");
        let short = names.next().unwrap_or("").to_string();
        // With `#[export_name = "x"]`, the symbol says nothing about the name in the source
        let own = heads[at.0].get(&at.1).filter(|_| !path.contains("::")).map(|one| one.name.clone());
        let name = if shown.starts_with('<') { format!("{}::{short}", names.next().unwrap_or("")) } else { own.unwrap_or(short) };
        let one = found.entry((file.clone(), *line, name)).or_default();
        one.0 = one.0.max(last).max(*line);
        one.1.push(symbol.clone());
        one.2 = one.2.take().or(hidden(at, symbol, &shown));
        if fun.answer.is_some_and(|one| matches!(&unit.types[one.at()], Type::Choice { name, .. } if name.starts_with("{async_fn_env"))) {
            let bodies = later.get(&path).cloned().unwrap_or_default();
            one.2 = one.2.take().or_else(|| bodies.is_empty().then(|| NOT_MADE.into()));
            one.1.extend(bodies);
        }
    }
    // Somebody else's type can have such a trait, too, if this isn't a program
    let in_traits: Vec<_> = if is_bin(&one.call.args) || only_needs { vec![] } else { found.iter().filter_map(|((file, line, _), one)| Some((file.clone(), *line, one.1.iter().find_map(|one| default_of(one))?, one.0))).collect() };
    for (file, first, name, last) in in_traits {
        if !look.functions.iter().any(|one| one.file == file && one.name == name && one.first == first) {
            look.functions.push(Listed { file, name, first, last, hidden: Some(OF_TRAIT.into()), ..Listed::default() });
        }
    }
    // The body of an `async` one is a closure in it
    for ((file, line, name), last) in inside {
        if let Some((_, one)) = found.range_mut((file.clone(), 0, String::new())..=(file, line, name.clone())).rfind(|one| one.0.2 == name) {
            one.0 = one.0.max(last);
        }
    }
    for ((file, first, name), (last, mut bodies, hidden)) in found {
        bodies.sort();
        bodies.dedup();
        let (later, bodies): (Vec<Text>, Vec<Text>) = bodies.into_iter().partition(|one| is_later(one));
        let listed = Listed { file, name, first, last, bodies, hidden, only_needs, ..Listed::default() };
        if !later.is_empty() {
            look.functions.push(Listed { bodies: later, ..listed.clone() });
        }
        look.functions.push(listed);
    }
    // What a function in the same line answers for as well can't be known any better there
    values.retain(|(file, line, name), hidden| {
        let is_it = |one: &&mut Listed| one.file == *file && (one.first..=one.last).contains(line) && (!one.is_value || one.name == *name || one.first < one.last);
        let mut is_new = true;
        for one in look.functions.iter_mut().filter(is_it) {
            is_new = false;
            if bare(one.last_name()) != name {
                one.hidden = one.hidden.take().or(hidden.clone());
            }
        }
        is_new
    });
    look.functions.extend(values.into_iter().map(|((file, first, name), hidden)| Listed { file, name, first, last: first, hidden, is_value: true, only_needs, ..Listed::default() }));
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
    let renamed = read::other_names(reads.iter().map(|one| &one.0), &limited);
    for (read, why) in reads {
        for of in read.functions.iter().filter(|one| one.has_body) {
            let limits = of.lines.iter().map(|one| Limit { line: one.line, on: one.on, what: one.what.clone(), fits: Fits::Unknown(why.clone()) }).collect();
            look.functions.push(Listed { file: read.file.clone(), name: of.name.clone(), first: of.first, last: of.last, hidden: Some(why.clone()), uses: of.uses, limits, ..Listed::default() });
        }
        source(look, rounds, read, read.words(&limited, &renamed, &[], |_, _| false), vec![(1, u32::MAX, why.clone())], |at| read.macro_at(at).is_some());
    }
}
