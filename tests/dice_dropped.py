"""Macros that leave out what they get, unless a feature is on: `left!(all.iter().map(days))`. Each function names something with a limit in there, by one of its names and in one of many ways.
With the feature it really runs, and says so when it got a number that doesn't fit. Then the line can't be fine, and nobody may be silent about it.   usage: dice_dropped.py HOLDS [functions, 150] [seed]"""
import collections, json, os, random, subprocess, sys, moment
holds, much, seed = os.path.abspath(sys.argv[1]), int(sys.argv[2]) if len(sys.argv) > 2 else 150, int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6); pick = random.Random(seed)
SAY = 'if m < 1 || m > 12 { BAD.with(|x| x.set(true)); } m'
HEAD = f"""#![allow(warnings)]
use std::cell::Cell; thread_local! {{ pub static BAD: Cell<bool> = const {{ Cell::new(false) }}; }}
pub fn days(m: u8 /* holds: 1..=12 */) -> u8 {{ {SAY} }}
pub mod shelf {{ use super::BAD; pub fn count(m: u8 /* holds: 1..=12 */) -> u8 {{ {SAY} }} pub struct Row; impl Row {{ pub fn new(m: u8 /* holds: 1..=12 */) -> u8 {{ {SAY} }} }} }}
macro_rules! kind {{ ($n:ident) => {{ pub struct $n; }} }}
kind!(Month);
impl Month {{ pub fn new(m: u8 /* holds: 1..=12 */) -> u8 {{ {SAY} }} }}
pub struct Plain; impl Plain {{ pub fn new(m: u8 /* holds: 1..=12 */) -> u8 {{ {SAY} }} }} pub type Other = Plain;
"""
# In the library, and in the program beside it. NAME is the library's own one
NAMES = {"lib": ["days", "crate::days", "self::days", "shelf::count", "crate::shelf::count", "shelf::Row::new", "Month::new", "crate::Month::new", "<Month>::new", "Plain::new", "Other::new", "<Plain>::new", "<self::Plain>::new"],
         "bin": ["dropped::days", "dropped::shelf::count", "dropped::Month::new", "again", "count", "shelf::Row::new", "all::days", "Month::new", "Kind::new"]}
USES = "use dropped::{days as again, shelf, shelf::count, Month, Plain as Kind}; use dropped as all; use dropped::BAD;\n"
WAYS = ["F(N)", "(F)(N)", "[Nu8].into_iter().map(F).sum::<u8>()", "{ let f = F; f(N) }", "Some(Nu8).map_or(0, F)", "{ let f: fn(u8) -> u8 = F; f(N) }", "[F][0](N)", "(|x| F(x))(N)", "{ let x = N; F(x) }", "[1u8, N].iter().copied().map(F).fold(0, |a, b| a ^ b)", "F(F(N) & 7 | 1)", "(F, 1).0(N)", "std::convert::identity(F)(N)", "vec![F(N)][0]", "if F(N) > 1 { 1 } else { 2 }"]
MACROS = """macro_rules! left { ($e:expr) => { { #[cfg(feature = "on")] { return $e; } 3u8 } } }
macro_rules! all_of { ($($t:tt)*) => { { #[cfg(feature = "on")] { return { $($t)* }; } 3u8 } } }
macro_rules! deep { ($($t:tt)*) => { left!({ $($t)* }) } }
macro_rules! by_attr { ($e:expr) => { { #[cfg_attr(unix, cfg(feature = "on"))] { return $e; } 3u8 } } }
macro_rules! arms { ($e:expr) => { match () { #[cfg(feature = "on")] () => $e, #[cfg(not(feature = "on"))] () => 3u8 } } }
macro_rules! given { ($when:meta, $e:expr) => { { #[cfg($when)] { return $e; } 3u8 } } }
macro_rules! shown { ($e:expr) => { $e } }
"""
CALLS = ["left!(X)", "left!{X}", "all_of!(X)", "all_of![X]", "deep!(X)", "by_attr!(X)", "arms!(X)", "given!(feature = \"on\", X)", "shown!(left!(X))", "left!(shown!(X))", "shown!(X)", "left!(/* a */ X)", "left!(\n    X\n)"]
bad = 0; tally = collections.Counter()
with moment.folder("dropped") as top:
    texts, all = {"lib": HEAD + MACROS, "bin": "#![allow(warnings)]\n" + USES + MACROS}, []
    for number in range(much):
        where = pick.choice(["lib", "lib", "bin"]); name, way, call = pick.choice(NAMES[where]), pick.choice(WAYS), pick.choice(CALLS); n = pick.choice([13, 0, 200, 13, 3])
        body = call.replace("X", way.replace("F", name).replace("N", str(n))); texts[where] += f"pub fn f{number}() -> u8 {{ {body} }}\n"; all.append((f"f{number}", where, body, n))
    runs = "".join(f"    {'dropped::' if where == 'lib' else ''}{name}(); if BAD.with(|x| x.replace(false)) {{ println!(\"{name}\"); }}\n" for name, where, _, _ in all)
    os.makedirs(top + "/src"); open(top + "/Cargo.toml", "w").write('[package]\nname = "dropped"\nversion = "0.1.0"\nedition = "2021"\n[features]\non = []\n[workspace]\n')
    open(top + "/src/lib.rs", "w").write(texts["lib"]); open(top + "/src/main.rs", "w").write(texts["bin"] + "fn main() {\n" + runs + "}\n")
    for one in (["--crate-name=dropped", "--crate-type=rlib", "src/lib.rs"], ["--extern=dropped=" + top + "/libdropped.rlib", "-o", "run", "src/main.rs"]):
        ran = subprocess.run(["rustc", "--edition=2021", '--cfg=feature="on"', *one], cwd=top, capture_output=True, text=True)
        if ran.returncode: sys.exit(ran.stderr[:1500])
    loud = set(subprocess.run([top + "/run"], capture_output=True, text=True).stdout.split())
    said = subprocess.run([holds, "check", "--json", top], capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": top + "/cache"}).stdout
    answers = {one["function"]: [each["verdict"] for each in one.get("types", [])] for one in map(json.loads, said.splitlines()) if one.get("function")}
    for name, where, body, n in all:
        verdicts = answers.get(name, []); is_silent = not set(verdicts) - {"ok"}; tally[f"{'loud' if name in loud else 'quiet'} {'silent' if not verdicts else 'ok' if is_silent else 'said'}"] += 1
        if name in loud and is_silent or name not in loud and "mistake" in verdicts: bad += 1; bad < 13 and print(f"{name} in the {where}: {verdicts}\n   {body}")
print(f"seed {seed}: {len(all)} functions, {len(loud)} loud, {bad} WRONG.", ", ".join(f"{one}: {count}" for one, count in sorted(tally.items()))); sys.exit(bad > 0)
