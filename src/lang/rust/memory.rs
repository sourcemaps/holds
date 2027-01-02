//! What the project brings along for others to call, with nothing in the text that shows it: an allocator (`#[global_allocator]`), a function with the name of
//! one of the system's (`#[no_mangle] extern "C" fn write`), or what it wants to have done at the end (`atexit`, and the `Drop` of a `thread_local`). A `String`
//! that goes out of reach runs such a one. What `library::does` says about memory stays true, whoever does it. What else it does isn't known from there.

use super::build::MADE;
use super::library::{self, Ways};
use super::units::{plain_name, plain_names};
use crate::core::check::{Clock, in_parallel};
use crate::core::form::{Block, BlockId, Compare, End, FloatMath, Function, Is, Jump, Kind, Place, Reg, Step, SymId, Text, Unit, Val, What, Who};
use crate::core::needs::{self, vals_at_end, vals_of};
use crate::core::program::{Fun, Program, names_in};
use crate::core::words::Needs;
use super::super::c::{ABORT_HANDLED, UNNAMED, unnamed};
use crate::lang::{Calls, Does, Look, Outside, walk};
use rustc_hash::{FxHashMap, FxHashSet};
use std::collections::BTreeSet;
use std::sync::Arc;

/// The names of our functions that may do what one of the project's own does. Behind it stands instead of whom that one is there, and a number. The examples
/// and tests are other programs, so their numbers begin with a letter.
const OWN: &str = "holds::own ";
/// With the same behind it: a function that calls the project's own one, for `tell` to find out what that needs. Nobody calls it.
const ASKED: &str = "holds::asked ";
/// With the same behind it: what `tell` has found out.
const TOLD: &str = "holds::told ";
/// The compiler may call these where nothing names them, see `copies`. It has more of them, but the library names those.
const BY_COMPILER: [&str; 8] = ["memcpy", "memmove", "memset", "memcmp", "bcmp", "strlen", "fmod", "fmodf"];
/// Asks for room that nobody uses. There may be none.
const MAYBE: &str = "holds::maybe";

/// Whoever calls the first ones hands over functions for whoever calls the last one.
const HANDED: [(&[&str], &str); 4] = [
    (&["atexit", "on_exit", "__cxa_atexit", "__cxa_thread_atexit", "__cxa_thread_atexit_impl"], "exit"), (&["at_quick_exit", "__cxa_at_quick_exit"], "quick_exit"),
    (&["pthread_atfork", "__register_atfork"], "fork"), (&["signal", "sigaction", "bsd_signal", "sysv_signal", "__sysv_signal", "ssignal", "sigset", "sigvec"], SIGNAL),
];
/// Behind it stands which one it is, if somebody can tell: `signal10`.
const SIGNAL: &str = "signal";
/// Each of them can send one to the program itself. The number is the place of the input that says which one.
const SENDS: [(&str, usize); 9] =
    [("raise", 0), ("gsignal", 0), ("kill", 1), ("killpg", 1), ("pthread_kill", 1), ("sigqueue", 1), ("pthread_sigqueue", 1), ("tkill", 1), ("tgkill", 2)];
/// What `abort` sends.
const ABORT: u128 = 6;
/// What the program loads runs these before `main`, or at the end.
const SECTIONS: [(&[&str], &str); 2] = [
    (&[".fini", ".dtors", "__DATA,__mod_term_func", ".CRT$XP", ".CRT$XT"], "exit"), // also `.fini_array.00100`
    (&[".init", ".preinit_array", ".ctors", "__DATA,__mod_init_func", ".CRT$XC", ".CRT$XI", ".CRT$XL"], "main"),
];
/// Stands for a function that one of these sections has, see `in_sections`. Behind it: for whom, and its name, or none if nobody can say which one it is.
const PLACED: &str = "holds::placed ";

