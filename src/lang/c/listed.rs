//! What the list for the project's own glibc says (`lang/lists.rs`), beside `library.tsv`: which kinds these needs have, and a few that nobody had written down there. It says nothing about what a function gives, writes or
//! keeps, so nothing else here looks at it, and it comes last. **It never takes a word away:** if the list needs less than `library.tsv`, that one counts as before.

use super::{calls, exact};
use crate::core::form::{Is, Kind, MORE_INPUTS, Step, SymId, Text, Unit, Val, What, Who};
use crate::core::sure;
use crate::core::words::Needs;
use crate::lang::{Outside, Writes};
use crate::lang::lists::{self, About, List, Named, Value};
use rustc_hash::FxHashMap;
use std::cell::OnceCell;
use std::sync::Arc;

/// What this very call needs, because of the constants in it: `open@kinds:files(read)`. People see what's in front of the `@`.
const KINDS: &str = "@kinds:";

/// Which glibc does a file get, if it's one that a list can be about? `ir`: says for which system it's compiled, and elsewhere, `O_CREAT` is another number. `macros`: what the compiler itself says about its library.
pub fn version(ir: &str, macros: &str) -> Option<Text> {
    let triple = ir.lines().take(10).find_map(|one| one.strip_prefix("target triple = \"")?.strip_suffix('"')).unwrap_or("");
    let of = |name: &str| macros.lines().find_map(|one| one.strip_prefix("#define ")?.strip_prefix(name)?.strip_prefix(' ')).and_then(|one| one.trim().parse::<u32>().ok());
    // uClibc says that it's a glibc, too
    let is_it = triple.starts_with("x86_64-") && triple.ends_with("-linux-gnu") && of("__UCLIBC__").is_none();
    Some(format!("{}.{}", of("__GLIBC__")?, of("__GLIBC_MINOR__")?).into()).filter(|_| is_it)
}

/// The list for the one version that all files of a program get. If one of them gets another one, or nobody knows which, there's none.
pub fn list_for<'a>(mut from: impl Iterator<Item = &'a Option<Text>>) -> Option<&'static List> {
    let first = from.next()?;
    lists::of(["C", "glibc", first.as_ref().filter(|_| from.all(|one| one == first))?])
}

/// What somebody does with a variable of the library stands in a step of its own, because nobody calls anything there.
const CHANGES: &str = "changed";

/// What the list says about the names in these units, and which of them are new ones for the same function.
pub fn settle(units: &mut [Arc<Unit>], list: &List, outside: &mut FxHashMap<Text, Outside>) -> (FxHashMap<Text, Needs>, Vec<(Text, Text)>) {
    let mut said = FxHashMap::default();
    for unit in units.iter_mut() {
        by_argument(unit, list, outside, &mut said);
        by_change(unit, list, outside);
    }
    // `flock@kinds:..` goes by what's known of `flock` itself, and not by what the list adds to that
    let (mut says, mut same, mut new) = (FxHashMap::default(), vec![], vec![]);
    for name in units.iter().flat_map(|one| &one.symbols).filter(|one| one.is == Is::Elsewhere).map(|one| &one.name) {
        let front = name.split_once(KINDS).map_or(&**name, |one| one.0);
        // Whoever isn't in `library.tsv` stays open. The list could say what it needs, but hardly any project calls one of those
        let (Some(base), Some(known)) = (base(front), outside.get(front).cloned()) else { continue };
        let (ruled_out, is_settled) = exact::ruled_out(base, &known);
        let of_this = || list.says(base, words_of(base, outside)).map(|one| one.with(known.needs | ruled_out, |_| Value::Unknown, |about, named| if about == About::Itself { Some(named.name == "read") } else { None }));
        let Some((needs, open)) = said.get(name).cloned().or_else(of_this) else { continue };
        says.insert(name.clone(), needs.without(ruled_out));
        let open = known.open.clone().or(open.filter(|_| !is_settled).map(|one| format!("`{base}`: {one}").into()));
        if *front != **name {
            same.push((name.clone(), base.into()));
        }
        if *front != **name || open != known.open {
            new.push((name.clone(), Outside { open, ..known }));
        }
    }
    outside.extend(new);
    (says, same)
}

/// Whatever these functions could need by the list, for whoever asks before `settle`.
pub fn at_most(units: &[Arc<Unit>], list: &List, outside: &FxHashMap<Text, Outside>) -> FxHashMap<Text, Needs> {
    let names = units.iter().flat_map(|one| &one.symbols).filter(|one| one.is == Is::Elsewhere).map(|one| &one.name);
    names.filter_map(|name| {
        let (base, known) = (base(name)?, outside.get(name)?);
        Some((name.clone(), list.says(base, words_of(base, outside))?.at_most().without(exact::ruled_out(base, known).0)))
    }).collect()
}

/// The words that `library.tsv` has for this function.
fn words_of(base: &str, outside: &FxHashMap<Text, Outside>) -> Needs {
    outside.get(base).map_or(Needs::NOTHING, |one| one.needs)
}

/// The function of the library, or none if somebody has found out that it may be another one: `free@either`.
fn base(front: &str) -> Option<&str> {
    match front.split_once('@') {
        None => Some(front),
        Some((base, _)) => front[base.len()..].starts_with(exact::NEEDS).then_some(base),
    }
}

/// So many ways to put the inputs of a call together get looked at.
const MANY_WAYS: usize = 64;

/// Calls that say by what they get what they need have a name of their own. `said`: what that is, by these names.
fn by_argument(unit: &mut Arc<Unit>, list: &List, outside: &FxHashMap<Text, Outside>, said: &mut FxHashMap<Text, (Needs, Option<String>)>) {
    let line = |name: &str| {
        let (base, known) = (base(name)?, outside.get(name)?);
        Some((list.says(base, words_of(base, outside)).filter(|one| one.is_by_argument())?, known.needs | exact::ruled_out(base, known).0))
    };
    let lines: Vec<Option<(lists::Line, Needs)>> = unit.symbols.iter().map(|one| line(&one.name).filter(|_| one.is == Is::Elsewhere)).collect();
    if lines.iter().all(Option::is_none) {
        return;
    }
    let mut found = vec![];
    for (function, one) in unit.functions.iter().enumerate() {
        // Only if somebody asks: most of them have everything in the call
        let known = OnceCell::new();
        let known = || known.get_or_init(|| sure::inputs(one, &|name| unit.symbols[name.at()].is != Is::Elsewhere, &|name| constants(unit, name)));
        for (block, one) in one.blocks.iter().enumerate() {
            // What stands behind a `...` is in a step of its own in front of the call
            let mut more: Option<(usize, &Vec<(Val, Kind)>)> = None;
            for (at, step) in one.steps.iter().enumerate() {
                let What::Call { who: Who::Known(name), args, .. } = &step.what else { continue };
                if unit.name(*name).starts_with(MORE_INPUTS) || unit.name(*name).starts_with(exact::MORE_QUIET) {
                    more = Some((at, args));
                    continue;
                }
                let more = more.take();
                let Some((line, today)) = &lines[name.at()] else { continue };
                let is_wide = unit.name(*name).starts_with("wcs");
                // Each of these comes along on some way. Empty: too many
                let place = |input: u8| {
                    let input = input as usize - 1;
                    if input < args.len() { Some((at, args, input)) } else { more.map(|one| (one.0, one.1, input - args.len())) }
                };
                // What lies there in a struct that this function has made itself
                let field = |input: u8, from: i64| {
                    let (step, _, input) = place(input)?;
                    known().rooms.get(&(block, step, input))?.iter().find(|one| one.0 == from && one.1 == Kind::Num(32)).map(|one| one.2)
                };
                let values = |input: u8| -> Vec<Value> {
                    let Some((step, all, input)) = place(input) else { return vec![Value::Unknown] };
                    let value = |one: &Val| match one {
                        Val::Num(one, bits) => Value::Number(*one, *bits as u32),
                        Val::Reg(_) => Value::Place,
                        // Nobody here reads a text of wide signs
                        Val::Sym(..) => calls::text(unit, one).filter(|_| !is_wide).map_or(Value::Place, Value::Text),
                        _ => Value::Unknown,
                    };
                    match all.get(input) {
                        Some((Val::Reg(_), _)) => known().values.get(&(block, step, input)).map_or(vec![Value::Unknown], |all| all.iter().map(|one| one.as_ref().map_or(Value::Unknown, value)).collect()),
                        Some((one, _)) => vec![value(one)],
                        None => vec![Value::Unknown],
                    }
                };
                let mut inputs: Vec<(u8, Vec<Value>)> = line.inputs().into_iter().map(|one| (one, values(one))).filter(|one| one.1 != [Value::Unknown]).collect();
                if inputs.iter().map(|one| one.1.len().max(1)).product::<usize>() > MANY_WAYS {
                    inputs.iter_mut().filter(|one| one.1.len() > 1).for_each(|one| one.1.clear());
                }
                let inputs = inputs;
                // With too many different ones it's as if nobody knew it: that covers all of them, but for a `?` that only counts if it's none of those that somebody knows
                let many = inputs.iter().find(|one| one.1.is_empty() && line.is_enough(one.0)).map(|one| format!("it gets too many different things as input {}, and nobody goes through all of them here", one.0));
                let way = |which: &[usize]| {
                    let value = |input: u8| inputs.iter().zip(which).find(|one| one.0.0 == input).and_then(|one| one.0.1.get(*one.1).cloned()).unwrap_or(Value::Unknown);
                    line.with(*today, value, |about, named| asks(about, named, value, field, unit.name(*name)))
                };
                let each = |at: usize| 0..inputs[at].1.len().max(1);
                let ways = (0..inputs.len()).fold(vec![vec![]], |ways: Vec<Vec<usize>>, one| ways.iter().flat_map(|way| each(one).map(|at| [&way[..], &[at]].concat())).collect());
                let all: Vec<(Vec<usize>, (Needs, Option<String>))> = ways.into_iter().map(|one| { let said = way(&one); (one, said) }).collect();
                // Nobody knows which of them come together. But each of them comes along on some way, and what it needs with all that the others could be, that's sure
                let always = |those: &dyn Fn(&[usize]) -> bool| all.iter().filter(|one| those(&one.0)).map(|one| one.1.0).reduce(Needs::within).unwrap_or(Needs::NOTHING);
                let sure = (0..inputs.len()).flat_map(|one| each(one).map(move |at| (one, at))).map(|(one, at)| always(&|way| way[one] == at)).fold(always(&|_| true), |sum, one| sum | one);
                let most = all.iter().fold(Needs::NOTHING, |sum, one| sum | one.1.0);
                let differ = (!sure.has(most)).then(|| "several of its inputs may be different things, and nobody knows here which ones come together".to_string());
                let (needs, open) = (most.within(sure), all.into_iter().find_map(|one| one.1.1).or(differ).or(many));
                let kinds = needs.kinds();
                let new = format!("{}{KINDS}{}{}", unit.name(*name), if kinds.is_empty() { "-".into() } else { kinds.join(" ") }, open.as_ref().map(|one| format!(" open: {one}")).unwrap_or_default());
                said.insert(new.as_str().into(), (needs, open));
                found.push((function, block, at, new));
            }
        }
    }
    if found.is_empty() {
        return;
    }
    let unit = Arc::make_mut(unit);
    for (function, block, at, new) in found {
        let new = unit.symbol(&new);
        if let What::Call { who: Who::Known(name), .. } = &mut unit.functions[function].blocks[block].steps[at].what {
            *name = new;
        }
    }
}

