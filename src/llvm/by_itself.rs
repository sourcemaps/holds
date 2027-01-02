//! Functions that a compiler calls by itself, though nobody has written that: `memcpy` for `a = b` with a large struct, `__udivti3` for `/` with 128 bits, `floor` where the processor has no
//! instruction for it, `puts` for a `printf`. Mostly they're the library's, and then they do nothing that anybody asks about. But a project can have one of its own, and then the linker takes that one.
//!
//! Which ones that are depends on the compiler, its version, `-O` and the processor. So this says for which kind of text it may happen, and `tests/c_left/tools/by_itself.py` asks gcc and each clang
//! what they really call for every instruction: nothing in here comes from memory.

use crate::core::form::*;
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::{Arc, OnceLock};

/// For what somebody may want help, one bit each. A function of the project gets read when it does the same as one that the text asks for.
pub type Help = u32;
const COPIES: Help = 1;
const COMPARES: Help = 2;
const TEXTS: Help = 4;
const WRITES: Help = 8;
const PRINTS: Help = 16;
const ZEROED: Help = 32;
const ROOM: Help = 64;
const READS: Help = 128;
/// `floor`, `sin`, `fmod`
const MATH: Help = 256;
/// What a processor can't do by itself: with more than 64 bits, with decimal numbers that it doesn't have, or so that nobody comes in between.
const NUMBERS: Help = 512;
/// With `-pg`, `--coverage` or `-fsanitize=..`, each function calls something at its beginning.
pub const WATCHES: Help = 1024;

/// Who helps, and which calls of the library ask for it: `printf("x\n")` becomes `puts("x")`. Whoever helps asks for the same.
const HELPERS: [(Help, &str, &str); 9] = [
    (COPIES, "memcpy memmove memset bcopy bzero __bzero mempcpy memset_pattern4 memset_pattern8 memset_pattern16",
        "memccpy strcpy strncpy stpcpy stpncpy strcat strncat strlcpy strlcat sprintf snprintf vsprintf vsnprintf strdup strndup wmemcpy wmemmove wmemset"),
    (COMPARES, "strlen strnlen wcslen memcmp bcmp memchr memrchr",
        "strcpy stpcpy strcat strncat strlcpy strlcat strcmp strncmp strchr strrchr strstr strspn strcspn strpbrk strdup strndup sprintf snprintf fputs puts printf fprintf"),
    (TEXTS, "strcpy strncpy stpcpy stpncpy strcat strncat strlcpy strlcat strchr strrchr strcmp strncmp strdup strndup memccpy", "sprintf snprintf vsprintf vsnprintf strstr strpbrk strspn strcspn memchr memcmp"),
    (WRITES, "sprintf siprintf vsprintf vsnprintf snprintf __small_sprintf", ""),
    (PRINTS, "putchar puts putc fputc fputs fwrite vfprintf vprintf iprintf fiprintf __small_printf __small_fprintf", "printf fprintf"),
    (ZEROED, "calloc", ""),
    (ROOM, "malloc", "realloc"),
    (READS, "strtol strtoll strtoul strtoull strtod", "atoi atol atoll atof"),
    (MATH, "floor ceil trunc round roundeven rint nearbyint lround llround lrint llrint sqrt cbrt fma fmin fmax fminimum fmaximum fminimum_num fmaximum_num fmod remainder pow powi exp exp2 exp10 expm1 log log2 log10 log1p logb \
        sin cos tan asin acos atan atan2 sinh cosh tanh asinh acosh atanh sincos sincospi __sincos_stret __sincosf_stret __sincospi_stret __sincospif_stret __exp10 ldexp scalbn scalbln frexp modf copysign fabs fdim hypot \
        fegetenv fesetenv fegetmode fesetmode fegetround fesetround", "sinpi cospi tanpi"),
];
/// How the names of those begin that come with a flag. The last ones count with `-ftrapv`.
const WATCHERS: [&str; 20] = ["mcount", "_mcount", "__mcount", "__fentry__", "__cyg_", "__gcov_", "__llvm_", "__asan_", "__hwasan_", "__tsan_", "__msan_", "__ubsan_", "__sanitizer_", "__xray_", "__morestack", "__addv", "__subv", "__mulv", "__negv", "__absv"];

