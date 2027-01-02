//! Calls that need less than their function can: `waitpid(id, 0, WNOHANG)` never waits, and `strftime` only looks at the time zone if its text has a `%Z`.
//! They get a name of their own, `waitpid@needs:programs`, and people see what's in front of the `@`.

use super::calls::first_text;
use super::later::{Kept, see};
use super::streams::{From, Streams, is_opened_by};
use crate::core::form::{Function, Is, Kind, MORE_INPUTS, Math, Reg, Step, SymId, Symbol, Text, Turn, Unit, Val, What, Who};
use crate::core::needs::{vals_at_end, vals_of};
use crate::core::words::Needs;
use crate::lang::{Calls, Outside, Runs};
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::{Arc, OnceLock};

pub const NEEDS: &str = "@needs:";
/// The system fills what it gets, but it calls nothing of it. Without an address among them, nobody has said whose they are.
const MORE_OF: [&str; 4] = [MORE_INPUTS, "holds.more_inputs:syscall", "holds.more_inputs:fcntl", "holds.more_inputs:fcntl64"];
pub const MORE_QUIET: &str = "holds.more_inputs:the system";
/// They close the stream at this input. If it's one of `popen`, they wait until its program has ended.
const CLOSES: [(&str, usize); 3] = [("fclose", 0), ("freopen", 2), ("freopen64", 2)];
/// The stream is `stdin`, `stdout` or `stderr`. It's no word, so it's no need.
const STANDARD: &str = ",standard";
pub const CLOSES_ANY: &str = "waits for a program if it closes a stream that `popen` has made";
const WNOHANG: u128 = 1;
/// `getopt` only says what's wrong as long as `opterr` isn't 0.
const GETOPT: [&str; 3] = ["getopt", "getopt_long", "getopt_long_only"];
/// Why `getopt` is open then. Whether it needs `prints` has been looked at, and nobody knows.
const OPTERR: &str = "whether it prints what's wrong depends on `opterr`";
/// Whoever comes to this call has set `opterr` to 0 in the same function.
const HUSHED: &str = ",hushed";
/// `glob` only calls what it's handed for errors.
const ONLY_ERRORS: &str = ",only_errors";
/// `fcntl` asks for no signal.
pub const NO_SIGNAL: &str = ",no_signal";
/// These only look at a file, or say something about it: `F_DUPFD`, `F_GETFD`, `F_SETFD`, `F_GETFL`, `F_GETLK`, `F_SETLK`, `F_SETLKW`, `F_GETOWN`, `F_GETSIG`, the three for `F_OFD_..`, `F_GETLEASE`,
/// `F_DUPFD_CLOEXEC`, and those for the size of a pipe and for seals.
const FCNTL_QUIET: &[u128] = &[0, 1, 2, 3, 5, 6, 7, 9, 11, 36, 37, 38, 1025, 1030, 1031, 1032, 1033, 1034];
const F_GETFL: u128 = 3;
const F_SETFL: u128 = 4;
const O_ASYNC: u128 = 0x2000;
/// The text says that it needs nothing, but it may be another one until then: `static char how[] = "%Y"`.
const MAY_CHANGE: &str = ",may_change";
/// Somebody in the project sets `opterr` to 0, or to something else. A value that nobody knows is both.
const TO_ZERO: &str = "holds.opterr:0";
const TO_OTHERS: &str = "holds.opterr:1";