/// What the text of LLVM says about sections: `@INIT = internal constant ptr @init, section ".init_array"`. There, a name is as the compiler reads it.
pub fn in_sections(unit: &mut Unit, text: &str) {
    let words = SECTIONS.iter().flat_map(|one| one.0);
    if !words.clone().any(|one| memchr::memmem::find(text.as_bytes(), one.as_bytes()).is_some()) {
        return;
    }
    let mut found: BTreeSet<String> = BTreeSet::new();
    for line in text.lines() {
        let (is_global, is_function) = (line.starts_with('@'), line.starts_with("define "));
        for (names, who) in SECTIONS {
            if (is_global || is_function) && names.iter().any(|one| line.contains(&format!("section \"{one}"))) {
                let name = line.split_once('@').map_or("", |one| one.1);
                let name = name.strip_prefix('"').map_or_else(|| name.split([' ', '(']).next().unwrap_or(""), |one| one.split('"').next().unwrap_or(""));
                found.insert(format!("{PLACED}{who} {name}"));
            } else if !is_global && !is_function && !line.starts_with('!') && names.iter().any(|one| line.contains(one)) {
                found.insert(format!("{PLACED}{who} ")); // `global_asm!` and `asm!`
            }
        }
    }
    found.iter().for_each(|one| _ = unit.symbol(one));
}

/// The same for the project's libraries in C: which of the names in `HANDED` and `SECTIONS` stand anywhere in these files?
fn ends_in_c(files: &[std::path::PathBuf]) -> BTreeSet<&'static str> {
    let mut found = BTreeSet::new();
    for file in files {
        let all = walk::read_up_to(file, MADE).unwrap_or_default();
        let has = |text: &str| memchr::memmem::find(&all, text.as_bytes()).is_some();
        let has_name = |name: &str| has(&format!("{name}\0"));
        found.extend(HANDED.iter().filter(|one| one.0.iter().any(|one| has_name(one))).map(|one| one.1));
        if library::is_shared(&all) {
            // The C compiler puts something of its own in there. If it's no more than that, and the names say that this is what it is, nobody else has anything there
            let sections = library::sections(&all);
            let is_more = |name: &str, own: usize, mark: &str| sections.iter().any(|one| one.0 == name && (one.1 > own || one.1 > 0 && !has_name(mark)));
            let of_begin = is_more(".init_array", 8, "__frame_dummy_init_array_entry") || is_more(".init", 27, "_init") || is_more(".preinit_array", 0, "") || is_more(".ctors", 0, "");
            let of_end = is_more(".fini_array", 8, "__do_global_dtors_aux_fini_array_entry") || is_more(".fini", 13, "_fini") || is_more(".dtors", 0, "");
            found.extend(of_begin.then_some("main").into_iter().chain(of_end.then_some("exit")));
        } else {
            // Behind the longer ones can stand when they run: `.init_array.00200`
            let is_there = |one: &str| has_name(one) || has(&format!("{one}_array")) || one.len() > 5 && has(one);
            found.extend(SECTIONS.iter().filter(|one| one.0.iter().any(|one| is_there(one))).map(|one| one.1));
        }
    }
    found
}

/// The same for crates of the project that don't compile at the moment. There's only their text, and the program that's built from it in the end has all of it.
fn ends_in_text(text: &str, is_of_system: impl Fn(&str) -> bool) -> BTreeSet<String> {
    let words: Vec<&str> = text.split(|one: char| !one.is_ascii_alphanumeric() && one != '_').filter(|one| !one.is_empty()).collect();
    let has = |name: &&str| words.contains(name);
    let handed = HANDED.iter().filter(|one| one.0.iter().any(|one| has(one))).map(|one| one.1);
    let placed = SECTIONS.iter().filter(|one| one.0.iter().any(|one| text.contains(one))).map(|one| one.1);
    let crates = [("ctor", "main"), ("dtor", "exit")].into_iter().filter(|one| has(&one.0)).map(|one| one.1);
    let rooms = has(&"global_allocator").then_some("15");
    let mut found: BTreeSet<String> = handed.chain(placed).chain(crates).chain(rooms).map(String::from).collect();
    if has(&"no_mangle") || has(&"export_name") {
        found.extend(words.iter().filter(|one| is_of_system(one)).map(|one| one.to_string()));
    }
    found
}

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
    // The compiler takes `bcmp` if it only matters whether they're the same, and `memcpy` if it knows that nothing overlaps. And for `llvm.sin.f64` it calls `sin`
    let of_compiler = || name.strip_prefix("llvm.").and_then(|one| one.split('.').next()).is_some_and(|one| instead == one || instead.strip_suffix(['f', 'l']) == Some(one));
    let is_abort = || name == "abort" || name.contains("5abort") && library::path_of(name) == "std::process::abort";
    name == instead || kinds > 0 && kind(name) & kinds > 0 || instead == "exit" && name.contains("4exit") && library::path_of(name) == "std::process::exit"
        || matches!((instead, name), ("bcmp", "memcmp") | ("memcpy", "memmove")) || of_compiler()
        || instead.starts_with(SIGNAL) && (SENDS.iter().any(|one| one.0 == name) || hears(instead, ABORT) && is_abort())
        || instead == "main" && library::path_of(name).split("::").skip(1).eq(["main"])
}