/// Is this one that only a flag like `-pg` brings along? `name` may also be only the beginning.
pub fn watches(name: &str) -> bool {
    WATCHERS.iter().any(|one| name.starts_with(one))
}

/// For what does a function with this name help?
pub fn helps(name: &str) -> Help {
    // `__memcpy_chk` counts what it copies, and `puts_unlocked` takes no lock. With `_FORTIFY_SOURCE`, `printf` becomes `__printf_chk`
    let checked = name.strip_prefix("__").and_then(|one| one.strip_suffix("_chk"));
    let name = checked.unwrap_or(name);
    let name = name.strip_suffix("_unlocked").unwrap_or(name);
    let known = words().get(name).map_or(0, |one| if checked.is_some() { one.0 | one.1 } else { one.0 });
    known | if is_math(name) { MATH } else { 0 } | if is_for_numbers(name) { NUMBERS } else { 0 } | if watches(name) { WATCHES } else { 0 }
}

/// What each name of the table helps with, and what it asks for itself.
fn words() -> &'static FxHashMap<&'static str, (Help, Help)> {
    static WORDS: OnceLock<FxHashMap<&str, (Help, Help)>> = OnceLock::new();
    WORDS.get_or_init(|| {
        let mut all: FxHashMap<&str, (Help, Help)> = FxHashMap::default();
        for (help, who, asks) in HELPERS {
            who.split_whitespace().for_each(|one| all.entry(one).or_default().0 |= help);
            who.split_whitespace().chain(asks.split_whitespace()).for_each(|one| all.entry(one).or_default().1 |= help);
        }
        // Each `malloc` may become one, but only if somebody writes zeros into it: `asked` knows that
        all.entry("calloc").or_default().1 = 0;
        all
    })
}

/// `floorf`, `floorl`, `floorf128`, `__log_finite`
fn is_math(name: &str) -> bool {
    let name = name.strip_prefix("__").and_then(|one| one.strip_suffix("_finite")).unwrap_or(name);
    let is_one = |name: &str| words().get(name).is_some_and(|one| one.0 & MATH != 0);
    is_one(name) || ["f128", "f16", "f", "l"].iter().any(|end| name.strip_suffix(end).is_some_and(is_one))
}

/// The libraries that come with gcc and clang call theirs `__udivti3`: what it does, with which kinds of numbers, and how many of them. Others have a name of the processor in front.
fn is_for_numbers(name: &str) -> bool {
    const KINDS: [&str; 18] = ["qi", "hi", "si", "di", "ti", "sf", "df", "xf", "tf", "hf", "bf", "kf", "sc", "dc", "xc", "tc", "hc", "ei"];
    const BEGINS: [&str; 17] = [
        "__atomic_", "__sync_", "__aarch64_", "__arm_", "__aeabi_", "__gcc_", "__gnu_", "__llvm_mem", "__tls_", "___tls_", "__emutls_", "__riscv_", "__mips16_", "__sparc_", "__mspabi_", "__hexagon_", "__cxa_end_cleanup",
    ];
    if BEGINS.iter().any(|one| name.starts_with(one)) || ["_Unwind_Resume", "__clear_cache", "__udiv_w_sdiv", "_Q_", "_Qp_"].iter().any(|one| name.starts_with(one)) {
        return true;
    }
    // `__fixunsdfti`, `__powidf2`, `__mulodi4`, `__eqdf2vfp`
    let Some(rest) = name.strip_prefix("__") else { return matches!(name, "_alldiv" | "_allmul" | "_allrem" | "_aulldiv" | "_aullrem") };
    let rest = rest.strip_suffix("vfp").unwrap_or(rest).trim_end_matches(|one: char| one.is_ascii_digit());
    KINDS.iter().any(|kind| rest.strip_suffix(kind).is_some_and(|one| one.len() > 1 && one.bytes().all(|one| one.is_ascii_lowercase())))
        || matches!(rest, "i64tod" | "i64tos" | "u64tod" | "u64tos" | "dtoi" | "dtou" | "stoi" | "stou")
}