/// The calls to the system by number that need nothing but these words, whatever they get. The numbers are those of x86-64, and a test compares them with
/// the header. What isn't here is open.
const BY_NUMBER: &[(&str, &[(u128, &str)])] = &[
    ("files", &[
        (2, "open"), (4, "stat"), (5, "fstat"), (6, "lstat"), (21, "access"), (76, "truncate"), (77, "ftruncate"), (78, "getdents"), (82, "rename"), (83, "mkdir"), (84, "rmdir"),
        (85, "creat"), (86, "link"), (87, "unlink"), (88, "symlink"), (89, "readlink"), (90, "chmod"), (91, "fchmod"), (92, "chown"), (93, "fchown"), (94, "lchown"),
        (137, "statfs"), (138, "fstatfs"), (162, "sync"), (217, "getdents64"), (257, "openat"), (258, "mkdirat"), (259, "mknodat"), (260, "fchownat"), (261, "futimesat"),
        (262, "newfstatat"), (263, "unlinkat"), (264, "renameat"), (265, "linkat"), (266, "symlinkat"), (267, "readlinkat"), (268, "fchmodat"), (269, "faccessat"),
        (277, "sync_file_range"), (280, "utimensat"), (285, "fallocate"), (306, "syncfs"), (316, "renameat2"), (326, "copy_file_range"), (332, "statx"), (437, "openat2"), (439, "faccessat2"),
    ]),
    ("files process", &[(155, "pivot_root"), (161, "chroot")]),
    ("process", &[(95, "umask")]),
    ("computer", &[(39, "getpid"), (63, "uname"), (99, "sysinfo"), (110, "getppid"), (186, "gettid"), (309, "getcpu")]),
    ("user", &[(102, "getuid"), (104, "getgid"), (107, "geteuid"), (108, "getegid")]),
    ("clock", &[(96, "gettimeofday"), (201, "time"), (228, "clock_gettime"), (229, "clock_getres")]),
    ("random", &[(318, "getrandom")]),
    ("waits", &[(35, "nanosleep"), (230, "clock_nanosleep")]),
    ("open", &[(3, "close")]),
    ("", &[(24, "sched_yield"), (319, "memfd_create"), (324, "membarrier")]),
];
const FUTEX: u128 = 202;
/// `futex` waits for others, wakes them, or takes a lock. What stands behind the number of the work are marks.
const FUTEX_WAITS: &[(u128, &str)] = &[(0, "WAIT"), (6, "LOCK_PI"), (9, "WAIT_BITSET"), (11, "WAIT_REQUEUE_PI"), (13, "LOCK_PI2")];
const FUTEX_GOES_ON: &[(u128, &str)] = &[(1, "WAKE"), (3, "REQUEUE"), (4, "CMP_REQUEUE"), (5, "WAKE_OP"), (7, "UNLOCK_PI"), (8, "TRYLOCK_PI"), (10, "WAKE_BITSET"), (12, "CMP_REQUEUE_PI")];

fn by_number(number: u128, work: Option<u128>) -> Option<&'static str> {
    let has = |all: &[(u128, &str)], number| all.iter().any(|one| one.0 == number);
    if number == FUTEX {
        let work = work? & 127;
        return if has(FUTEX_WAITS, work) { Some("waits") } else { has(FUTEX_GOES_ON, work).then_some("") };
    }
    BY_NUMBER.iter().find(|one| has(one.1, number)).map(|one| one.0)
}

/// Does this text for `strftime` or `strptime` only ask for what stands in the `struct tm`? `%Z` and `%s` look at the time zone that's set. `%c` and `%X` are
/// what the language says, and in many of them that has a `%Z`. Nobody knows what a letter means that isn't here.
fn only_formats(how: &[u8]) -> bool {
    let mut rest = how.iter();
    while rest.any(|one| *one == b'%') {
        let letter = rest.find(|one| !matches!(one, b'_' | b'-' | b'^' | b'#' | b'E' | b'O' | b'0'..=b'9'));
        if !letter.is_some_and(|one| b"%aAbBCdDeFgGhHIjklmMnpPRStTuUVwWyYz".contains(one)) {
            return false;
        }
    }
    true
}

