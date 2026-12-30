"""Does a function ever get to what it mentions? Random conditions around something that prints; every input gets tried here. "kept" is wrong if one
of them gets there, and "broken" if none does.   usage: dice_reach.py COMMAND [functions, 200] [seed] [anything: show what stays open]"""
import json, os, random, subprocess, sys, moment
command, count = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 200
seed = int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6); pick = random.Random(seed); n = lambda top=256: pick.randrange(top)
HEAD = """#![allow(dead_code, unused)]
use std::sync::{Mutex, Once};
fn noisy() -> u8 { println!("x"); 3 }
fn quiet() -> u8 { 1 }
struct Loud;
impl std::fmt::Display for Loud { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { println!("x"); f.write_str("n") } }
impl Drop for Loud { fn drop(&mut self) { println!("x"); } }
trait Speak { fn first(&self) -> u8 { 1 } fn speak(&self) -> u8; }
impl Speak for u8 { fn speak(&self) -> u8 { noisy() } }
impl Speak for u16 { fn speak(&self) -> u8 { 2 } }
static NEVER: Once = Once::new();
static LIST: [fn() -> u8; 2] = [quiet, noisy];
static KEPT: Mutex<fn() -> u8> = Mutex::new(noisy);
struct Perhaps(bool);
impl std::fmt::Display for Perhaps { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { if self.0 { println!("x"); } f.write_str("n") } }
static START: Once = Once::new();
static PAIRS: [(u8, fn() -> u8); 2] = [(1, quiet), (2, || noisy() + 1)];
#[inline(never)] fn calls(f: &dyn Fn() -> u8) -> u8 { f() }
fn told(tell: bool) -> u8 { if tell { noisy() } else { 1 } }
fn chosen(tell: bool) -> fn() -> u8 { if tell { noisy } else { quiet } }
fn boxed(tell: bool) -> Box<dyn Speak> { if tell { Box::new(1u8) } else { Box::new(1u16) } }
fn deep(n: u8, tell: bool) -> u8 { if n == 0 { told(tell) } else { deep(n - 1, tell) } }
"""
def condition(depth=0):
    if depth < 2 and pick.random() < 0.45:
        (a, f), (b, g) = condition(depth + 1), condition(depth + 1); way = pick.choice(["&&", "||", "!&&"])
        return (f"({a} && {b})", lambda x, y: f(x, y) and g(x, y)) if way == "&&" else (f"({a} || {b})", lambda x, y: f(x, y) or g(x, y)) if way == "||" else (f"(!{a} && {b})", lambda x, y: not f(x, y) and g(x, y))
    v, w = pick.choice([("x", "y"), ("y", "x")]); a, b, c = n(), n(), n(12) + 1; of = lambda x, y: x if v == "x" else y
    return pick.choice([
        (f"({v} > {a})", lambda x, y: of(x, y) > a), (f"({v} < {b})", lambda x, y: of(x, y) < b), (f"({v} % {c} == {b % 14})", lambda x, y: of(x, y) % c == b % 14),
        (f"({v} & {a} == {b})", lambda x, y: of(x, y) & a == b), (f"(x == y)", lambda x, y: x == y), (f"({v}.wrapping_mul({v}) == {b})", lambda x, y: of(x, y) ** 2 % 256 == b),
        (f"({v}.checked_add({a}).is_none())", lambda x, y: of(x, y) + a > 255), (f"({v} / {c} > {b % 60})", lambda x, y: of(x, y) // c > b % 60), (f"(u16::from(x) + u16::from(y) > {b * 2 + 9})", lambda x, y: x + y > b * 2 + 9)])
WAYS = ["if C { noisy() } else { 0 }", "told(C)", "C.then(noisy).unwrap_or(1)", "chosen(C)()", "boxed(C).speak()", "boxed(C).first()", "deep(3, C)", "LIST[usize::from(C)]()", "if C { Loud.to_string().len() as u8 } else { 2 }", "Some(1).filter(|_| C).map_or(0, |_| noisy())",
        "{ let f = || noisy(); if C { f() } else { 1 } }", "{ if C { NEVER.call_once(|| { noisy(); }) } 1 }", "{ let l = Loud; if C { drop(l) } else { std::mem::forget(l) } 1 }", "(0..3).filter(|_| C).map(|_| noisy()).count() as u8", "{ let k = KEPT.lock().map_or(1, |k| if C { k() } else { 1 }); k }",
        "match C { true => std::thread::spawn(noisy).join().unwrap_or(1), false => 0 }", "vec![quiet as fn() -> u8, noisy].into_iter().nth(usize::from(C)).map_or(0, |f| f())",
        "std::thread::spawn(move || if C { noisy() } else { 0 }).join().unwrap_or(1)", "{ use std::fmt::Write; let mut s = String::new(); let _ = write!(s, \"{}\", Perhaps(C)); s.len() as u8 }", "calls(&|| if C { noisy() } else { 1 })",
        "{ START.call_once(|| if C { noisy(); }); 1 }", "[Perhaps(false), Perhaps(C)][usize::from(y) % 2].to_string().len() as u8", "PAIRS[usize::from(C)].1()", "{ let f: &dyn Fn(bool) -> u8 = &told; f(C) }"]
QUIET = {"boxed(C).first()"}
text, truth = [HEAD], {}
for i in range(count):
    terms, reached = [], False
    for _ in range(pick.choice([1, 1, 2])):
        way = pick.choice(WAYS); said, f = condition(); terms.append(f"({way.replace('C', said)})")
        # the second one of a list only gets its turn with an odd y
        reached |= way not in QUIET and any(f(x, y) for x in range(256) for y in (range(1, 256, 2) if way.startswith("[Perhaps") else range(256)))
    truth[f"f{i}"] = reached
    text.append(f"// holds: uses waits, threads, process, environment\npub fn f{i}(x: u8, y: u8) -> u8 {{ {' ^ '.join(terms)} }}")
with moment.folder("reach") as folder:
    open(folder + "/lib.rs", "w").write("\n".join(text) + "\n"); ran = subprocess.run([command, "check", folder + "/lib.rs"], capture_output=True, text=True)
    said = {one["function"]: one for one in map(json.loads, ran.stdout.splitlines()) if one["function"]}
    if any("error" in json.loads(line) for line in ran.stdout.splitlines()) or ran.returncode > 2: sys.exit(f"seed {seed}: {[line for line in ran.stdout.splitlines() if '"error"' in line][:3]} {ran.stderr[-300:]}")
wrong, sure = 0, 0
for name, reached in truth.items():
    promise = said[name]["promise"]; sure += promise != "open"
    if promise == ("kept" if reached else "broken") or reached and "prints" not in said[name]["needs"] and not said[name]["open"]:
        wrong += 1; print(f"{name} is {'broken' if reached else 'kept'}, not {promise}: {text[int(name[1:]) + 1].splitlines()[1]}")
if len(sys.argv) > 4: print("open:", *[text[int(name[1:]) + 1].splitlines()[1] for name, r in truth.items() if said[name]["promise"] == "open"], sep="\n  ")
print(f"seed {seed}: {count} functions, {sum(truth.values())} of them get there, {sure} decided, {wrong} WRONG"); sys.exit(wrong > 0)