/// The names of these, each with its help: if nobody knows what a file has in it, it can be any of them.
pub const ONE_EACH: [&str; 9] = ["memcpy", "strlen", "strcpy", "sprintf", "puts", "calloc", "malloc", "floor", "__udivti3"];

/// What each function of this text may want help for, in the order of the text. Nobody has to have asked the compiler to work hard for it: whoever reads the answers doesn't know how it gets built.
pub fn asked(source: &str) -> Vec<(&str, Help)> {
    // `attributes #3 = { nounwind "no-builtins" }`: then a `printf` stays one
    let groups: Vec<&str> = source.lines().rev().take_while(|one| !one.starts_with('}')).filter(|one| one.starts_with("attributes #")).collect();
    let having = |what: &str| -> FxHashSet<&str> { groups.iter().filter(|one| one.contains(what)).filter_map(|one| one["attributes ".len()..].split(' ').next()).collect() };
    let (literal, soft) = (having("\"no-builtins\""), having("\"use-soft-float\"=\"true\""));
    // These divide 64 bits and add decimal numbers by themselves
    let triple = source.lines().find_map(|one| one.strip_prefix("target triple = \"")).unwrap_or("");
    let is_strong = ["x86_64", "aarch64", "arm64"].iter().any(|one| triple.starts_with(one));
    // The variables of each thread. An old clang doesn't ask `llvm.threadlocal.address` for them
    let of_threads: Vec<&str> = source.lines().filter(|one| one.starts_with('@') && one.contains(" thread_local")).filter_map(|one| one.split(" = ").next()).collect();
    let mut found = vec![];
    let mut now: Option<Reading> = None;
    for line in source.lines() {
        if let Some(rest) = line.strip_prefix("define ") {
            let (name, rest) = named(rest).unwrap_or(("", rest));
            let has = |all: &FxHashSet<&str>| !all.is_empty() && rest.split(' ').any(|one| all.contains(one));
            now = Some(Reading { name, is_literal: has(&literal), is_strong: is_strong && !has(&soft), ..Reading::default() });
        } else if line.starts_with('}') {
            found.extend(now.take().map(|one| (one.name, one.help())));
        } else if let Some(now) = &mut now {
            now.line(line);
            let is_in = |name: &str| line.match_indices(name).any(|(at, _)| !line[at + name.len()..].starts_with(|one: char| one.is_ascii_alphanumeric() || "._$-".contains(one)));
            now.help |= if of_threads.iter().any(|one| is_in(one)) { NUMBERS } else { 0 };
        }
    }
    found
}

/// The first name with a `(` behind it: whom `call i32 (ptr, ...) @printf(ptr @text)` calls, and what stands behind that.
fn named(text: &str) -> Option<(&str, &str)> {
    text.match_indices('@').find_map(|(at, _)| {
        let rest = &text[at + 1..];
        let (name, rest) = match rest.strip_prefix('"') {
            Some(rest) => rest.split_once('"')?,
            None => rest.split_at(rest.find(|one: char| !one.is_ascii_alphanumeric() && !"._$-".contains(one)).unwrap_or(rest.len())),
        };
        rest.starts_with('(').then_some((name, rest))
    })
}

#[derive(Default)]
struct Reading<'a> {
    name: &'a str,
    is_literal: bool,
    is_strong: bool,
    help: Help,
    labels: FxHashSet<&'a str>,
    goes_back: bool,
    has_room: bool,
    /// How many addresses it computes, how many values it writes somewhere, and how many it compares with each other.
    places: u32,
    stores: u32,
    compares: u32,
}