/// Fields that the lists ask about: at which byte they begin, and the number. All of them have 32 bits. The others lie in structs of functions with `__nonnull`, and what asks about that in front of the call has the address as well.
const FIELDS: &[(&str, i64, u64)] = &[
    ("events=EPOLLWAKEUP", 0, 1 << 29), ("sigev_notify=SIGEV_SIGNAL", 12, 0), ("sigev_notify=SIGEV_NONE", 12, 1), ("sigev_notify=SIGEV_THREAD", 12, 2), ("sigev_notify=SIGEV_THREAD_ID", 12, 4),
];

/// The numbers in something that nobody can change: `struct epoll_event one = {.events = EPOLLIN};` gets copied from there.
fn constants(unit: &Unit, name: SymId) -> sure::Parts {
    let parts = unit.globals.iter().filter(|one| one.symbol == name && one.is_constant).flat_map(|one| &one.parts);
    parts.filter_map(|(at, val, kind)| if let (Val::Num(one, _), Kind::Num(..=64)) = (val, kind) { Some((i64::try_from(*at).ok()?, kind.clone(), u64::try_from(*one).ok()?)) } else { None }).collect()
}

/// What a test asks that needs more than a constant. `None`: nobody here can tell.
fn asks(about: About, named: &Named, value: impl Fn(u8) -> Value, field: impl Fn(u8, i64) -> Option<u64>, name: &str) -> Option<bool> {
    let About::Input(input) = about else { return None };
    match (named.name, value(input)) {
        ("converts", Value::Text(text)) => Some(converts(&text, named.value)),
        ("from_getfl", _) if name.ends_with(exact::NO_SIGNAL) => Some(true),
        // All of these come from somewhere else, and not from a constant
        ("made_here" | "opened_here" | "mapped_here" | "standard_stream" | "own_number" | "zero_time" | "from_getfl", Value::Number(..)) => Some(false),
        // There's no struct at all
        ("field_is" | "field_has", Value::Number(0, _)) => Some(false),
        ("field_is", Value::Place) => FIELDS.iter().find(|one| one.0 == named.value).and_then(|one| Some(field(input, one.1)? == one.2)),
        ("field_has", Value::Place) => FIELDS.iter().find(|one| one.0 == named.value).and_then(|one| Some(field(input, one.1)? & one.2 == one.2)),
        _ => None,
    }
}

/// `stdout = mine;`: nobody calls anything there, and it still needs something. So a call that does nothing stands in front of it, under the name of the variable.
fn by_change(unit: &mut Arc<Unit>, list: &List, outside: &mut FxHashMap<Text, Outside>) {
    let of = |name: &Text| {
        let line = list.says(name, words_of(name, outside)).filter(|one| one.is_about_itself() && outside.contains_key(name))?;
        Some(line.with(Needs::NOTHING, |_| Value::Unknown, |_, named| Some(named.name == CHANGES)).0)
    };
    let changes: Vec<Option<Needs>> = unit.symbols.iter().map(|one| of(&one.name).filter(|_| one.is == Is::Elsewhere)).collect();
    let is_one = |step: &Step| if let What::Store { at: Val::Sym(name, _), .. } = &step.what { changes[name.at()].map(|one| (*name, one)) } else { None };
    if changes.iter().all(Option::is_none) || !unit.functions.iter().flat_map(|one| &one.blocks).flat_map(|one| &one.steps).any(|one| is_one(one).is_some()) {
        return;
    }
    let unit = Arc::make_mut(unit);
    for function in 0..unit.functions.len() {
        for block in 0..unit.functions[function].blocks.len() {
            for at in (0..unit.functions[function].blocks[block].steps.len()).rev() {
                let step = &unit.functions[function].blocks[block].steps[at];
                let Some((name, needs)) = is_one(step) else { continue };
                let (place, new) = (step.place, format!("{}@{CHANGES}", unit.name(name)));
                outside.entry(new.as_str().into()).or_insert_with(|| Outside { needs, writes: Writes::Nothing, ..Outside::quiet() });
                let what = What::Call { to: None, kind: Kind::Nothing, who: Who::Known(unit.symbol(&new)), args: vec![], if_crash: None };
                unit.functions[function].blocks[block].steps.insert(at, Step { place, what });
            }
        }
    }
}

/// Does this text for `strftime` have one of these letters behind a `%`?
fn converts(text: &[u8], letters: &str) -> bool {
    let mut rest = text;
    while let Some(at) = rest.iter().position(|one| *one == b'%') {
        rest = &rest[at + 1..];
        let Some(at) = rest.iter().position(|one| !matches!(one, b'_' | b'-' | b'^' | b'#' | b'+' | b'E' | b'O' | b'0'..=b'9')) else { return false };
        if letters.as_bytes().contains(&rest[at]) {
            return true;
        }
        // `%+%Z`: where nobody knows a `+`, the next one begins behind it
        rest = &rest[if rest[at] == b'%' && at > 0 { at } else { at + 1 }..];
    }
    false
}

#[cfg(test)]
mod tests {
    use super::super::build;
    use super::super::tests::{TempDir, check_one, check_proj};
    use super::*;
    use crate::core::answer::Answer;
    use crate::core::check::answers_with;
    use crate::core::saved::Saved;

    const HERE: &str = "target triple = \"x86_64-unknown-linux-gnu\"";