/// Does the search see for itself whom `user` calls, if somebody has handed something over with `keeper`? Or has the one nothing to do with the other: `abort` doesn't run what's there for the end.
pub fn is_followed(keeper: &str, user: &str) -> bool {
    let is_abort = || gets_to(user, SIGNAL) && !SENDS.iter().any(|one| one.0 == user);
    HANDED.iter().any(|(names, instead)| (names.contains(&keeper) || *instead == SIGNAL && keeper == ABORT_HANDLED) && (gets_to(user, instead) || *instead == "exit" && is_abort()))
}

/// Can this one be there for this signal? Nobody may know which one it's there for.
fn hears(instead: &str, number: u128) -> bool {
    instead.strip_prefix(SIGNAL).is_some_and(|one| one.is_empty() || one.parse() == Ok(number))
}

/// Nobody in the library calls these for somebody else, except for `std::process::exit` and the like.
fn is_last(instead: &str) -> bool {
    ["exit", "quick_exit", "main"].contains(&instead) || instead.starts_with(SIGNAL)
}

/// What runs at the end, or when the program splits in two. For each name of the system that leads there: the functions, and whether there are more that
/// nobody knows.
fn handed_over(unit: &Unit) -> Vec<(String, Vec<SymId>, bool)> {
    let mut found = vec![];
    // The compiler only writes such a one if there's something to drop
    let is_dropping = |name: &str| name.contains("thread_local") && name.contains("destroy") && library::path_of(name).starts_with("std::sys::thread_local::");
    let locals: Vec<SymId> = unit.functions.iter().map(|one| one.symbol).filter(|one| is_dropping(unit.name(*one))).collect();
    if !locals.is_empty() {
        found.push(("exit".into(), locals, false));
    }
    for one in unit.symbols.iter().filter_map(|one| one.name.strip_prefix(PLACED)) {
        let (who, name) = one.split_once(' ').unwrap_or((one, ""));
        let who = SECTIONS.iter().map(|one| one.1).find(|one| *one == who).unwrap_or("exit");
        let (mut known, mut has_more) = (vec![], true);
        match unit.symbols.iter().position(|one| one.name.as_ref() == name).map(|at| (SymId::new(at), unit.symbols[at].is)) {
            Some((symbol, Is::Function(_))) => (known, has_more) = (vec![symbol], false),
            Some((_, Is::Global(at))) => {
                let global = &unit.globals[at as usize];
                global.parts.iter().for_each(|one| names_in(&one.1, &mut |name| known.push(name)));
                has_more = known.len() as u64 * 8 != global.size;
            }
            _ => {}
        }
        found.push((who.into(), known, has_more));
    }
    let instead_of = |name: &str| HANDED.iter().find(|(names, _)| names.contains(&name)).map(|one| one.1);
    // `syscall(13, ..)` and `dlsym(0, "atexit")`: nobody sees what gets handed over there
    if unit.symbols.iter().any(|one| UNNAMED.contains(&&*one.name)) {
        for blocks in unit.functions.iter().map(|one| one.blocks.opened()) {
            for step in blocks.iter().flat_map(|one| &one.steps) {
                if let What::Call { who: Who::Known(name), args, .. } = &step.what && let Some(one) = unnamed(unit, unit.name(*name), args).and_then(|one| instead_of(&one)) {
                    found.push((one.into(), vec![], true));
                }
            }
        }
    }
    let asks: Vec<Option<&str>> = unit.symbols.iter().map(|one| instead_of(&one.name)).collect();
    if asks.iter().all(Option::is_none) {
        return found;
    }
    // Whoever hands on `atexit` itself may call it with anything
    let mut handed = BTreeSet::new();
    let mut see = |val: &Val| names_in(val, &mut |name| handed.extend(asks[name.at()]));
    let opened: Vec<_> = unit.functions.iter().map(|one| one.blocks.opened()).collect();
    for block in opened.iter().flat_map(|one| one.iter()) {
        block.steps.iter().for_each(|one| vals_of(&one.what, &mut see));
        vals_at_end(&block.end, &mut see);
    }
    unit.globals.iter().flat_map(|one| &one.parts).for_each(|one| see(&one.1));
    found.extend(handed.into_iter().map(|one| (one.into(), vec![], true)));
    for step in opened.iter().flat_map(|one| one.iter()).flat_map(|one| &one.steps) {
        if let What::Call { who: Who::Known(name), args, .. } = &step.what && let Some(instead) = asks[name.at()] {
            // `signal(6, f)`, and `sigaction` gets the address of some data with a function in it. `on_exit(f, x)` hands over some data as well
            let (from, many) = match &**unit.name(*name) {
                "atexit" | "at_quick_exit" | "pthread_atfork" => (0, usize::MAX),
                "__register_atfork" => (0, 3),
                _ if instead == SIGNAL => (1, 1),
                _ => (0, 1),
            };
            let which = args.first().filter(|_| instead == SIGNAL).and_then(|one| if let Val::Num(number, _) = one.0 { Some(format!("{SIGNAL}{number}")) } else { None });
            let args = args.iter().map(|one| &one.0).skip(from).take(many).filter(|one| !matches!(one, Val::Num(0 | 1, _)));
            let is_function = |one: SymId| !matches!(unit.symbols[one.at()].is, Is::Global(_));
            let known: Vec<Option<SymId>> = args.map(|one| if let Val::Sym(name, 0) = one && is_function(*name) { Some(*name) } else { None }).collect();
            found.push((which.unwrap_or(instead.into()), known.iter().flatten().copied().collect(), known.contains(&None)));
        }
    }
    found
}