impl<'a> Reading<'a> {
    fn help(self) -> Help {
        let mut help = self.help;
        // What writes several values beside each other, or one after the other in a loop, becomes one call
        if self.goes_back && self.places > 0 || self.places > 3 && self.stores > 3 {
            help |= COPIES;
        }
        if self.goes_back && self.places > 0 || self.places > 3 && self.compares > 1 {
            help |= COMPARES;
        }
        if self.has_room && help & COPIES != 0 {
            help |= ZEROED;
        }
        help
    }

    fn line(&mut self, line: &'a str) {
        if line.contains("label %") {
            self.goes_back |= line.match_indices("label %").any(|(at, _)| self.labels.contains(line[at + 7..].split([',', ' ', ']']).next().unwrap_or("").trim_matches('"')));
            return;
        }
        if !line.starts_with(' ') {
            self.labels.extend(line.split(':').next().filter(|one| !one.is_empty()).map(|one| one.trim_matches('"')));
            return;
        }
        let line = line.trim_start();
        let what = if line.starts_with('%') { line.split_once(" = ").map_or(line, |one| one.1) } else { line };
        let (how, rest) = what.split_once(' ').unwrap_or((what, ""));
        match how {
            "alloca" | "phi" | "ret" | "extractvalue" | "insertvalue" | "extractelement" | "insertelement" | "shufflevector" | "bitcast" | "addrspacecast" | "freeze" | "select" | "unreachable" => {}
            "getelementptr" => self.places += 1,
            "load" | "store" => {
                self.stores += (how == "store") as u32;
                self.help |= if rest.starts_with("atomic ") { NUMBERS } else { 0 };
            }
            "atomicrmw" | "cmpxchg" | "fence" | "landingpad" | "resume" | "cleanupret" => self.help |= NUMBERS,
            "call" | "invoke" | "callbr" | "tail" | "musttail" | "notail" => self.call(rest),
            "frem" => self.help |= MATH | NUMBERS,
            _ => {
                let is_pair = rest.split(", !").next().and_then(|one| one.rsplit(", ").next()).is_some_and(|one| one.starts_with('%'));
                self.compares += (how == "icmp" && is_pair) as u32;
                self.help |= if !self.is_strong || is_odd(rest) { NUMBERS } else { 0 };
            }
        }
    }

    fn call(&mut self, text: &'a str) {
        self.help |= if text.contains(" byval(") { COPIES } else { 0 };
        let Some((name, rest)) = named(text) else { return };
        let Some(how) = name.strip_prefix("llvm.") else {
            self.has_room |= name == "malloc";
            // `__atomic_load` with a size becomes `__atomic_load_16`
            self.help |= if is_for_numbers(name) { NUMBERS } else { 0 };
            if !self.is_literal {
                self.help |= words().get(name).map_or(0, |one| one.1) | if is_math(name) { MATH } else { 0 };
            }
            return;
        };
        let begins = |all: &[&str]| all.iter().any(|one| how.starts_with(one));
        if begins(&["memcpy", "memmove", "memset"]) {
            self.help |= COPIES | if how.contains("atomic") { NUMBERS } else { 0 };
        } else if !begins(&["dbg.", "lifetime.", "va_", "stacksave", "stackrestore", "assume", "expect", "trap", "ubsantrap", "objectsize"]) {
            // `llvm.floor.f64`, `llvm.experimental.constrained.fadd.f128`
            let is_decimal = how.rsplit('.').any(|one| {
                let one = one.trim_start_matches(|one: char| matches!(one, 'v' | 'n' | 'x') || one.is_ascii_digit());
                one.trim_start_matches("ppc").trim_start_matches('b').strip_prefix('f').is_some_and(|one| one.starts_with(|one: char| one.is_ascii_digit()))
            });
            self.help |= if is_decimal { MATH | NUMBERS } else { 0 };
            self.help |= if !self.is_strong || is_odd(how) || is_odd(rest) || begins(&["ctpop", "ctlz", "cttz", "bitreverse", "parity", "powi", "threadlocal", "clear_cache", "init.", "eh."]) { NUMBERS } else { 0 };
        }
    }
}