    /// Which glibc this machine has.
    fn here() -> Option<Text> {
        static HERE: std::sync::OnceLock<Option<Text>> = std::sync::OnceLock::new();
        let ask = || {
            let tmp = TempDir::new("listed-here");
            let order = build::Order { file: tmp.0.join("a.c"), folder: tmp.0.clone(), options: Default::default(), sometimes: vec![] };
            version(self::HERE, &build::macros_of_library(&order, 0, &tmp.0)?).filter(|_| cfg!(all(target_os = "linux", target_arch = "x86_64")))
        };
        HERE.get_or_init(ask).clone()
    }

    /// There has to be a list for that one. Elsewhere, there's nothing to see.
    fn has_list() -> bool {
        let has = here().is_some_and(|one| lists::of(["C", "glibc", &one]).is_some());
        if !has {
            eprintln!("C's lists: SKIPPED, there's none for the C library on this machine");
        }
        has
    }

    const HEAD: &str = "#define _GNU_SOURCE\n#include <dirent.h>\n#include <fcntl.h>\n#include <fnmatch.h>\n#include <errno.h>\n#include <getopt.h>\n#include <grp.h>\n#include <iconv.h>\n#include <locale.h>\n#include <netinet/in.h>\n#include <netdb.h>\n#include <netinet/tcp.h>\n#include <pthread.h>\n#include <semaphore.h>\n#include <spawn.h>\n#include <stdio.h>\n#include <stdlib.h>\n#include <string.h>\n#include <sys/epoll.h>\n#include <sys/file.h>\n#include <sys/ioctl.h>\n#include <sys/mman.h>\n#include <sys/prctl.h>\n#include <sys/resource.h>\n#include <sys/signalfd.h>\n#include <sys/socket.h>\n#include <sys/syscall.h>\n#include <sys/wait.h>\n#include <syslog.h>\n#include <termios.h>\n#include <time.h>\n#include <unistd.h>\n#include <wchar.h>\n";

    fn shown(one: &Answer) -> String {
        format!("{} | {}{}{}", one.needs.words().collect::<Vec<_>>().join(" "), one.needs.kinds().join(" "), if one.open.is_some() { " | open" } else { "" }, one.promise().map(|one| format!(" | {one}")).unwrap_or_default())
    }

    /// Each line is a function with its answer behind it.
    fn are(tag: &str, all: &[(&str, &str)]) {
        let (look, answers) = check_one(tag, &all.iter().fold(HEAD.to_string(), |code, one| code + one.0 + "\n"));
        assert!(look.troubles.is_empty(), "{:?}", look.troubles);
        let mut last = HEAD.lines().count() as u32;
        let wrong: Vec<String> = all.iter().filter_map(|(code, right)| {
            last += code.lines().count() as u32;
            let said = answers.iter().filter(|one| one.last == last).map(shown).collect::<Vec<_>>().join("; ");
            (said != *right).then(|| format!("{code}\n    {said}\n    and not {right}"))
        }).collect();
        assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
    }

    #[test]
    fn a_constant_says_which_kind_it_is() {
        if !has_list() {
            return;
        }
        are("listed-kinds", &[
            ("int a1(const char *p) { return open(p, O_RDONLY); }", "files | files(read)"),
            ("int a2(const char *p) { return open(p, O_WRONLY | O_CREAT, 0600); }", "files | files(write)"),
            ("int a3(const char *p, int how) { return open(p, how); }", "files | files(look) files(read) files(write)"),
            ("long a4(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec; }", "clock | clock(time)"),
            // It may be the clock of another program, and it counts for whoever asked for that one
            ("long a5(clockid_t id) { struct timespec t; clock_gettime(id, &t); return t.tv_sec; }", "clock | clock(time)"),
            ("int a9(pid_t p, clockid_t *id) { return clock_getcpuclockid(p, id); }", " |  | open"),
            ("long a6(int n) { return sysconf(n); }", "computer | computer(read) process(look) | open"),
            ("long a7(void) { return sysconf(_SC_PAGESIZE); }", "computer | computer(read)"),
            ("FILE *a8(const char *p) { return fopen(p, \"r\"); }", "files | files(read)"),
        ]);
    }

    /// Each line that fits counts, and no other one. `TCSADRAIN` changes the terminal and waits.
    #[test]
    fn all_that_fits_adds_up() {
        if !has_list() {
            return;
        }
        are("listed-sums", &[
            ("// holds: uses terminal\nint a(int f, struct termios *t) { return tcsetattr(f, TCSANOW, t); }", "terminal | terminal(change) | kept"),
            ("// holds: uses terminal\nint b(int f, struct termios *t) { return tcsetattr(f, TCSADRAIN, t); }", "terminal waits | terminal(change) waits(others) | broken"),
            ("int a1(int f, struct termios *t) { return tcsetattr(f, TCSADRAIN, t); }", "terminal waits | terminal(change) waits(others)"),
            ("int a2(int f, int how, struct termios *t) { return tcsetattr(f, how, t); }", "terminal | terminal(change) | open"),
            ("int a3(int f) { return flock(f, LOCK_EX); }", "files waits | files(lock) waits(others)"),
            ("int a4(int f) { return flock(f, LOCK_EX | LOCK_NB); }", "files | files(lock)"),
            ("int a5(FILE *f) { return fflush(f); }", "open | handle(look) handle(write)"),
            ("int a6(void) { return fflush(NULL); }", "prints | prints(err) prints(out)"),
            ("int a7(int f, int *v) { return setsockopt(f, IPPROTO_TCP, TCP_NODELAY, v, sizeof *v); }", "network | "),
            ("void *a8(size_t n, int f) { return mmap(NULL, n, PROT_READ, MAP_PRIVATE, f, 0); }", "files | files(read)"),
            ("void *a9(size_t n, int f) { return mmap(NULL, n, PROT_READ | PROT_WRITE, MAP_SHARED, f, 0); }", "files | files(read) files(write)"),
            ("void *a10(size_t n) { return mmap(NULL, n, PROT_READ, MAP_SHARED | MAP_ANONYMOUS, -1, 0); }", "files programs | files programs(talk)"),
            ("void *a11(size_t n, int f, int how) { return mmap(NULL, n, PROT_READ, how, f, 0); }", "files | files(read) | open"),
            ("void *a12(size_t n) { return mmap(NULL, n, PROT_READ, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0); }", "files | "),
            ("int a13(int p, int *s) { return wait4(p, s, 0, NULL); }", "programs waits | programs(talk) waits(others)"),
            ("int a15(timer_t *t) { return timer_create(CLOCK_REALTIME, NULL, t); }", "clock process | clock process(signals)"),
            ("int a16(timer_t *t, struct sigevent *e) { return timer_create(CLOCK_REALTIME, e, t); }", "clock |  | open"),
            ("int a17(int f, struct epoll_event *e) { return epoll_wait(f, e, 1, -1); }", "waits open | handle(look) waits(others)"),
            ("int a14(int p, int *s, struct rusage *r) { return wait4(p, s, 0, r); }", "programs waits | programs(look) programs(talk) waits(others) | open"),
            ("int a18(int p, int *s) { struct rusage r; return wait4(p, s, 0, &r) + r.ru_nswap; }", "clock programs waits | clock(time) programs(look) programs(talk) waits(others)"),
        ]);
    }

    /// What a thing is set up to do stands where somebody sets it up. A false alarm in what everybody calls would cost more than the list brings.
    #[test]
    fn what_everybody_calls_stays_as_it_was() {
        if !has_list() {
            return;
        }
        are("listed-everyday", &[
            ("int b1(pthread_cond_t *c) { return pthread_cond_signal(c); }", " | "),
            ("int b13(sem_t *s) { return sem_post(s) + sem_trywait(s); }", " | "),
            ("int b14(sem_t *s) { return sem_init(s, 1, 1); }", "programs | programs(talk)"),
            ("int b15(sem_t *s, int shared) { return sem_init(s, shared, 1); }", " |  | open"),
            ("int b2(pthread_mutex_t *m, pthread_mutexattr_t *a) { return pthread_mutex_init(m, a); }", " | "),
            ("int b3(pthread_mutexattr_t *a) { return pthread_mutexattr_setpshared(a, PTHREAD_PROCESS_SHARED); }", "programs | programs(talk)"),
            ("int b4(DIR *d) { return closedir(d); }", "open | "),
            ("int b5(const char *p, const char *s) { return fnmatch(p, s, 0); }", " | "),
            ("int b6(int e, int f, struct epoll_event *v) { return epoll_ctl(e, EPOLL_CTL_ADD, f, v); }", "open | handle(look)"),
            ("int b7(int n, char **v) { opterr = 0; return getopt(n, v, \"ab\"); }", "environment arguments | arguments environment(read)"),
            ("void b11(FILE *f) { stderr = f; }\nint b10(const char *a) { return fputs(a, stderr); }", "prints | "),
            ("int b12(const struct sockaddr *a, char *to) { return getnameinfo(a, sizeof *a, to, 9, 0, 0, 0); }", "network | network(look)"),
            ("void b8(void) { openlog(\"a\", 0, LOG_USER); }", "prints | "),
            ("int b9(pid_t *p, posix_spawn_file_actions_t *f, char **a) { return posix_spawn(p, \"/bin/ls\", f, 0, a, a); }", "programs | programs(start)"),
        ]);
    }