fn is_own(name: &str) -> bool {
    name.starts_with(OWN)
}

/// Whoever may get to one of the project's own functions through the library calls it. `foreign`: the project's libraries in C. `broken`: the texts of what doesn't
/// compile. `of`: a letter for the examples and tests, because their names must never be the same as those of the project itself.
pub fn hand_on(units: &mut [Arc<Unit>], ways: &Ways, foreign: &[std::path::PathBuf], broken: &str, of: &str) {
    let mut own = vec![];
    let is_of_system = |name: &str| ways.system.contains(name) || BY_COMPILER.contains(&name);
    // A crate of the project may have any name
    let is_ours = |unit: &Arc<Unit>| unit.functions.iter().filter(|one| one.is_ours).map(|one| crate_of(unit.name(one.symbol))).collect::<BTreeSet<_>>();
    let mut clock = Clock::new();
    let ours: BTreeSet<String> = in_parallel(units, is_ours).into_iter().flatten().collect();
    for (number, unit) in units.iter_mut().enumerate() {
        for at in 0..unit.functions.len() {
            let symbol = &unit.symbols[unit.functions[at].symbol.at()];
            let instead = match kind(&symbol.name) {
                0 if !symbol.is_private && is_of_system(plain_name(&symbol.name)) => plain_name(&symbol.name).to_string(),
                0 => continue,
                kind => kind.to_string(),
            };
            let (behind, unit) = (format!("{instead} {of}{}.{number}", own.len()), Arc::make_mut(unit));
            let (called, is_plain, has_more) = called_by(unit, at, &ours);
            // Then what `library::does` says is all there is to it, and nobody has to follow it into C
            if is_plain && !has_more {
                unit.functions[at].is_ours = false;
                continue;
            }
            own.push(add(unit, unit.functions[at].place, &behind, called, has_more));
        }
        for (instead, called, has_more) in handed_over(unit) {
            let behind = format!("{instead} {of}{}.{number}", own.len());
            own.push(add(Arc::make_mut(unit), NOWHERE, &behind, called, has_more));
        }
    }
    // Nobody can look into C, so these are open
    if let Some(unit) = units.first_mut() {
        for one in library::foreign_defined(foreign).iter().filter(|one| is_of_system(one)) {
            let unit = Arc::make_mut(unit);
            let name = unit.symbol(one);
            own.push(add(unit, NOWHERE, &format!("{one} {of}C"), vec![name], false));
        }
        for one in ends_in_c(foreign) {
            own.push(add(Arc::make_mut(unit), NOWHERE, &format!("{one} {of}C"), vec![], true));
        }
        for one in ends_in_text(broken, is_of_system) {
            own.push(add(Arc::make_mut(unit), NOWHERE, &format!("{one} {of}T"), vec![], true));
        }
    }
    clock.say_from(100, "    what it has of its own");
    lead_to(units, &own, ways);
}