/// Numbers that no usual processor can work with in one step: `i128`, `half`, `fp128`.
fn is_odd(text: &str) -> bool {
    ["half", "bfloat", "fp128", "x86_fp80"].iter().any(|one| text.contains(one)) || text.match_indices('i').any(|(at, _)| {
        let is_begin = !text[..at].ends_with(|one: char| one.is_ascii_alphanumeric() || "_.%@".contains(one)) || text[..at].ends_with('.');
        let digits = text[at + 1..].split(|one: char| !one.is_ascii_digit()).next().unwrap_or("");
        is_begin && digits.parse::<u64>().is_ok_and(|one| one > 64)
    })
}

/// Does this function of the project do only what the library's does? Then nobody has to read it again wherever the compiler calls it: it works with what it's handed, and with room of its own.
/// Whatever can't be seen at once counts as more. `is_quiet`: does a function without a body here need nothing, and call nobody?
/// `first`: which unit, and which function in there.
pub fn is_harmless(units: &[Arc<Unit>], first: (usize, u32), is_quiet: &dyn Fn(&str) -> bool) -> bool {
    let bodies: FxHashMap<&str, (usize, u32)> = units.iter().enumerate().flat_map(|(at, unit)| unit.symbols.iter().filter(|one| !one.is_private).filter_map(move |one| match one.is {
        Is::Function(function) => Some((&*one.name, (at, function))),
        _ => None,
    })).collect();
    let (mut todo, mut seen) = (vec![first], FxHashSet::from_iter([first]));
    while let Some((at, function)) = todo.pop() {
        let unit = &units[at];
        let Some(called) = only_works(unit, &unit.functions[function as usize]) else { return false };
        for symbol in called {
            let Symbol { name, is, .. } = &unit.symbols[symbol as usize];
            let next = match is {
                Is::Function(function) => Some((at, *function)),
                _ => bodies.get(&**name).copied(),
            };
            match next {
                Some(next) => todo.extend(seen.insert(next).then_some(next)),
                None if is_quiet(name) => {}
                None => return false,
            }
        }
    }
    true
}

/// Where an address can lead: to what it was handed, to room of its own, or to something else.
const HANDED: u8 = 1;
const OWN: u8 = 2;
const OTHER: u8 = 4;