    /// **A need that comes only from not knowing makes it undecided**, and neither kept nor broken. What every case needs counts as always. All of these were `kept` or `broken` once.
    #[test]
    fn what_nobody_knows_is_undecided() {
        if !has_list() {
            return;
        }
        are("listed-unknown", &[
            ("// holds: uses files\nint a1(int f, unsigned long how, void *t) { return ioctl(f, how, t); }", "open | handle(look) | open | open"),
            ("// holds: uses terminal, open\nint a2(int f, struct termios *t) { return ioctl(f, TCSETS, t); }", "terminal open | open terminal(change) | kept"),
            ("// holds: uses open\nint a3(int f, struct termios *t) { return ioctl(f, TCSETS, t); }", "terminal open | open terminal(change) | broken"),
            ("// holds: uses files\nint a4(int f, int how, long with) { return fcntl(f, how, with); }", "open | handle(look) | open | open"),
            ("// holds: uses files\nint a5(int f) { return fcntl(f, F_GETFL); }", "open | handle(look) | kept"),
            ("// holds: uses files\nint a6(int f, int how) { return fcntl(f, F_SETFL, how); }", "open | handle(look) | open | open"),
            ("// holds: uses process\nint a7(int how, unsigned long with) { return prctl(how, with, 0, 0, 0); }", "process | process(look) process(settings) process(signals) threads(settings) | open | open"),
            ("// holds: uses process\nint a8(void) { return prctl(PR_SET_NAME, \"a\", 0, 0, 0); }", "process | threads(settings) | kept"),
            ("// holds: uses files\nint b1(int f, int how) { return flock(f, how); }", "files | files(lock) | open | open"),
            ("// holds: uses files, waits\nint b2(int f, int how) { return flock(f, how); }", "files | files(lock) | open | open"),
            ("// holds: uses nothing\nint b3(int f, int how) { return flock(f, how); }", "files | files(lock) | open | broken"),
            ("// holds: uses terminal\nint b4(int f, int how, struct termios *t) { return tcsetattr(f, how, t); }", "terminal | terminal(change) | open | open"),
            ("// holds: uses network\nint b5(int s, int how, int *v) { return setsockopt(s, IPPROTO_IP, how, v, sizeof *v); }", "network | network(listen) | open | open"),
            ("// holds: uses network\nint b6(int s, int *v) { return setsockopt(s, IPPROTO_TCP, TCP_NODELAY, v, sizeof *v); }", "network |  | kept"),
            ("// holds: uses nothing\nint b7(void *at, size_t n, int how) { return madvise(at, n, how); }", " |  | open | open"),
            ("// holds: uses nothing\nint b8(void *at, size_t n) { return madvise(at, n, MADV_DONTNEED); }", " |  | kept"),
            ("// holds: uses nothing\nint b9(void *at, size_t n) { return madvise(at, n, MADV_HWPOISON); }", "computer | computer(change) | broken"),
        ]);
        let (_, answers) = check_one("listed-why", &format!("{HEAD}int a(int f, int how) {{ return flock(f, how); }}\n"));
        assert_eq!(answers[0].open.as_deref(), Some("`flock`: nobody knows here what it gets as input 2, and with some of them, it needs `waits`"));
    }

    /// Nothing that somebody has found out about one input takes away what another one needs.
    #[test]
    fn one_input_takes_nothing_from_another() {
        if !has_list() {
            return;
        }
        are("listed-others", &[
            ("// holds: uses programs\nint a1(int p, int *s, struct rusage *r) { return wait4(p, s, WNOHANG, r); }", "programs | programs(look) programs(talk) | open | open"),
            ("// holds: uses programs\nint a2(int p, int *s) { return wait4(p, s, WNOHANG, NULL); }", "programs | programs(talk) | kept"),
            ("// holds: uses programs\nint a3(int *s) { struct rusage r; return wait3(s, WNOHANG, &r) + r.ru_nswap; }", "clock programs | clock(time) programs(look) programs(talk) | broken"),
            ("// holds: uses files\nint a4(int e, struct epoll_event *v) { sigset_t m; sigemptyset(&m); return epoll_pwait(e, v, 1, 0, &m); }", "process open | handle(look) process(signals) | broken"),
            ("// holds: uses files\nint a5(int e, struct epoll_event *v) { return epoll_pwait(e, v, 1, 0, NULL); }", "open | handle(look) | kept"),
            ("// holds: uses files\nint a6(int f, struct flock *l) { return fcntl(f, F_SETLKW, l); }", "files waits | files(lock) waits(others) | broken"),
            ("// holds: uses files\nint a7(int f, struct flock *l) { return fcntl(f, F_SETLK, l); }", "files | files(lock) | kept"),
            ("// holds: uses nothing\nint a8(const sigset_t *m) { return signalfd(-1, m, 0); }", "process | process(signals) | broken"),
            ("// holds: uses process\nint a9(const sigset_t *m) { return signalfd(-1, m, 0); }", "process | process(signals) | kept"),
        ]);
    }