/// `own`: all that the project has, as `hand_on` calls them.
fn lead_to(units: &mut [Arc<Unit>], own: &[Text], ways: &Ways) {
    if own.is_empty() {
        return;
    }
    let mut clock = Clock::new();
    let mut uses = uses_of(own, ways);
    clock.say_from(100, "    what in the library uses it");
    // Channels: we say what they need, so nobody looks into their bodies
    let told: FxHashSet<Text> = in_parallel(units, |unit| {
        let is_told = |one: &&Function| !one.is_ours && library::is_told(unit.name(one.symbol), &unit.files[one.place.file as usize]);
        unit.functions.iter().filter(is_told).map(|one| unit.name(one.symbol).clone()).collect::<Vec<_>>()
    }).into_iter().flatten().collect();
    if !told.is_empty() {
        uses.extend(reaching(units, own, &uses).into_iter().filter(|one| told.contains(&one.0)));
    }
    clock.say_from(100, "    which channels lead there");
    put_in(units, own, &uses);
    clock.say_from(100, "    who calls it");
}

/// Which functions in these pieces get to which of our own ones, however far away.
fn reaching(units: &[Arc<Unit>], own: &[Text], uses: &FxHashMap<Text, Vec<usize>>) -> FxHashMap<Text, Vec<usize>> {
    let index = super::list::Index::new(units.to_vec());
    let defined = plain_names(units);
    let named: Vec<&Text> = index.named().collect();
    let parts: Vec<&[&Text]> = named.chunks(4096).collect();
    let behind = in_parallel(&parts, |part| part.iter().map(|one| (*one, behind(one, own, uses, &defined))).filter(|one| !one.1.is_empty()).collect::<Vec<_>>());
    let mut ends: FxHashMap<&Text, BTreeSet<usize>> = behind.into_iter().flatten().collect();
    let mut found: FxHashMap<Text, Vec<usize>> = FxHashMap::default();
    let copying = in_parallel(units, |unit| {
        let of = |one: &Function| {
            let one = one.opened();
            let copies = copies(&one);
            (0..own.len()).filter(|at| copies(instead(&own[*at]))).collect::<Vec<usize>>()
        };
        unit.functions.iter().map(|one| (one.symbol, of(one))).filter(|one| !one.1.is_empty()).collect::<Vec<_>>()
    });
    for (unit, (symbol, all)) in std::iter::zip(units, copying).flat_map(|(unit, all)| all.into_iter().map(move |one| (unit, one))) {
        ends.entry(unit.name(symbol)).or_default().extend(&all);
        found.entry(unit.name(symbol).clone()).or_default().extend(all);
    }
    let above = in_parallel(&(0..own.len()).collect::<Vec<_>>(), |at| {
        let of_this = ends.iter().filter(|one| one.1.contains(at)).map(|one| *one.0);
        index.leading_to(of_this, |_, _| true).into_iter().filter(|one| index.has(one)).collect::<Vec<_>>()
    });
    for (at, all) in above.into_iter().enumerate() {
        all.into_iter().for_each(|one| found.entry(one.clone()).or_default().push(at));
    }
    found
}

/// Whom this one is there for: `free` in `holds::own free 3.0`.
fn instead(own: &str) -> &str {
    own[OWN.len()..].split(' ').next().unwrap_or("")
}

/// Which functions of the library may get to which of our own ones.
fn uses_of(own: &[Text], ways: &Ways) -> FxHashMap<Text, Vec<usize>> {
    let mut uses: FxHashMap<Text, Vec<usize>> = FxHashMap::default();
    // Several pieces may have the same one
    let kinds: Vec<&str> = own.iter().map(|one| instead(one)).filter(|one| !is_last(one)).collect::<BTreeSet<_>>().into_iter().collect();
    let found: FxHashMap<&str, _> = kinds.iter().copied().zip(in_parallel(&kinds, |instead| ways.leading_to(|name| gets_to(name, instead)))).collect();
    for (at, one) in own.iter().enumerate() {
        found.get(instead(one)).into_iter().flatten().for_each(|name| uses.entry(name.clone()).or_default().push(at));
    }
    // How a thread begins only counts as `threads`, but the project's own ones do run there
    let is_asking = |one: &str| one.contains("env") && ["std::env::_var_os", "std::sys::env::", "std::sys::pal::unix::os::getenv"].iter().any(|what| library::path_of(one).starts_with(what));
    let asked: BTreeSet<usize> = uses.iter().filter(|one| is_asking(one.0)).flat_map(|one| one.1.iter().copied()).collect();
    uses.insert(library::QUIET.into(), asked.into_iter().collect());
    uses
}