/// What `strftime` needs with this text. `loaded`: what each register of this function has been loaded from.
fn formats(unit: &Unit, how: &Val, loaded: &FxHashMap<Reg, Val>) -> Option<&'static str> {
    // `static const char *how = "%Y"`: the text behind it, and whether it's always that one
    let behind = |at: &Val| {
        let Val::Sym(name, 0) = at else { return None };
        let Is::Global(at) = unit.symbols[name.at()].is else { return None };
        let global = &unit.globals[at as usize];
        if let [(0, text, Kind::Address)] = &global.parts[..] { Some((text.clone(), global.is_constant)) } else { None }
    };
    let (how, stays) = match how {
        Val::Reg(reg) => behind(loaded.get(reg)?)?,
        _ => (how.clone(), true),
    };
    let (text, is_constant) = first_text(unit, &how)?;
    only_formats(&text).then_some(if stays && is_constant { "" } else { &MAY_CHANGE[1..] })
}

/// `is_linux`: these numbers mean something else elsewhere.
fn needs(name: &str, args: &[(Val, Kind)], is_linux: bool, text: &impl Fn(&Val) -> Option<Vec<u8>>) -> Option<&'static str> {
    let number = |at: usize| if let Some((Val::Num(one, _), _)) = args.get(at) { Some(*one) } else { None };
    let text = |at: usize| args.get(at).and_then(|one| text(&one.0));
    let never_waits = |at: usize| number(at).is_some_and(|one| one & WNOHANG == WNOHANG);
    let is_plain = |at: usize| number(at) == Some(0) || text(at).is_some_and(|one| one == b"C" || one == b"POSIX");
    match name {
        "waitpid" | "wait4" if never_waits(2) => Some("programs"),
        "wait3" if never_waits(1) => Some("programs"),
        "waitid" if never_waits(3) => Some("programs"),
        "poll" if number(2) == Some(0) => Some("open"),
        // -1 makes a new one
        "signalfd" if matches!(args.first(), Some((Val::Num(one, _), _)) if *one as u32 == u32::MAX) => Some(""),
        "epoll_wait" | "epoll_pwait" if number(3) == Some(0) => Some("open"),
        "strptime" | "strptime_l" if text(1).is_some_and(|one| only_formats(&one)) => Some(""),
        // Without `GLOB_TILDE` and `GLOB_TILDE_CHECK`, nobody's home folder is looked for. And without `GLOB_ALTDIRFUNC`, its last input has no functions that it calls
        "glob" | "glob64" if is_linux => {
            let how = number(1)?;
            match (how & (1 << 12 | 1 << 14) == 0, how & 1 << 9 == 0) {
                (true, true) => Some("files only_errors"),
                (true, false) => Some("files"),
                (false, true) => Some("files environment user only_errors"),
                (false, false) => None,
            }
        }
        // Only with `FTW_CHDIR`, it goes into each folder
        "nftw" | "nftw64" if is_linux && number(3).is_some_and(|one| one & 4 == 0) => Some("files"),
        // It only comes back if its first input is 0
        "error" | "error_at_line" if number(0) == Some(0) => Some("prints"),
        // It only asks which one is set
        "setlocale" if number(1) == Some(0) => Some("environment"),
        "setlocale" if is_plain(1) => Some("process"),
        "newlocale" if is_plain(1) => Some(""),
        "realpath" if text(0).is_some_and(|one| one.starts_with(b"/")) => Some("files"),
        // With a `:` in front, it says nothing by itself
        "getopt" | "getopt_long" | "getopt_long_only" if text(2).is_some_and(|one| one.strip_prefix(b"+").or(one.strip_prefix(b"-")).unwrap_or(&one).starts_with(b":")) => Some("arguments environment"),
        _ => None,
    }
}