    /// What stands in a variable of its own is as good as what stands in the call. If it may be one of several, all of them count.
    #[test]
    fn a_variable_of_its_own_is_no_secret() {
        if !has_list() {
            return;
        }
        let many = (1..18).map(|one| format!("case {one}: how = {}; break; ", 100 + one)).collect::<String>();
        let many = format!("// holds: uses files\nint c1(int f, int a) {{ int how = 0; switch (a) {{ {many}}} return flock(f, how); }}");
        let nine = |what: &str, first: &str, last: &str| (1..8).map(|one| format!("case {one}: {what} = {first} | {}; break; ", one << 20)).collect::<String>() + &format!("case 8: {what} = {last}; break; default: {what} = {first};");
        let both = format!("// holds: uses files\nvoid *c7(size_t n, int f, int a, int b) {{ int p, how; switch (a) {{ {} }} switch (b) {{ {} }} return mmap(NULL, n, p, how, f, 0); }}", nine("p", "PROT_READ", "PROT_WRITE"), nine("how", "MAP_PRIVATE", "MAP_SHARED | MAP_ANONYMOUS"));
        let streams = (1..18).map(|one| format!("case {one}: f = (FILE *){}L; break; ", 16 * one)).collect::<String>();
        let streams = format!("// holds: uses files\nint c6(FILE *f, int a) {{ switch (a) {{ case 0: f = NULL; break; {streams}}} return fflush(f); }}");
        are("listed-variables", &[
            ("// holds: uses files\nvoid *a1(size_t n) { int how = MAP_PRIVATE; how |= MAP_ANONYMOUS; return mmap(NULL, n, PROT_READ, how, -1, 0); }", "files |  | kept"),
            ("// holds: uses files\nvoid *a2(size_t n) { int how = MAP_SHARED; how |= MAP_ANONYMOUS; return mmap(NULL, n, PROT_READ, how, -1, 0); }", "files programs | files programs(talk) | broken"),
            ("// holds: uses files\nint a3(int f) { int how = LOCK_EX; how |= LOCK_NB; return flock(f, how); }", "files | files(lock) | kept"),
            ("// holds: uses files\nint a4(int f, int now) { int how = LOCK_EX; if (now) how |= LOCK_NB; return flock(f, how); }", "files waits | files(lock) waits(others) | broken"),
            ("// holds: uses files\nint a5(int f, int all) { return flock(f, (all ? LOCK_SH : LOCK_EX) | LOCK_NB); }", "files | files(lock) | kept"),
            ("// holds: uses terminal\nint a6(int f, struct termios *t) { int how = TCSANOW; return tcsetattr(f, how, t); }", "terminal | terminal(change) | kept"),
            ("// holds: uses files\nint a7(const char *p, int w) { int how = O_RDONLY; if (w) how = O_WRONLY | O_CREAT; return open(p, how, 0600); }", "files | files(read) files(write) | kept"),
            ("int a8(int f, int a) { int how; switch (a) { case 0: how = F_GETFD; break; case 1: how = F_GETFL; break; default: how = F_SETLK; } return fcntl(f, how, 0); }", "files | files(lock)"),
            // In a loop, it's another one the second time
            ("// holds: uses files\nint a9(int f, int n) { int how = LOCK_UN, all = 0; for (int i = 0; i < n; i++) { all += flock(f, how); how = LOCK_SH; } return all; }", "files waits | files(lock) waits(others) | broken"),
            ("// holds: uses files\nint b1(int f, int n) { int how = LOCK_UN, all = 0; for (int i = 0; i < n; i++) { all += flock(f, how); how = LOCK_SH | LOCK_NB; } return all; }", "files | files(lock) | kept"),
            // Somebody else may change it
            ("// holds: uses files\nint b2(int f, void (*change)(int *)) { int how = LOCK_UN; change(&how); return flock(f, how); }", "files | files(lock) | open | open"),
            ("// holds: uses files\nint b3(int f, int how) { if (!how) how = LOCK_UN; return flock(f, how); }", "files | files(lock) | open | open"),
            ("// holds: uses files\nint b4(int f, int how) { if (how) how = LOCK_SH; return flock(f, how); }", "files waits | files(lock) waits(others) | open | broken"),
            (&many, "files | files(lock) | open | open"),
            // `gzopen` of zlib: it may be any of 20, and that's no more than what nobody knows
            ("// holds: uses files\nint c5(const char *p, const char *how) { int all = 0; for (; *how; how++) switch (*how) { case 'e': all |= O_CLOEXEC; break; case 'n': all |= O_NONBLOCK; break; case 'x': all |= O_EXCL; break; case 't': all |= O_TRUNC; break; case 'w': all |= O_WRONLY; } return open(p, all); }", "files | files(look) files(read) files(write) | kept"),
            // But with a stream, one of them may be `NULL`, and that's more
            (&streams, "open | handle(look) handle(write) | open | open"),
            // Nine times nine are too many to go through
            (&both, "files | files(read) files(write) | open | open"),
            // Both may be one of two, and nobody knows which ones come together
            ("// holds: uses files\nvoid *c2(size_t n, int f, int w, int s) { int p = w ? PROT_READ | PROT_WRITE : PROT_READ, how = s ? MAP_SHARED : MAP_PRIVATE; return mmap(NULL, n, p, how, f, 0); }", "files | files(read) files(write) | kept"),
// But it's shared with somebody on one of them, whatever the other input is
            ("// holds: uses files\nvoid *c3(size_t n, int f, int w, int s) { int p = w ? PROT_WRITE : PROT_READ, how = s ? MAP_SHARED | MAP_ANONYMOUS : MAP_PRIVATE; return mmap(NULL, n, p, how, f, 0); }", "files programs | files(read) programs(talk) | broken"),
            ("int c4(int s, int a, int b, int *v) { int at = a ? IPPROTO_IP : IPPROTO_TCP, how = b ? 64 : 1; return setsockopt(s, at, how, v, sizeof *v); }", "network |  | open"),
        ]);
    }

    /// A handle that comes from outside is whatever is behind it, and the word for it says that. Only one that's known says more.
    #[test]
    fn a_handle_from_outside_stays_decided() {
        if !has_list() {
            return;
        }
        are("listed-handles", &[
            ("// holds: uses files\nint a1(FILE *f) { return fflush(f); }", "open | handle(look) handle(write) | kept"),
            ("// holds: uses files\nint a2(int all, FILE *f) { return fflush(all ? NULL : f); }", "prints | prints(err) prints(out) | broken"),
            ("// holds: uses files\nint a3(int all, FILE *f) { if (all) f = NULL; return fflush(f); }", "prints | prints(err) prints(out) | broken"),
            ("// holds: uses files\nint a4(int f) { return close(f); }", "open | handle(look) | kept"),
            ("// holds: uses files\nint a5(int std, int f) { return close(std ? 1 : f); }", "process open | handle(look) process(settings) | broken"),
            ("// holds: uses files\nint a6(int f) { return close_range(f, ~0U, 0); }", "open | handle(look) | kept"),
            ("// holds: uses files\nvoid a7(int f) { closefrom(f); }", "open | handle(look) | kept"),
            ("// holds: uses files\nint a8(const char *s, FILE *f) { return fputs(s, f); }", "open | handle(write) | kept"),
            ("// holds: uses files\nFILE *a9(const char *p, const char *how) { return fopen(p, how); }", "files | files(read) files(write) | kept"),
            // Other letters come out of files that the environment names, and that's no code of somebody else
            ("// holds: uses files\nFILE *b1(const char *p) { return fopen(p, \"r,ccs=UTF-8\"); }", "environment files | environment(read) files(read) | broken"),
            ("// holds: uses environment, files\nFILE *b2(const char *p) { return fopen(p, \"r,ccs=UTF-8\"); }", "environment files | environment(read) files(read) | kept"),
            ("// holds: uses environment\niconv_t b3(const char *a, const char *b) { return iconv_open(a, b); }", "environment files | environment(read) files(read) | broken"),
            ("// holds: uses environment, files\niconv_t b4(const char *a, const char *b) { return iconv_open(a, b); }", "environment files | environment(read) files(read) | kept"),
            // Whoever asks about a lock changes nothing. Whoever takes one or gives it back, others notice
            ("// holds: uses open\nint d1(int f, struct flock *l) { return fcntl(f, F_GETLK, l); }", "open | handle(look) | kept"),
            ("// holds: uses nothing\nint d2(int f, struct flock *l) { return fcntl(f, F_GETLK, l); }", "open | handle(look) | broken"),
            ("// holds: uses open\nint d3(int f, struct flock *l) { return fcntl(f, F_OFD_GETLK, l); }", "open | handle(look) | kept"),
            ("// holds: uses open\nint d4(int f) { return fcntl(f, F_GETLEASE); }", "open | handle(look) | kept"),
            ("// holds: uses open\nint d5(int f) { return lockf(f, F_TEST, 0); }", "open | handle(look) | kept"),
            ("// holds: uses open\nint d6(int f, struct flock *l) { return fcntl(f, F_SETLK, l); }", "files | files(lock) | broken"),
            ("// holds: uses open\nint d7(int f, struct flock *l) { return fcntl(f, F_SETLKW, l); }", "files waits | files(lock) waits(others) | broken"),
            ("// holds: uses open\nint d8(int f) { return lockf(f, F_TLOCK, 0); }", "files | files(lock) | broken"),
            // A timer is no open file, and neither is a place in memory
            ("// holds: uses clock\nint c1(timer_t t, struct itimerspec *v) { return timer_settime(t, 0, v, 0); }", "clock |  | kept"),
            ("// holds: uses nothing\nint c2(timer_t t, struct itimerspec *v) { return timer_settime(t, 0, v, 0); }", "clock |  | broken"),
            ("// holds: uses clock\nint c3(timer_t t) { return timer_delete(t); }", "clock |  | kept"),
        ]);
    }

    /// Small things that the lists say, and that got lost on the way here.
    #[test]
    fn what_else_counts() {
        if !has_list() {
            return;
        }
        are("listed-else", &[
            ("// holds: uses prints\nvoid a1(FILE *f) { stdout = f; }", "prints process | prints process(settings) | broken"),
            ("// holds: uses keyboard, process\nvoid a2(FILE *f) { stdin = f; }", "keyboard process | keyboard process(settings) | kept"),
            ("// holds: uses arguments\nvoid a3(char *s) { program_invocation_name = s; }", "arguments process | arguments process(settings) | broken"),
            ("// holds: uses arguments\nchar *a4(void) { return program_invocation_name; }", "arguments | arguments | kept"),
            ("// holds: uses prints\nint a5(const char *s) { return fputs(s, stdout); }", "prints |  | kept"),
            ("size_t b1(char *b, size_t n, struct tm *t) { return strftime(b, n, \"%+%Z\", t); }", "clock | clock(zone)"),
            ("size_t b2(char *b, size_t n, struct tm *t) { return strftime(b, n, \"%Y\", t); }", " | "),
            ("size_t b3(wchar_t *b, size_t n, struct tm *t) { return wcsftime(b, n, L\"%Z\", t); }", "clock | clock(zone)"),
            ("// holds: uses nothing\nint c1(const char *s) { return fnmatch(\"[^a]\", s, 0); }", "environment | environment(read) | broken"),
            ("// holds: uses nothing\nint c2(const char *s) { return fnmatch(\"[!a]\", s, 0); }", " |  | kept"),
            // What somebody has looked at stays decided
            ("long b5(int *u) { return syscall(SYS_futex, u, 3, 1, 1, u, 0); }", " | "),
            ("int b6(int f) { return fcntl(f, F_SETFL, O_ASYNC); }", "process open | handle(look) process(signals)"),
            ("int b7(int f) { int how = O_ASYNC; return fcntl(f, F_SETFL, how); }", "process open | handle(look) process(signals)"),
            ("// holds: uses nothing\nint c3(int *o) { return pthread_setcancelstate(PTHREAD_CANCEL_DISABLE, o); }", "threads | threads(settings) | broken"),
            ("// holds: uses threads\nint c4(int *o) { return pthread_setcancelstate(PTHREAD_CANCEL_DISABLE, o); }", "threads | threads(settings) | kept"),
        ]);
    }