/// Which of our own ones does somebody get to who says this name? `defined`: what these pieces have by just that name. Who says that gets to the body without us.
fn behind(name: &Text, own: &[Text], uses: &FxHashMap<Text, Vec<usize>>, defined: &FxHashSet<Text>) -> BTreeSet<usize> {
    let is_apart = !defined.contains(name);
    let mut all: BTreeSet<usize> = uses.get(name).into_iter().flatten().copied().filter(|at| is_apart || **name != *instead(&own[*at])).collect();
    let is_named = |one: &str| kind(name) > 0 || is_last(one) && one != "main" || one == "fork" || is_apart && **name == *one || name.starts_with("llvm.") || BY_COMPILER.contains(&one) && **name != *one;
    all.extend((0..own.len()).filter(|at| is_named(instead(&own[*at])) && gets_to(name, instead(&own[*at]))));
    all
}

/// `units`: those of the examples and tests, `beside`: the project's pieces. Both have been in `hand_on`. When a test calls the project, that also gets to what
/// the test has itself, such as an allocator. And what a test does gets to what the project has. The project's own pieces stay as they are.
pub fn hand_on_beside(units: &mut [Arc<Unit>], beside: &[Arc<Unit>], ways: &Ways) {
    let own_of = |units: &[Arc<Unit>]| -> Vec<Text> { units.iter().flat_map(|unit| unit.functions.iter().map(|one| unit.name(one.symbol))).filter(|one| is_own(one)).cloned().collect() };
    let (own, others) = (own_of(units), own_of(beside));
    if !own.is_empty() {
        let found = reaching(beside, &own, &uses_of(&own, ways));
        put_in(units, &own, &found);
    }
    lead_to(units, &others, ways);
}

/// The compiler's own names for memory that gets copied or filled. It also writes such a call for a loop that does the same, and for a chain of comparisons.
fn copies(one: &Function) -> impl Fn(&str) -> bool + use<> {
    let steps = || one.blocks.iter().flat_map(|one| &one.steps);
    let (copies, fills) = (steps().any(|one| matches!(one.what, What::Copy { .. })), steps().any(|one| matches!(one.what, What::Fill { .. })));
    let compares = steps().filter(|one| matches!(one.what, What::Compare { .. })).count() > 1;
    let divides = steps().any(|one| matches!(one.what, What::FloatMath { op: FloatMath::Rem, .. }));
    let has_loop = goes_round(one);
    move |name| match name {
        "memcpy" | "memmove" => copies || has_loop,
        "memset" => fills || has_loop,
        "strlen" => has_loop,
        "memcmp" | "bcmp" => compares,
        "fmod" | "fmodf" => divides,
        _ => false,
    }
}

/// Has it a loop, or does it call itself?
fn goes_round(one: &Function) -> bool {
    let next = |at: usize| -> Vec<usize> {
        match &one.blocks[at].end {
            End::Goto(to) => vec![to.to.at()],
            End::If { yes, no, .. } => vec![yes.to.at(), no.to.at()],
            End::Switch { cases, other, .. } => cases.iter().map(|one| one.1.to.at()).chain([other.to.at()]).collect(),
            _ => vec![],
        }
    };
    // Whoever is reached once more while he's still on the way
    let (mut is_on_the_way, mut is_done) = (vec![false; one.blocks.len()], vec![false; one.blocks.len()]);
    let mut way: Vec<(usize, Vec<usize>)> = one.blocks.first().map(|_| (0, next(0))).into_iter().collect();
    while let Some((at, left)) = way.last_mut() {
        let at = *at;
        is_on_the_way[at] = true;
        match left.pop() {
            Some(to) if is_on_the_way[to] => return true,
            Some(to) if !is_done[to] => way.push((to, next(to))),
            Some(_) => {}
            None => {
                (is_on_the_way[at], is_done[at]) = (false, true);
                way.pop();
            }
        }
    }
    one.blocks.iter().flat_map(|one| &one.steps).any(|step| matches!(&step.what, What::Call { who: Who::Known(name), .. } if *name == one.symbol))
}