/// Which calls of `getopt` come after an `opterr = 0` in the same function, on each way: the function, the block and the step. And marks for `settle`.
fn hushed(unit: &mut Unit, functions: &[Function]) -> Vec<(usize, usize, usize)> {
    let is_it = |one: &Symbol| *one.name == *"opterr" && !one.is_private;
    let Some(opterr) = unit.symbols.iter().position(is_it).map(SymId::new) else { return vec![] };
    let sets = |step: &Step| if let What::Store { val, at: Val::Sym(name, 0), .. } = &step.what && *name == opterr { Some(val.clone()) } else { None };
    let hushes = |step: &Step| matches!(sets(step), Some(Val::Num(0, _)));
    // `int opterr = 0;` in the project itself takes the place of the library's
    let (mut zero, mut others) = (matches!(unit.symbols[opterr.at()].is, Is::Global(_)), false);
    let mut seen = FxHashSet::default();
    unit.globals.iter().flat_map(|one| &one.parts).for_each(|one| see(&one.1, &mut seen));
    let mut found = vec![];
    for (function, one) in functions.iter().enumerate() {
        for step in one.blocks.iter().flat_map(|one| &one.steps) {
            match (&step.what, sets(step)) {
                (_, Some(Val::Num(0, _))) => zero = true,
                (_, Some(Val::Num(..))) => others = true,
                (_, Some(_)) => (zero, others) = (true, true),
                (What::Load { at: Val::Sym(name, 0), .. }, _) if *name == opterr => {}
                (other, _) => vals_of(other, &mut |val| see(val, &mut seen)),
            }
        }
        one.blocks.iter().for_each(|one| vals_at_end(&one.end, &mut |val| see(val, &mut seen)));
        // All that can be reached without passing one
        let (mut loud, mut todo) = (vec![false; one.blocks.len()], vec![0]);
        while let Some(at) = todo.pop() {
            if !std::mem::replace(&mut loud[at], true) && !one.blocks[at].steps.iter().any(hushes) {
                todo.extend(super::order::jumps(&one.blocks[at].end).iter().map(|one| one.to.at()));
            }
        }
        for (block, one) in one.blocks.iter().enumerate() {
            let mut is_loud = loud[block];
            for (at, step) in one.steps.iter().enumerate() {
                is_loud &= !hushes(step);
                if !is_loud && let What::Call { who: Who::Known(name), .. } = &step.what && GETOPT.contains(&&**unit.name(*name)) {
                    found.push((function, block, at));
                }
            }
        }
    }
    if seen.contains(&opterr) {
        (zero, others) = (true, true);
    }
    for name in [zero.then_some(TO_ZERO), others.then_some(TO_OTHERS)].into_iter().flatten() {
        unit.symbol(name);
    }
    found
}