    /// What lies in a struct that the function has just filled itself is no secret either.
    #[test]
    fn a_struct_of_its_own_is_no_secret() {
        if !has_list() {
            return;
        }
        are("listed-structs", &[
            ("// holds: uses files\nint a1(int e, int f) { struct epoll_event v = {.events = EPOLLIN | EPOLLWAKEUP}; return epoll_ctl(e, EPOLL_CTL_ADD, f, &v); }", "computer open | computer(change) handle(look) | broken"),
            ("// holds: uses files\nint a2(int e, int f) { struct epoll_event v = {.events = EPOLLIN | EPOLLET}; return epoll_ctl(e, EPOLL_CTL_ADD, f, &v); }", "open | handle(look) | kept"),
            ("// holds: uses files\nint a3(int e, int f) { struct epoll_event v; v.events = EPOLLIN | EPOLLWAKEUP; v.data.fd = f; return epoll_ctl(e, EPOLL_CTL_MOD, f, &v); }", "computer open | computer(change) handle(look) | broken"),
            ("// holds: uses files\nint a4(int e, int f) { struct epoll_event v; v.events = EPOLLIN | EPOLLWAKEUP; v.events = EPOLLIN; v.data.fd = f; return epoll_ctl(e, EPOLL_CTL_MOD, f, &v); }", "open | handle(look) | kept"),
            // Every server with a loop has this one
            ("// holds: uses files\nint a5(int e, int f, unsigned how) { struct epoll_event v = {.events = how, .data.fd = f}; return epoll_ctl(e, EPOLL_CTL_ADD, f, &v); }", "open | handle(look) | kept"),
            ("// holds: uses files\nint a6(int e, int f) { struct epoll_event v = {.events = EPOLLWAKEUP}; return epoll_ctl(e, EPOLL_CTL_DEL, f, &v); }", "open | handle(look) | kept"),
// A timer may call a function of the project, and whether it does stays open as before
            ("// holds: uses clock\nint b1(timer_t *t) { struct sigevent e = {.sigev_notify = SIGEV_THREAD_ID, .sigev_signo = 10}; return timer_create(CLOCK_MONOTONIC, &e, t); }", "clock process | clock process(signals) | open | broken"),
            ("// holds: uses clock\nint b2(timer_t *t) { struct sigevent e = {.sigev_notify = SIGEV_NONE}; return timer_create(CLOCK_MONOTONIC, &e, t); }", "clock |  | open | open"),
// Copied out of something that stays as it is, or that somebody may have changed, or not all of it
            ("static const struct epoll_event all = {.events = EPOLLWAKEUP};\n// holds: uses files\nint c1(int e, int f) { struct epoll_event v = all; return epoll_ctl(e, EPOLL_CTL_ADD, f, &v); }", "computer open | computer(change) handle(look) | broken"),
            ("static struct epoll_event some = {.events = EPOLLWAKEUP};\nvoid other(void) { some.events = EPOLLIN; }\n// holds: uses files\nint c2(int e, int f) { struct epoll_event v = some; return epoll_ctl(e, EPOLL_CTL_ADD, f, &v); }", "open | handle(look) | kept"),
            ("// holds: uses files\nint c3(int e, int f) { struct epoll_event v = {.events = EPOLLIN}; __builtin_memcpy(&v, &all, 2); return epoll_ctl(e, EPOLL_CTL_ADD, f, &v); }", "open | handle(look) | kept"),
        ]);
    }

    /// The headers of this machine say where the fields are, and which numbers these are.
    #[test]
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    fn the_fields_are_right() {
        let mut code = String::from("#include <signal.h>\n#include <stddef.h>\n#include <sys/epoll.h>\n");
        for (said, at, number) in FIELDS {
            let (field, value) = said.split_once('=').unwrap();
            let one = if field == "events" { "struct epoll_event" } else { "struct sigevent" };
            code += &format!("_Static_assert(offsetof({one}, {field}) == {at} && sizeof(({one} *)0)->{field} == 4 && (unsigned)({value}) == {number}u, \"{said}\");\n");
        }
        let tmp = TempDir::new("listed-fields");
        std::fs::write(tmp.0.join("a.c"), code).unwrap();
        let ran = std::process::Command::new("clang").args(["-fsyntax-only", "-D_GNU_SOURCE", "a.c"]).current_dir(&tmp.0).output().unwrap();
        assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
    }

    /// C looks at the inputs of a call in any order. Whether one of them waits for somebody else while another one ends everything, a list may be the only one who knows.
    #[test]
    fn what_comes_first_goes_by_the_list_as_well() {
        if !has_list() {
            return;
        }
        let two = "static int two(int a, int b) { return a + b; }\n// holds: uses exit, files\n";
        let ends = "((void)access(\"/\", 0), _exit(0), 0)";
        let are_ = |tag: &str, other: &str, right: &str| are(tag, &[("// holds: uses nothing\nint first(void) { return 1; }", " |  | kept"), (&format!("{two}int f(int f) {{ return two({ends}, {other}); }}"), right)]);
        are_("listed-order-1", "flock(f, LOCK_EX)", "files exit waits | exit files(lock) files(look) waits(others) | open");
        are_("listed-order-2", "flock(f, LOCK_EX | LOCK_NB)", "files exit | exit files(lock) files(look) | kept");
        are_("listed-order-3", "flock(f, LOCK_UN)", "files exit | exit files(lock) files(look) | kept");
    }