/// Whom it calls, if it writes nowhere but into what it was handed and its own room, and does nothing that this form has no words for.
fn only_works(unit: &Unit, function: &Function) -> Option<Vec<SymId>> {
    let (mut regs, mut inside, mut called) = (vec![0u8; function.registers as usize], 0u8, vec![]);
    for (reg, _) in &function.params {
        *regs.get_mut(*reg as usize)? |= HANDED;
    }
    loop {
        let before = (regs.clone(), inside);
        called.clear();
        for block in &function.blocks {
            for step in &block.steps {
                let of = |val: &Val| leads(val, &regs);
                let writes = |at: &Val, what: u8| -> Option<u8> { (of(at) & OTHER == 0).then_some(if of(at) & OWN != 0 { what } else { 0 }) };
                let (to, now) = match &step.what {
                    What::Math { to, a, b, .. } => (Some(*to), of(a) | of(b)),
                    What::Compare { to, .. } | What::FloatMath { to, .. } | What::FloatCompare { to, .. } => (Some(*to), 0),
                    What::Turn { to, a, how: Turn::GetsOut, .. } => (Some(*to), of(a) | OTHER),
                    What::Turn { to, a, .. } => (Some(*to), of(a)),
                    What::Choose { to, yes, no, .. } => (Some(*to), of(yes) | of(no)),
                    What::Pick { to, from, .. } => (Some(*to), of(from)),
                    What::Put { to, into, val, .. } => (Some(*to), of(into) | of(val)),
                    What::Room { to, is_local: true, .. } => (Some(*to), OWN),
                    What::Move { to, from, .. } => (Some(*to), of(from)),
                    What::Load { to, at, .. } => (Some(*to), if of(at) & (HANDED | OTHER) != 0 { OTHER } else { 0 } | if of(at) & OWN != 0 { inside } else { 0 }),
                    What::Store { val, at, .. } => {
                        inside |= writes(at, of(val))?;
                        continue;
                    }
                    What::Fill { at, .. } => {
                        writes(at, 0)?;
                        continue;
                    }
                    What::Copy { to, from, .. } => {
                        inside |= writes(to, if of(from) & OWN != 0 { inside } else { 0 } | if of(from) & (HANDED | OTHER) != 0 { OTHER } else { 0 })?;
                        continue;
                    }
                    What::Call { to, who: Who::Known(who), args, .. } => {
                        // Whoever gets called takes it for something that he was handed
                        let all = args.iter().fold(0, |all, one| all | if matches!(one.1, Kind::Num(_) | Kind::Float(_)) { 0 } else { of(&one.0) });
                        if all & OTHER != 0 {
                            return None;
                        }
                        inside |= if all & OWN != 0 { OTHER } else { 0 };
                        called.push(*who);
                        // `errno` belongs to nobody in particular
                        (*to, if unit.symbols[*who as usize].name.ends_with("errno_location") { HANDED } else { OTHER })
                    }
                    What::Unknown { to, is_harmless: true, .. } => (*to, OTHER),
                    What::Assume { .. } => continue,
                    What::Room { .. } | What::Free { .. } | What::Call { .. } | What::Unknown { .. } => return None,
                };
                if let Some(to) = to {
                    *regs.get_mut(to as usize)? |= now;
                }
            }
            let jumps: Vec<&Jump> = match &block.end {
                End::Goto(to) => vec![to],
                End::If { yes, no, .. } => vec![yes, no],
                End::Switch { cases, other, .. } => cases.iter().map(|one| &one.1).chain([other]).collect(),
                End::Give(_) | End::Crash(..) | End::Never => vec![],
            };
            for jump in jumps {
                for ((reg, _), val) in std::iter::zip(&function.blocks.get(jump.to as usize)?.params, &jump.with) {
                    let now = leads(val, &regs);
                    *regs.get_mut(*reg as usize)? |= now;
                }
            }
        }
        if before == (regs.clone(), inside) {
            return Some(called);
        }
    }
}

fn leads(val: &Val, regs: &[u8]) -> u8 {
    match val {
        Val::Reg(reg) => regs.get(*reg as usize).copied().unwrap_or(OTHER),
        Val::Num(..) | Val::Float(..) | Val::Undefined(_) => 0,
        Val::Many(all) => all.iter().fold(0, |sum, one| sum | leads(one, regs)),
        Val::Sym(..) | Val::Unknown(..) => OTHER,
    }
}