/// `ir`: says for which system this is compiled. `text`: a constant text that's in this unit.
pub fn note(unit: &mut Unit, ir: &str, declared: &[Text], reached: &FxHashSet<&str>, text: impl Fn(&Unit, &Val) -> Option<Vec<u8>>) {
    let mut functions = std::mem::take(&mut unit.functions);
    let closes = |step: &Step| if let What::Call { who: Who::Known(name), args, .. } = &step.what && !declared.contains(unit.name(*name)) { CLOSES.iter().find(|one| *one.0 == **unit.name(*name)).and_then(|one| args.get(one.1)).map(|one| one.0.clone()) } else { None };
    let mut found: Vec<((usize, usize, usize), From)> = vec![];
    if CLOSES.iter().any(|one| unit.symbols.iter().any(|all| *all.name == *one.0 && all.is == Is::Elsewhere)) {
        let streams = Streams::new(unit, &functions, reached);
        for (function, one) in functions.iter().enumerate() {
            let steps = one.blocks.iter().enumerate().flat_map(|(block, one)| one.steps.iter().enumerate().map(move |(at, step)| (block, at, step)));
            found.extend(steps.filter_map(|(block, at, step)| Some(((function, block, at), streams.from(function, &closes(step)?)))));
        }
    }
    // Nobody knows about those from outside
    for ((function, block, at), from) in found.into_iter().filter(|one| one.1.popen || one.1.outside.is_none()) {
        if let What::Call { who: Who::Known(name), .. } = &mut functions[function].blocks[block].steps[at].what
            && unit.symbols[name.at()].is == Is::Elsewhere
        {
            let base = if **unit.name(*name) == *"fclose" { "open" } else { "files,open" };
            let new = format!("{}{NEEDS}{base}{}{}", unit.name(*name), if from.popen { ",waits" } else { "" }, if from.standard { STANDARD } else { "" });
            *name = unit.symbol(&new);
        }
    }
    let hushed = hushed(unit, &functions);
    let keeps_flags = keeps_flags(unit, &functions);
    // `target triple = "x86_64-pc-linux-gnu"`
    let triple = ir.lines().take(10).find_map(|one| one.strip_prefix("target triple = \"")).unwrap_or("");
    let is_linux = triple.contains("-linux");
    let has_numbers = is_linux && triple.starts_with("x86_64-") && !triple.ends_with("x32");
    let loads = |one: &Function| one.blocks.iter().flat_map(|one| &one.steps).filter_map(|one| if let What::Load { to, at: at @ Val::Sym(_, 0), .. } = &one.what { Some((*to, at.clone())) } else { None }).collect();
    let has_formats = unit.symbols.iter().any(|one| one.is == Is::Elsewhere && one.name.starts_with("strftime"));
    let loaded: Vec<FxHashMap<Reg, Val>> = if has_formats { functions.iter().map(loads).collect() } else { vec![] };
    for (function, number, block) in functions.iter_mut().enumerate().flat_map(|one| one.1.blocks.iter_mut().enumerate().map(move |all| (one.0, all.0, all.1))) {
        // What `syscall` and `fcntl` get behind the number stands in the step in front of them
        let mut more: Option<(usize, Vec<Option<u128>>)> = None;
        for at in 0..block.steps.len() {
            let What::Call { who: Who::Known(name), args, .. } = &block.steps[at].what else { continue };
            let symbol = &unit.symbols[name.at()];
            if MORE_OF.contains(&&*symbol.name) {
                more = Some((at, args.iter().map(|one| if let Val::Num(one, _) = one.0 { Some(one) } else { None }).collect()));
                continue;
            }
            let mut more = more.take();
            if symbol.is != Is::Elsewhere || declared.contains(&symbol.name) {
                continue;
            }
            let (needs, more) = match (&*symbol.name, args.first()) {
                ("syscall", Some((Val::Num(number, _), _))) if has_numbers => (by_number(*number, more.as_ref().and_then(|one| *one.1.get(1)?)), more.take()),
                ("fcntl" | "fcntl64", _) if is_linux => {
                    let (order, how) = (if let Some((Val::Num(one, _), _)) = args.get(1) { Some(*one) } else { None }, more.as_ref().and_then(|one| *one.1.first()?));
                    let is_quiet = order.is_some_and(|one| FCNTL_QUIET.contains(&one) || one == F_SETFL && (how.is_some_and(|how| how & O_ASYNC == 0) || keeps_flags.contains(&(function, number, at))));
                    (is_quiet.then_some("open no_signal"), more.take().filter(|_| is_quiet))
                }
                ("strftime" | "strftime_l", _) => (args.get(2).and_then(|one| formats(unit, &one.0, loaded.get(function)?)), None),
                (name, _) => (needs(name, args, is_linux, &|val| text(unit, val)).or_else(|| hushed.contains(&(function, number, at)).then_some("arguments environment hushed")), None),
            };
            let Some(needs) = needs else { continue };
            let new = unit.symbol(&format!("{}{NEEDS}{}", unit.symbols[name.at()].name, needs.replace(' ', ",")));
            let quiet = unit.symbol(MORE_QUIET);
            for (at, new) in [Some((at, new)), more.as_ref().map(|one| (one.0, quiet))].into_iter().flatten() {
                if let What::Call { who: Who::Known(name), .. } = &mut block.steps[at].what {
                    *name = new;
                }
            }
        }
    }
    unit.functions = functions;
}