    /// The words go on meaning what they have meant until now.
    #[test]
    fn no_word_grows() {
        if !has_list() {
            return;
        }
        let code = format!("{HEAD}{}", "
// holds: uses environment
void a1(void) { setenv(\"A\", \"b\", 1); }
// holds: uses user
int a2(void) { return setuid(3); }
// holds: uses folder
int a3(void) { return chroot(\"/x\"); }
// holds: uses process
void a4(void) { setenv(\"A\", \"b\", 1); }
// holds: uses threads
int a5(void) { return pthread_setname_np(pthread_self(), \"a\"); }
// holds: uses environment
char *a6(void) { return getenv(\"A\"); }
// holds: uses nothing
int a7(const char *a) { return strlen(a) > 3; }
");
        let (_, answers) = check_one("listed-words", &code);
        let said: Vec<&str> = answers.iter().filter_map(|one| one.promise()).collect();
        assert_eq!(said, ["broken", "broken", "broken", "kept", "broken", "kept", "kept"], "{:?}", answers.iter().map(shown).collect::<Vec<_>>());
    }

    /// What goes into a call in these tests, and `None` for something that nobody knows.
    type Input = Option<Value>;

    /// A file with one function for each of these calls, as the compiler would write it: `f0`, `f1`, and so on.
    fn calls_of(all: &[(&str, Vec<Input>)]) -> String {
        // So many inputs stand in front of the `...`
        let fixed = |name: &str| [("fcntl", 2), ("fcntl64", 2), ("ioctl", 2), ("open", 2), ("open64", 2), ("openat", 3), ("openat64", 3), ("prctl", 1), ("syscall", 1), ("semctl", 3), ("mremap", 4), ("mq_open", 2), ("sem_open", 2)].iter().find(|one| one.0 == name).map(|one| one.1);
        let (mut texts, mut functions, mut names) = (String::new(), String::new(), std::collections::BTreeSet::new());
        for (at, (name, inputs)) in all.iter().enumerate() {
            names.insert(*name);
            let kind = |one: &Input| if let Some(Value::Number(_, bits)) = one { format!("i{bits}") } else { "ptr".into() };
            let mut with = vec![];
            for (input, one) in inputs.iter().enumerate() {
                with.push(match one {
                    Some(Value::Number(one, bits)) => format!("i{bits} {}", *one as i32),
                    Some(Value::Text(text)) => {
                        texts += &format!("@t{at}.{input} = private constant [{} x i8] c\"{}\\00\"\n", text.len() + 1, text.iter().map(|one| format!("\\{one:02X}")).collect::<String>());
                        format!("ptr @t{at}.{input}")
                    }
                    Some(Value::Place) => "ptr @place".into(),
                    Some(Value::Unknown) | None => format!("ptr %{input}"),
                });
            }
            let params = (0..inputs.len()).map(|one| format!("ptr %{one}")).collect::<Vec<_>>().join(", ");
            let takes = fixed(name).filter(|one| *one < inputs.len()).map(|one| format!("({}, ...) ", inputs[..one].iter().map(kind).collect::<Vec<_>>().join(", "))).unwrap_or_default();
            functions += &format!("define i32 @f{at}({params}) {{\n  %r = call i32 {takes}@{name}({})\n  ret i32 %r\n}}\n", with.join(", "));
        }
        let declared: String = names.iter().map(|one| format!("declare i32 @{one}(...)\n")).collect();
        format!("source_filename = \"a.c\"\n{HERE}\n@place = global i64 0\n{texts}{functions}{declared}")
    }

    /// What each of these calls needs, and why it may be more, by everything that looks at a call here.
    fn needs_of(all: &[(&str, Vec<Input>)], list: &List) -> Vec<(Needs, Option<Text>)> {
        let (ir, mut outside) = (calls_of(all), super::super::system::beside_calls());
        let mut unit = crate::llvm::read(&ir, &super::super::types::Files::of(std::path::Path::new("/a")));
        assert!(unit.unread.is_none() && unit.functions.len() == all.len(), "{:?}", unit.unread);
        calls::complete(&mut unit, &ir, &[]);
        exact::note(&mut unit, &ir, &[], &Default::default(), calls::text);
        let mut units = [Arc::new(unit)];
        let kept = super::super::later::Kept { changed: vec![], has_cookies: false, popens: None, exchanges: false, ends_by_cancel: None, may_set_opterr: false };
        exact::settle(&units, &kept, &mut outside);
        let (says, _) = settle(&mut units, list, &mut outside);
        let [unit] = &units;
        let of = |(at, function): (usize, &crate::core::form::Function)| {
            let base = |name: &str| name.split('@').next().unwrap_or("").to_string();
            let called = |one: &Step| if let What::Call { who: Who::Known(name), .. } = &one.what { Some(unit.name(*name).clone()).filter(|one| base(one) == all[at].0) } else { None };
            let name = function.blocks.iter().flat_map(|one| &one.steps).find_map(called).unwrap_or_else(|| panic!("nobody calls {} there", all[at].0));
            let known = &outside[&name];
            (known.needs | says.get(&name).copied().unwrap_or_default(), known.open.clone())
        };
        unit.functions.iter().enumerate().map(of).collect()
    }

    /// **What isn't known never needs less than any case that it could be**, and nobody breaks a promise because of something that nobody knows. The same as in `lists.rs`, but for all that happens to a call here, with what
    /// `exact.rs` looks at besides.
    #[test]
    fn whoever_hides_an_input_gets_no_better_answer() {
        let list = lists::of(["C", "glibc", "2.39"]).unwrap();
        let known = super::super::system::beside_calls();
        let by_exact: [(&str, u8); 23] = [
            ("waitpid", 3), ("wait4", 3), ("wait3", 2), ("waitid", 4), ("poll", 3), ("signalfd", 1), ("epoll_wait", 4), ("epoll_pwait", 4), ("strptime", 2), ("strptime_l", 2), ("glob", 2), ("glob64", 2),
            ("nftw", 4), ("nftw64", 4), ("error", 1), ("error_at_line", 1), ("setlocale", 2), ("newlocale", 2), ("realpath", 1), ("getopt", 3), ("getopt_long", 3), ("strftime", 3), ("strftime_l", 3),
        ];
        let besides = || [0, 1, 4, 512, 4096].map(|one| Value::Number(one, 32)).into_iter().chain(["C", "/a", ":a", "%Y", "%Z", "%c"].map(|one| Value::Text(one.into())));
        let mut names: Vec<&str> = list.names().filter(|one| known.contains_key(*one) && list.says(one, Needs::NOTHING).is_some_and(|one| one.is_by_argument())).chain(by_exact.iter().map(|one| one.0)).collect();
        names.sort();
        names.dedup();
        let (mut calls, mut groups): (Vec<(&str, Vec<Input>)>, Vec<(u8, bool, Vec<usize>)>) = (vec![], vec![]);
        for name in &names {
            let line = list.says(name, words_of(name, &known)).unwrap();
            let mut inputs: std::collections::BTreeMap<u8, Vec<Value>> = line.inputs().into_iter().map(|one| (one, line.cases(one).into_iter().filter(|one| one.1.is_none()).map(|one| one.0).collect())).collect();
            by_exact.iter().filter(|one| one.0 == *name).for_each(|one| inputs.entry(one.1).or_default().extend(besides()));
            let inputs: Vec<(u8, Vec<Value>)> = inputs.into_iter().collect();
            let many = inputs.iter().map(|one| one.0 as usize).max().unwrap_or(0);
            let call = |which: &[Option<usize>]| {
                let mut all: Vec<Input> = vec![None; many];
                inputs.iter().zip(which).for_each(|(one, which)| all[one.0 as usize - 1] = which.map(|at| one.1[at].clone()));
                (*name, all)
            };
            for hidden in 0..inputs.len() {
                for mut which in lists::Line::others(&inputs.iter().map(|one| one.1.len()).collect::<Vec<_>>(), hidden) {
                    let begin = calls.len();
                    calls.push(call(&which));
                    for at in 0..inputs[hidden].1.len() {
                        which[hidden] = Some(at);
                        calls.push(call(&which));
                    }
                    groups.push((inputs[hidden].0, line.is_enough(inputs[hidden].0), (begin..calls.len()).collect()));
                }
            }
        }
        let needs = needs_of(&calls, list);
        let shown = |at: usize| format!("{}({}): {}{}", calls[at].0, calls[at].1.iter().map(|one| one.as_ref().map_or("?".into(), |one| format!("{one:?}"))).collect::<Vec<_>>().join(", "), needs[at].0.words().collect::<Vec<_>>().join(" "), if needs[at].1.is_some() { " open" } else { "" });
        let mut wrong = std::collections::BTreeMap::new();
        for (input, is_enough, all) in &groups {
            let ((hidden, open), name) = (&needs[all[0]], calls[all[0]].0);
            for at in &all[1..] {
                let (more, more_open) = &needs[*at];
                let hides = if hidden.meets(Needs::OPENS) { more.without(Needs::OPEN) } else { *more };
                // `static char how[] = "%Y"`: whether it needs `clock` is open then, and if nobody knows the text, it does
                let may_change = more_open.as_ref().is_some_and(|one| one.contains("depends on a text that may change"));
                let is_covered = open.is_some() || may_change || more_open.is_none() && hidden.has(hides);
                // What `library.tsv` says counts for every call, as it always has
                let is_too_much = more_open.is_none() && !(*more | Needs::OPEN | words_of(name, &known)).has(*hidden);
                if !is_enough && (!is_covered || is_too_much) {
                    wrong.entry((name, *input, is_covered)).or_insert_with(|| format!("{}, and {}", shown(*at), shown(all[0])));
                }
            }
        }
        assert!(names.len() > 130 && calls.len() > 15_000 && wrong.is_empty(), "{} functions, {} calls, {} wrong: {wrong:#?}", names.len(), calls.len(), wrong.len());
    }

    /// Whoever calls something in another way in `b.c` changes nothing for the proofs of `a.c`. Whoever has his own `strlen` there does.
    #[test]
    fn another_file_keeps_the_proofs() {
        if !has_list() {
            return;
        }
        let folder = TempDir::new("listed-saved");
        let kept = |b: &str| {
            let a = "#include <string.h>\n#include <sys/file.h>\nint a(int f) { return flock(f, LOCK_SH); }\n// holds: gives 3..=3\nint many(void) { char all[8]; strcpy(all, \"abc\"); return strlen(all); }\n";
            let (look, _) = check_proj("listed-proofs", &[("a.c", a), ("b.c", b), ("Makefile", "a: a.c b.c\n\tcc -fno-builtin -o a a.c b.c\n")]);
            let answers = answers_with(&look, &mut Saved::open(folder.0.clone()), None);
            let proofs = std::fs::read_dir(&folder.0).unwrap().map(|one| std::fs::read_to_string(one.unwrap().path()).unwrap().lines().filter(|one| !one.is_empty()).count()).sum::<usize>();
            (answers.iter().filter(|one| one.function == "many").flat_map(Answer::lines).collect::<Vec<_>>().join("; "), proofs)
        };
        let b = |how: &str| format!("#include <sys/file.h>\n#include <time.h>\nint b(int f) {{ return flock(f, {how}); }}\n");
        let first = kept(&b("LOCK_EX"));
        assert!(first.0.contains(r#""verdict": "ok""#), "{}", first.0);
        assert_eq!([kept(&b("LOCK_EX")), kept(&b("LOCK_EX | LOCK_NB")), kept(&b("f")), kept("int b(void) { return 1; }\n")], [(); 4].map(|_| first.clone()));
        // With a `strlen` of its own, it's asked again
        let own = kept("unsigned long strlen(const char *a) { return *a ? 3 : 4; }\n");
        assert!(own.1 > first.1, "{own:?}");
    }

    /// Another version's list is never used, and a function of the project is no function of the library, whatever its name is.
    #[test]
    fn whom_it_says_nothing_about() {
        if !has_list() {
            return;
        }
        let kinds = |tag: &str, own: &str, code: &str| {
            let (look, answers) = check_proj(tag, &[("own/features.h", own), ("a.c", &format!("{HEAD}#include \"own/features.h\"\n{code}")), ("Makefile", "a: a.c\n\tcc -o a a.c\n")]);
            assert!(look.troubles.iter().all(|one| one.is_note), "{:?}", look.troubles);
            answers.iter().filter(|one| one.function != "main").map(shown).collect::<Vec<_>>()
        };
        let code = "void a(void) { setenv(\"A\", \"b\", 1); }\nlong b(void) { return sysconf(_SC_PAGESIZE); }\nint main(void) { a(); return b() > 3; }\n";
        assert_eq!(kinds("listed-same", "", code), ["process | environment(change)", "computer | computer(read)"]);
        let two = |tag: &str, first: &str, second: &str| {
            let (look, answers) = check_proj(tag, &[("a.c", first), ("b.c", second), ("Makefile", "a: a.c b.c\n\tcc -o a a.c b.c\n")]);
            assert!(look.troubles.iter().all(|one| one.is_note), "{:?}", look.troubles);
            answers.iter().filter(|one| one.function != "main").map(shown).collect::<Vec<_>>()
        };
        // The other file has a function with the library's name
        let first = "#include <sys/file.h>\nint a(int f) { return flock(f, LOCK_EX | LOCK_NB); }\nint main(void) { return a(1); }\n";
        assert_eq!(two("listed-two-own", first, "int flock(int f, int how) { return f + how; }\n"), [" | "; 2]);
        let own = "#define sysconf ours\nstatic long sysconf(int n) { return n * 2; }\nint alarm(int n) { return n; }\nlong a(int n) { return sysconf(n); }\nint b(int n) { return alarm(n); }\nint main(void) { return a(1) + b(1); }\n";
        assert_eq!(kinds("listed-own", "", &own.replace("int alarm(int", "unsigned alarm(unsigned")), [" | "; 4]);
    }

    /// The compiler says it itself, and `O_CREAT` is another number on ARM, and on other systems.
    #[test]
    fn which_glibc_it_is() {
        let macros = |minor: &str| format!("#define __GLIBC_PREREQ(maj,min) 1\n#define __GNU_LIBRARY__ 6\n#define __GLIBC__ 2\n#define __GLIBC_MINOR__ {minor}\n");
        assert_eq!(version(HERE, &macros("7")).as_deref(), Some("2.7"));
        assert!(lists::of(["C", "glibc", "2.7"]).is_none());
        // musl says nothing about it, and uClibc says that it's a glibc, too
        for other in ["#define _FEATURES_H 1\n", "#define __GLIBC__ 2\n", &macros("x"), &(macros("39") + "#define __UCLIBC__ 1\n"), ""] {
            assert_eq!(version(HERE, other), None, "{other}");
        }
        for (triple, is) in [
            ("x86_64-pc-linux-gnu", true), ("x86_64-unknown-linux-gnu", true), ("x86_64-pc-linux-gnux32", false), ("aarch64-unknown-linux-gnu", false), ("i686-pc-linux-gnu", false),
            ("x86_64-unknown-linux-musl", false), ("x86_64-unknown-freebsd14.0", false), ("x86_64-apple-macosx14.0.0", false), ("x86_64-pc-windows-msvc", false),
        ] {
            assert_eq!(version(&format!("; ModuleID = 'a.c'\nsource_filename = \"a.c\"\ntarget triple = \"{triple}\"\n"), &macros("39")).is_some(), is, "{triple}");
        }
        assert_eq!(version("; ModuleID = 'a.c'\n", &macros("39")), None);
        // One that nobody knows is another one than all the others
        let list = |all: &[Option<&str>]| list_for(all.iter().map(|one| one.map(Text::from)).collect::<Vec<_>>().iter()).is_some();
        assert_eq!([&[Some("2.39")][..], &[Some("2.39"), Some("2.39")]].map(list), [true; 2]);
        assert_eq!([&[][..], &[None], &[None, None], &[Some("2.7")], &[Some("2.39"), Some("2.36")], &[Some("2.39"), None], &[None, Some("2.39")]].map(list), [false; 7]);
    }

    /// A list is only for who gets this library. `cc` is the one of this machine, and any other compiler may bring its own along.
    #[test]
    fn whose_library_it_is() {
        if !has_list() {
            return;
        }
        // It lies where a library lies, and says that it's another one
        let other = |text: &str| format!("#include_next <features.h>\n#undef __GLIBC__\n#undef __GLIBC_MINOR__\n{text}\n");
        let code = |name: &str| format!("#include <fcntl.h>\nint {name}(const char *p) {{ return open(p, O_RDONLY); }}\n");
        let of = |tag: &str, first: &str, second: &str| {
            let commands = ["a", "b"].iter().zip([first, second]).map(|(name, command)| format!("{{\"directory\": \".\", \"file\": \"{name}.c\", \"command\": \"{command} -c {name}.c\"}}")).collect::<Vec<_>>().join(",");
            let (six, hidden) = (other("#define __GLIBC__ 2\n#define __GLIBC_MINOR__ 6"), other("#if 0\n#define __GLIBC__ 2\n#define __GLIBC_MINOR__ 39\n#endif"));
            let files = [
                ("a.c", &*code("a")), ("b.c", &code("b")), ("compile_commands.json", &format!("[{commands}]")),
                ("six/features.h", &six), ("hidden/features.h", &hidden),
            ];
            let (look, answers) = check_proj(tag, &files);
            assert!(look.troubles.iter().all(|one| one.is_note), "{:?}", look.troubles);
            answers.iter().map(shown).collect::<Vec<_>>().join("; ")
        };
        let (with, without) = ("files | files(read); files | files(read)", "files | ; files | ");
        for (at, (first, second, want)) in [
            ("cc", "gcc -O2", with), ("/usr/bin/gcc-13 -std=gnu11", "ccache clang", with), ("x86_64-linux-gnu-gcc", "env A=b cc", with),
            ("musl-gcc", "musl-gcc", without), ("aarch64-linux-gnu-gcc", "aarch64-linux-gnu-gcc", without), ("/opt/old/bin/gcc", "/opt/old/bin/gcc", without), ("zig cc", "zig cc", without),
            ("cc -Isix", "cc -Isix", without), ("cc -isystem hidden", "cc -isystem hidden", without),
            // Nobody knows which one of the two it gets, and the linker takes one for all
            ("cc", "cc -isystem hidden", without), ("cc -Isix", "cc", without), ("cc", "musl-gcc", without),
        ].into_iter().enumerate() {
            assert_eq!(of(&format!("listed-library-{at}"), first, second), want, "{first} and {second}");
        }
    }

    #[test]
    fn letters_of_a_format() {
        for (text, is) in [("%+%Z", true), ("%+Z", true), ("%5%Z", true), ("%%Z", false), ("%5%%Z", false), ("%", false), ("%+", false), ("%Y", false), ("%s", true), ("%%s", false), ("%%%s", true), ("%-5Es", true), ("a%", false), ("", false)] {
            assert_eq!(converts(text.as_bytes(), "sZ"), is, "{text}");
        }
    }
}