/// Puts a call of `who` at the beginning of this function: it gets room that nobody else has, with something in it that nobody knows, and any numbers.
pub fn call(unit: &mut Unit, function: usize, who: &str, params: &[Kind], gives: Kind) {
    const MANY: u64 = 1 << 16;
    let why: Text = "is what the compiler hands to a function that it calls by itself".into();
    let who = unit.symbol(who);
    let function = &mut unit.functions[function];
    let (mut steps, mut args) = (vec![], vec![]);
    let place = function.place;
    for kind in params {
        args.push((if *kind == Kind::Address {
            let to = function.registers;
            function.registers += 1;
            steps.push(Step { place, what: What::Room { to, size: Val::Num(MANY.into(), 64), align: 16, is_local: true, is_zero: true } });
            steps.push(Step { place, what: What::Fill { at: Val::Reg(to), byte: Val::Unknown(Kind::Num(8), why.clone()), size: Val::Num(MANY.into(), 64) } });
            Val::Reg(to)
        } else {
            Val::Unknown(kind.clone(), why.clone())
        }, kind.clone()));
    }
    let to = (gives != Kind::Nothing).then_some(function.registers);
    function.registers += to.is_some() as u32;
    steps.push(Step { place, what: What::Call { to, kind: gives, who: Who::Known(who), args, if_crash: None } });
    if let Some(first) = function.blocks.first_mut() {
        first.steps.splice(0..0, steps);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What gcc and each clang have really called, for each instruction and type, and for loops, structs and calls of the library (`tests/c_left/tools/by_itself.py`).
    #[test]
    fn what_the_compilers_call() {
        let all = include_str!("../../tests/c_left/by_itself.tsv");
        let mut wrong = vec![];
        for line in all.lines() {
            let [how, text, names] = line.split('\t').collect::<Vec<_>>()[..] else { panic!("{line}") };
            let triple = if how == "strong" { "x86_64-unknown-linux-gnu" } else { "armv7-unknown-linux-gnueabi" };
            let source = format!("target triple = \"{triple}\"\n@x = external thread_local global i32\n\ndefine void @f(ptr %a) #0 {{\n{}\n}}\n\nattributes #0 = {{ nounwind }}\n", text.replace("\\n", "\n"));
            let [(name, help)] = asked(&source)[..] else { panic!("{source}") };
            assert_eq!(name, "f");
            let missing: Vec<&str> = names.split(' ').filter(|one| helps(one) & (help | WATCHES) == 0).collect();
            wrong.extend((!missing.is_empty()).then(|| format!("{} for {text}", missing.join(" "))));
        }
        assert!(all.lines().count() > 300 && wrong.is_empty(), "{} of them:\n{}", wrong.len(), wrong.join("\n"));
    }

    #[test]
    fn what_asks_for_nothing() {
        let help = |text: &str| asked(&format!("target triple = \"x86_64-pc-linux-gnu\"\ndefine i32 @\"a b\"(i32 %0) #1 {{\n{text}\n}}\nattributes #1 = {{ \"no-builtins\" }}\n"))[0].1;
        for text in ["  %1 = add nsw i64 %0, 1", "  %1 = udiv i64 %0, %2", "  %1 = fadd double %0, %2", "  %1 = call { i32, i1 } @llvm.sadd.with.overflow.i32(i32 %0, i32 1), !nosanitize !2", "  store i128 %0, ptr %1", "  %9 = call i32 (ptr, ...) @printf(ptr @a)", "  call void %1(ptr @memcpy)",
            "  br label %2\n2:\n  br label %3\n3:\n  ret void", "1:\n  %2 = add i32 %1, 1\n  br label %1, !llvm.loop !4"] {
            assert_eq!(help(text), 0, "{text}");
        }
        assert_eq!(help("  call void @g(ptr byval(%struct.a) align 8 %0)\n  br label %1"), COPIES);
        assert_eq!(help("  %1 = udiv i128 %0, %2"), NUMBERS);
        for (text, right) in [("  ret ptr @own", NUMBERS), ("  ret ptr @owner", 0), ("  ret ptr @other", 0)] {
            assert_eq!(asked(&format!("target triple = \"x86_64-pc-linux-gnu\"\n@own = external thread_local global i32\n@owner = global i32 0\ndefine ptr @f() {{\n{text}\n}}\n"))[0].1, right, "{text}");
        }
        assert_eq!(["memcpy", "__memmove_chk", "fputc_unlocked", "floorl", "__log2f_finite", "__divti3", "__aarch64_cas4_acq", "_mcount", "__asan_load4", "__printf_chk"].map(|one| helps(one) != 0), [true; 10]);
        assert_eq!(["copy", "main", "__init", "__my_log", "mode", "printf", "floored", "open", "__di", "say_hi"].map(helps), [0; 10]);
    }
}