/// Which calls say `fcntl(file, F_SETFL, flags | O_NONBLOCK)` with the flags that `fcntl(file, F_GETFL)` has given for the same file? They ask for no signal that didn't come before.
fn keeps_flags(unit: &Unit, functions: &[Function]) -> Vec<(usize, usize, usize)> {
    let is_it = |name: SymId| matches!(&**unit.name(name), "fcntl" | "fcntl64");
    if !(0..unit.symbols.len()).any(|one| is_it(SymId::new(one))) {
        return vec![];
    }
    let mut found = vec![];
    for (function, one) in functions.iter().enumerate() {
        let flags = Flags::new(one, &is_it);
        for (block, one) in one.blocks.iter().enumerate() {
            let mut more = None;
            for (at, step) in one.steps.iter().enumerate() {
                let What::Call { who: Who::Known(name), args, .. } = &step.what else { continue };
                if MORE_OF.contains(&&**unit.name(*name)) {
                    more = args.first();
                } else if is_it(*name)
                    && let (Some((file, _)), Some((Val::Num(F_SETFL, _), _)), Some((how, _))) = (args.first(), args.get(1), more.take())
                    && flags.root(file).is_some_and(|file| flags.are_kept(how, &file))
                {
                    found.push((function, block, at));
                } else {
                    more = None;
                }
            }
        }
    }
    found
}

struct Flags<'a> {
    made: FxHashMap<Reg, &'a What>,
    /// What gets written into each variable of this function that nobody else sees.
    rooms: FxHashMap<Reg, Vec<&'a Val>>,
    params: FxHashSet<Reg>,
    /// With a loop, the same variable can be about another file than a moment ago.
    goes_back: bool,
    is_it: &'a dyn Fn(SymId) -> bool,
}

impl<'a> Flags<'a> {
    fn new(function: &'a Function, is_it: &'a dyn Fn(SymId) -> bool) -> Self {
        let steps = || function.blocks.iter().flat_map(|one| &one.steps).map(|one| &one.what);
        let made = steps().filter_map(|one| match one {
            What::Load { to, .. } | What::Math { to, .. } | What::Turn { to, .. } | What::Call { to: Some(to), .. } => Some((*to, one)),
            _ => None,
        });
        let mut rooms: FxHashMap<Reg, Vec<&Val>> = steps().filter_map(|one| if let What::Room { to, is_local: true, .. } = one { Some((*to, vec![])) } else { None }).collect();
        for one in steps() {
            let mut out = |val: &Val| drop(if let Val::Reg(reg) = val { rooms.remove(reg) } else { None });
            match one {
                What::Load { at: Val::Reg(_), .. } => {}
                // Its life begins or ends here
                What::Fill { at: Val::Reg(_), byte: Val::Undefined(_), .. } | What::Free { .. } => {}
                What::Store { val, at: Val::Reg(at), .. } => {
                    out(val);
                    rooms.entry(*at).and_modify(|all| all.push(val));
                }
                _ => vals_of(one, &mut out),
            }
        }
        for one in &function.blocks {
            vals_at_end(&one.end, &mut |val| drop(if let Val::Reg(reg) = val { rooms.remove(reg) } else { None }));
        }
        let goes_back = function.blocks.iter().enumerate().any(|(at, one)| super::order::jumps(&one.end).iter().any(|one| one.to.at() <= at));
        Flags { made: made.collect(), rooms, params: function.params.iter().map(|one| one.0).collect(), goes_back, is_it }
    }