/// Calls them wherever somebody may get there. `uses`: for names of functions, the places in `own`.
fn put_in(units: &mut [Arc<Unit>], own: &[Text], uses: &FxHashMap<Text, Vec<usize>>) {
    let defined = plain_names(&*units);
    // Each piece only has to do with itself
    let wanted = in_parallel(units, |unit| {
        let of = |name: &Text| behind(name, own, uses, &defined);
        let direct: Vec<BTreeSet<usize>> = unit.symbols.iter().map(|one| of(&one.name)).collect();
        // A table of functions has the one in it that drops something
        let mut inside = direct.clone();
        let mut has_new = true;
        while std::mem::take(&mut has_new) {
            for (at, one) in unit.symbols.iter().enumerate() {
                if let Is::Global(global) = one.is {
                    let mut all = std::mem::take(&mut inside[at]);
                    let before = all.len();
                    unit.globals[global as usize].parts.iter().for_each(|one| names_in(&one.1, &mut |name| all.extend(&inside[name.at()])));
                    has_new |= all.len() > before;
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
            let one = one.opened();
            // What runs before `main`, and what the compiler makes out of a loop
            let copies = copies(&one);
            let is_main = |at: &usize| one.is_ours && instead(&own[*at]) == "main" && gets_to(name, "main");
            let mut seen: BTreeSet<usize> = (0..own.len()).filter(|at| is_main(at) || copies(instead(&own[*at]))).collect();
            if !seen.is_empty() && !one.blocks.is_empty() {
                wanted.push((number, 0, 0, seen.iter().copied().collect()));
            }
            for (at, block) in one.blocks.iter().enumerate() {
                for step in 0..=block.steps.len() {
                    let mut found = BTreeSet::new();
                    let mut see = |val: &Val| names_in(val, &mut |name| found.extend(&inside[name.at()]));
                    match block.steps.get(step) {
                        Some(said) => vals_of(&said.what, &mut see),
                        None => vals_at_end(&block.end, &mut see),
                    }
                    if let Some(Step { what: What::Call { who: Who::Known(name), args, .. }, .. }) = block.steps.get(step) {
                        // `raise(12)` never gets to what's there for number 10
                        let which = SENDS.iter().find(|one| *one.0 == **unit.name(*name)).and_then(|one| if let Val::Num(number, _) = args.get(one.1)?.0 { Some(number) } else { None });
                        found.extend(direct[name.at()].iter().filter(|at| which.is_none_or(|one| !instead(&own[**at]).starts_with(SIGNAL) || hears(instead(&own[**at]), one))));
                    }
                    let new: Vec<usize> = found.into_iter().filter(|one| seen.insert(*one)).collect();
                    if !new.is_empty() {
                        wanted.push((number, at, step, new));
                    }
                }
            }
        }
        wanted
    });
    for (unit, wanted) in std::iter::zip(units, wanted).filter(|one| !one.1.is_empty()) {
        let unit = Arc::make_mut(unit);
        for (number, at, step, all) in wanted.into_iter().rev() {
            let calls: Vec<SymId> = all.into_iter().map(|one| unit.symbol(&own[one])).collect();
            let one = &mut unit.functions[number];
            one.blocks.open();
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
    let mark = super::plan::hash(asked.iter().map(|one| &*one.1).collect::<Vec<_>>().concat().as_bytes());
    let mut known = vec![(Needs::NOTHING, None); asked.len()];
    // The search goes from these to whatever they lead to
    if !asked.is_empty() {
        super::open_what(&mut look.units, |unit, one| unit.name(one.symbol).starts_with(ASKED));
    }
    while !asked.is_empty() {
        let table = Arc::make_mut(&mut look.outside);
        table.insert(MAYBE.into(), library::of_memory(Does::Room { size: 0, is_zero: false, may_fail: true }));
        for ((_, name), (needs, open)) in asked.iter().zip(&known) {
            // It gets nothing from whoever calls it and gives nothing back. But it's a function of the project, and may change whatever somebody can get at who isn't the caller
            table.insert(name.clone(), Outside { needs: *needs, open: open.clone(), does: Does::Anything, calls: Calls::Now, is_alone: false, ..Outside::quiet() });
        }
        let new = match needs::search(mark, &Program::new(look), &funs, &[], None) {
            Ok(found) => funs.iter().map(|one| found.whole.get(one).map_or((Needs::NOTHING, None), |one| (one.needs, one.open.clone()))).collect(),
            Err(why) => vec![(Needs::NOTHING, Some(why.into())); funs.len()],
        };
        if new == known {
            break;
        }
        known = new;
    }
}

fn call(place: Place, name: SymId) -> Step {
    Step { place, what: What::Call { to: None, kind: Kind::Nothing, who: Who::Known(name), args: vec![], if_crash: None } }
}

fn crate_of(name: &str) -> String {
    library::path_of(name).split("::").next().unwrap_or("").into()
}

/// Whom to ask about this function. What the compiler writes for an allocator only hands on, and the core takes its name for what's known about it. And
/// whether it's an allocator that hands on to nobody but a `PLAIN` one, and that isn't one of `ours` with the same name.
fn called_by(unit: &Unit, at: usize, ours: &BTreeSet<String>) -> (Vec<SymId>, bool, bool) {
    let itself = unit.functions[at].symbol;
    if kind(unit.name(itself)) == 0 {
        return (vec![itself], false, false);
    }
    let blocks = unit.functions[at].blocks.opened();
    let steps = blocks.iter().flat_map(|one| &one.steps);
    let all: Vec<Option<SymId>> = steps.filter_map(|one| if let What::Call { who, .. } = &one.what { Some(if let Who::Known(name) = who { Some(*name) } else { None }) } else { None }).collect();
    let is_plain = |one: &SymId| Some(crate_of(unit.name(*one))).is_some_and(|one| PLAIN.contains(&&*one) && !ours.contains(&one));
    // It writes down size and alignment first
    let is_layout = |one: &SymId| library::path_of(unit.name(*one)).starts_with("core::alloc::layout::");
    let is_all_plain = all.iter().flatten().any(is_plain) && all.iter().all(|one| one.as_ref().is_some_and(|one| is_plain(one) || is_layout(one)));
    // A call of who knows whom, or assembly
    let has_more = all.contains(&None) || blocks.iter().flat_map(|one| &one.steps).any(|one| matches!(one.what, What::Unknown { .. }));
    (all.into_iter().flatten().filter(|one| !is_plain(one)).collect(), is_all_plain, has_more)
}

const NOWHERE: Place = Place { file: 0, line: 0 };

/// A function that may do what the project's own one does, or not: nobody knows whether it gets that far. Its name comes back.
fn add(unit: &mut Unit, place: Place, behind: &str, called: Vec<SymId>, has_more: bool) -> Text {
    let (name, told) = (Text::from(format!("{OWN}{behind}")), unit.symbol(&format!("{TOLD}{behind}")));
    let to = |to| Jump { to: BlockId::new(to), with: vec![] };
    // A proof looks at both ways, but an example always gets its room, so what's certain without us stays certain
    let asks_for_room = What::Call { to: Some(Reg::new(0)), kind: Kind::Address, who: Who::Known(unit.symbol(MAYBE)), args: vec![(Val::Num(1, 64), Kind::Num(64))], if_crash: None };
    let is_null = What::Compare { to: Reg::new(1), op: Compare::Equal, bits: 64, a: Val::Reg(Reg::new(0)), b: Val::Num(0, 64) };
    let first = [asks_for_room, is_null].map(|what| Step { place, what }).into();
    let either = End::If { when: Val::Reg(Reg::new(1)), yes: to(1), no: to(2) };
    let block = |steps, end| Block { params: vec![], steps, end };
    let more = What::Unknown { to: None, kind: Kind::Nothing, why: "runs a function that was handed over for that, and nobody can see which one".into(), is_harmless: false };
    let asks = called.into_iter().map(|one| call(place, one)).chain(has_more.then_some(Step { place, what: more }));
    let asks = vec![block(asks.collect(), End::Give(None))];
    let does = vec![block(first, either), block(vec![call(place, told)], End::Give(None)), block(vec![], End::Give(None))];
    for (name, registers, blocks) in [(format!("{ASKED}{behind}"), 0, asks), (name.to_string(), 2, does)] {
        let symbol = unit.symbol(&name);
        unit.add_function(Function { symbol, place, is_ours: false, params: vec![], inputs: Ok(vec![]), answer: None, registers, blocks: blocks.into(), looks: vec![] });
    }
    name
}