    /// Which file is this? Only if it's the same one in the whole function: an input, a number, or what one call has given.
    fn root(&self, val: &Val) -> Option<Val> {
        match val {
            Val::Num(..) => Some(val.clone()),
            Val::Reg(reg) if self.params.contains(reg) => Some(val.clone()),
            Val::Reg(reg) => match self.made.get(reg)? {
                What::Call { .. } if !self.goes_back => Some(val.clone()),
                What::Load { at: Val::Reg(room), .. } => match self.rooms.get(room)?[..] {
                    // What lies in there is never another variable
                    [Val::Reg(one)] if matches!(self.made.get(one), Some(What::Load { .. })) => None,
                    [one] => self.root(one),
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        }
    }

    /// All that goes into these flags has no `O_ASYNC`, or it was there before.
    fn are_kept(&self, how: &Val, file: &Val) -> bool {
        let (mut todo, mut seen) = (vec![how], FxHashSet::default());
        while let Some(val) = todo.pop() {
            let reg = match val {
                Val::Num(one, _) if one & O_ASYNC == 0 => continue,
                Val::Reg(reg) => reg,
                _ => return false,
            };
            if !seen.insert(*reg) {
                continue;
            }
            match self.made.get(reg) {
                Some(What::Math { op: Math::And, a, b: Val::Num(one, _), .. }) => todo.extend((one & O_ASYNC != 0).then_some(a)),
                Some(What::Math { op: Math::Or, a, b, .. }) => todo.extend([a, b]),
                Some(What::Turn { how: Turn::Cut | Turn::WiderU | Turn::WiderS, a, .. }) => todo.push(a),
                Some(What::Load { at: Val::Reg(room), .. }) if self.rooms.get(room).is_some_and(|all| !all.is_empty()) => todo.extend(&self.rooms[room]),
                Some(What::Call { who: Who::Known(name), args, .. })
                    if (self.is_it)(*name) && matches!(args.get(1), Some((Val::Num(F_GETFL, _), _))) && args.first().and_then(|one| self.root(&one.0)).as_ref() == Some(file) => {}
                _ => return false,
            }
        }
        true
    }
}

/// What these calls do, apart from their needs, is what their function does. Gives their names and those of the functions.
/// What `library.tsv` says, whoever else is in the project.
fn alone() -> &'static FxHashMap<Text, Outside> {
    static ALONE: OnceLock<FxHashMap<Text, Outside>> = OnceLock::new();
    ALONE.get_or_init(super::system::beside_calls)
}

/// What the function needs and this call can't, because somebody has looked at it here, and whether that has settled what was open about it.
pub fn ruled_out(base: &str, known: &Outside) -> (Needs, bool) {
    alone().get(base).map_or((Needs::NOTHING, false), |one| (one.needs.without(known.needs), one.open.is_some() && known.open.is_none()))
}

pub fn settle(units: &[Arc<Unit>], kept: &Kept, outside: &mut FxHashMap<Text, Outside>) -> Vec<(Text, Text)> {
    outside.insert(MORE_QUIET.into(), Outside::quiet());
    let mut found = vec![];
    let has = |mark: &str| kept.may_set_opterr || units.iter().flat_map(|one| &one.symbols).any(|one| *one.name == *mark);
    let (to_zero, to_others) = (has(TO_ZERO), has(TO_OTHERS));
    // `fopen@own`: nobody has followed what kind of stream that makes
    let has_own_streams = units.iter().flat_map(|one| &one.symbols).any(|one| one.is == Is::Elsewhere && one.name.split_once('@').is_some_and(|one| !one.1.starts_with("needs:") && is_opened_by(one.0)));
    for one in units.iter().flat_map(|one| &one.symbols) {
        let Some((name, all)) = one.name.split_once(NEEDS) else { continue };
        let Some(mut known) = outside.get(name).cloned() else { continue };
        known.needs = all.split(',').filter_map(Needs::word).fold(Needs::NOTHING, |all, one| all | one);
        if name == "syscall" {
            (known.open, known.calls) = (None, Calls::Nobody);
        }
        if all.ends_with(NO_SIGNAL) {
            known = alone().get(name).map_or(known.clone(), |one| Outside { needs: known.needs, ..one.clone() });
            if let Some(why) = kept.ends_by_cancel.as_ref().filter(|_| super::later::is_cancelled_at(name)) {
                known.open.get_or_insert_with(|| why.clone());
            }
        }
        if all.ends_with(ONLY_ERRORS) {
            known.runs = Runs::Inputs(&[2], &[]);
        }
        if kept.popens.is_some() && kept.exchanges && all.ends_with(STANDARD) {
            known.open.get_or_insert_with(|| "may wait for a program, because this project exchanges one of the standard streams".into());
        }
        if all.ends_with(&MAY_CHANGE[1..]) {
            known.open.get_or_insert_with(|| "whether it needs `clock` depends on a text that may change".into());
        }
        if let Some(why) = kept.popens.as_ref().filter(|_| has_own_streams && CLOSES.iter().any(|one| one.0 == name)) {
            known.open.get_or_insert_with(|| why.clone());
        }
        if to_others && all.ends_with(HUSHED) {
            known.open.get_or_insert_with(|| OPTERR.into());
        }
        outside.insert(one.name.clone(), known);
        found.push((one.name.clone(), name.into()));
    }
    // They say something if nobody has been there with a 0 before
    for name in GETOPT.iter().filter(|_| to_zero) {
        if let Some(one) = outside.get_mut(*name) {
            one.needs = Needs::word("arguments").unwrap_or_default() | Needs::word("environment").unwrap_or_default();
            one.open.get_or_insert_with(|| OPTERR.into());
        }
    }
    if let Some(why) = &kept.popens {
        for (name, _) in CLOSES {
            if let Some(one) = outside.get_mut(name) {
                one.open.get_or_insert_with(|| why.clone());
            }
        }
    }
    found.sort_unstable();
    found.dedup();
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_behind_a_percent_sign() {
        assert!(only_formats(b"%%Z %Hs Z %-d %02M %Ey %Od %z") && only_formats(b""));
        for one in ["%H %Z", "%-Z", "%EZ", "%%%s", "%c", "%Ec", "%X", "%+%Z", "%+", "%", "%:z", "%r"] {
            assert!(!only_formats(one.as_bytes()), "{one}");
        }
    }

    /// The header of this machine says which numbers these are.
    #[test]
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    fn the_numbers_are_right() {
        let mut code = String::from("#include <sys/syscall.h>\n#include <linux/futex.h>\n");
        let all = BY_NUMBER.iter().flat_map(|one| one.1).map(|one| (one, "SYS_")).chain([(&(FUTEX, "futex"), "SYS_")]);
        for ((number, name), begin) in all.chain(FUTEX_WAITS.iter().chain(FUTEX_GOES_ON).map(|one| (one, "FUTEX_"))) {
            code += &format!("_Static_assert({begin}{name} == {number}, \"{name}\");\n");
        }
        code += "#include <glob.h>\n_Static_assert(GLOB_TILDE == 1 << 12 && GLOB_TILDE_CHECK == 1 << 14 && GLOB_ALTDIRFUNC == 1 << 9, \"glob\");\n#include <fcntl.h>\n#include <ftw.h>\n_Static_assert(FTW_CHDIR == 4, \"nftw\");\n";
        for (number, name) in std::iter::zip(FCNTL_QUIET, "F_DUPFD F_GETFD F_SETFD F_GETFL F_GETLK F_SETLK F_SETLKW F_GETOWN F_GETSIG F_OFD_GETLK F_OFD_SETLK F_OFD_SETLKW F_GETLEASE F_DUPFD_CLOEXEC F_SETPIPE_SZ F_GETPIPE_SZ F_ADD_SEALS F_GET_SEALS".split(' ')) {
            code += &format!("_Static_assert({name} == {number} && F_GETFL == {F_GETFL} && F_SETFL == {F_SETFL} && O_ASYNC == {O_ASYNC}, \"{name}\");\n");
        }
        let mut ran = std::process::Command::new("clang").args(["-xc", "-fsyntax-only", "-D_GNU_SOURCE", "-"]).stdin(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().unwrap();
        std::io::Write::write_all(&mut ran.stdin.take().unwrap(), code.as_bytes()).unwrap();
        let ran = ran.wait_with_output().unwrap();
        assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
    }
}
