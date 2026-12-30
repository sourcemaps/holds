"""A function with a limit lies in a global and gets called from there, between loops and calls of the library that need a second try. Every input is tried here.
Wrong: "ok" where one of them doesn't fit, "mistake" where all do, and saying nothing at all.   usage: dice_globals.py COMMAND [functions, 150] [seed] [anything: show what stays unsure]"""
import json, random, subprocess, sys, moment
command, count = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 150
seed = int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6); pick = random.Random(seed)
HEAD = """#![allow(dead_code, unused, static_mut_refs)]
use std::{cell::{Cell, RefCell}, sync::{Arc, LazyLock, Mutex, Once, OnceLock, RwLock, atomic::{AtomicUsize, Ordering}}};
type F = fn(u8) -> u8;
pub fn days(month: u8 /* holds: 1..=12 */) -> u8 { month * 2 }
pub fn other(x: u8) -> u8 { x / 2 }
pub struct Table { pub more: u8, pub run: F }
pub trait Works { fn work(&self, x: u8) -> u8; }
pub struct Worker; impl Works for Worker { fn work(&self, x: u8) -> u8 { days(x % 12 + 1) } }
"""
# the global, and how it's used. A: what goes in, C: a condition, K: a constant
WAYS = [
    ("pub static G: F = days;", "G(A)"), ("pub const G: F = days;", "G(A)"), ("pub static G: [F; 2] = [other, days];", "G[1](A)"), ("pub static G: [F; 2] = [other, days];", "G[usize::from(C)](A)"),
    ("pub static G: Table = Table { more: 3, run: days };", "(G.run)(A)"), ("pub static G: &[Table] = &[Table { more: 3, run: other }, Table { more: 4, run: days }];", "G.iter().find(|one| one.more == 4).map_or(0, |one| (one.run)(A))"),
    ("pub static G: LazyLock<F> = LazyLock::new(|| days);", "G(A)"), ("pub static G: LazyLock<u8> = LazyLock::new(|| days(K));", "*G"), ("pub static G: LazyLock<Vec<F>> = LazyLock::new(|| vec![other, days]);", "G[1](A)"),
    ("pub static G: OnceLock<u8> = OnceLock::new();", "*G.get_or_init(|| days(A))"), ("pub static G: Mutex<F> = Mutex::new(days);", "(*G.lock().unwrap())(A)"), ("pub static mut G: F = days;", "unsafe { G(A) }"),
    ("thread_local! { pub static G: u8 = days(K); }", "G.with(|one| *one)"), ("thread_local! { pub static G: Cell<F> = Cell::new(days); }", "G.with(|one| one.get()(A))"), ("pub static G: Once = Once::new();", "{ G.call_once(|| { days(A); }); 3 }"),
    ("pub static G: RwLock<Vec<F>> = RwLock::new(Vec::new());", "{ G.write().unwrap().push(days); let all = G.read().unwrap(); all.iter().fold(0, |sum, one| sum ^ one(A)) }"),
    ("pub static G: AtomicUsize = AtomicUsize::new(0);", "{ G.store(days as usize, Ordering::SeqCst); let f: F = unsafe { std::mem::transmute(G.load(Ordering::SeqCst)) }; f(A) }"),
    ("pub static G: Mutex<Option<Box<dyn Fn(u8) -> u8 + Send>>> = Mutex::new(None);", "{ *G.lock().unwrap() = Some(Box::new(days)); G.lock().unwrap().as_ref().map_or(0, |one| one(A)) }"),
    ("pub static G: &(dyn Works + Sync) = &Worker;", "G.work(A)"),
]
AROUND = ["E", "{ let mut s = 0u8; for i in 0..x { s = s.wrapping_add(i); } s ^ E }", "{ let r = E; let mut s = r; while s > 3 { s /= 2; } s }", "{ let r = E; for i in 0..y { if i == x { return r; } } r ^ 1 }", "{ let v = vec![x; 3]; v.iter().fold(0u8, |a, b| a ^ b) ^ E }",
          "{ let r = E; r ^ format!(\"{x} {y}\").len() as u8 }", "{ let mut v = vec![y, x, 3]; v.sort(); v[0] ^ E }", "{ let r = E; let text = x.to_string(); text.bytes().filter(|one| *one == b'1').count() as u8 ^ r }"]
def value():
    v = pick.choice("xy"); a, b = pick.randrange(1, 16), pick.randrange(0, 3); of = lambda x, y: x if v == "x" else y
    return pick.choice([(v, of), (f"{v} % {a} + {b}", lambda x, y: of(x, y) % a + b), (f"({v} & 7) + {b}", lambda x, y: (of(x, y) & 7) + b), (f"{v}.clamp({b}, {a + 2})", lambda x, y: min(max(of(x, y), b), a + 2)),
                        (f"{v} / {a + 15} + {b}", lambda x, y: of(x, y) // (a + 15) + b), (f"{a}", lambda x, y: a), (f"{v}.min({a}) + {b}", lambda x, y: min(of(x, y), a) + b)])
text, truth = [HEAD], {}
for i in range(count):
    (made, used), (put, of), around = pick.choice(WAYS), value(), pick.choice(AROUND); limit, k = pick.randrange(256), pick.randrange(0, 15)
    gets = lambda x, y: k if "K" in made else (of(x, y) % 12 + 1) if "work" in used else of(x, y)
    is_reached = lambda x, y: "C" not in used or x > limit
    truth[f"f{i}"] = any(is_reached(x, y) and not 1 <= gets(x, y) <= 12 for x in range(256) for y in range(256))
    used = used.replace("usize::from(C)", f"usize::from(x > {limit})").replace("(A)", f"({put})").replace("G", f"G{i}")
    text += [made.replace("K", str(k)).replace(" G", f" G{i}"), f"pub fn f{i}(x: u8, y: u8) -> u8 {{ {around.replace('E', used)} }}"]
with moment.folder("globals") as folder:
    open(folder + "/lib.rs", "w").write("\n".join(text) + "\n"); ran = subprocess.run([command, "check", folder + "/lib.rs"], capture_output=True, text=True)
all_ = list(map(json.loads, ran.stdout.splitlines())); said = {one["function"]: one for one in all_ if one["function"]}; loose = {one.get("name") for one in all_ if not one["function"]}
if ran.returncode > 3 or any("error" in one and not one.get("name") for one in all_): sys.exit(f"seed {seed}: {[one for one in all_ if 'error' in one][:3]} {ran.stderr[-300:]}")
wrong, sure = 0, 0
for name, is_wrong in truth.items():
    found = {one["verdict"] for one in said[name].get("types") or [] if one["what"] in ("calls days", "calls work")}; at = 2 * int(name[1:]) + 1
    verdict = "mistake" if "mistake" in found else "unsure" if "unsure" in found else "ok" if found else "silent"
    is_elsewhere = "G" + name[1:] in loose or "work" in text[at + 1]  # somebody else answers for it
    sure += verdict in ("ok", "mistake")
    if verdict == ("ok" if is_wrong else "mistake") or verdict == "silent" and is_wrong and not is_elsewhere:
        wrong += 1; print(f"{name} is {'wrong' if is_wrong else 'right'}, not {verdict}:\n  {text[at]}\n  {text[at + 1]}")
    elif verdict == "unsure" and len(sys.argv) > 4: print(f"unsure, {'wrong' if is_wrong else 'right'}: {text[at]} {text[at + 1]}")
print(f"seed {seed}: {count} functions, {sum(truth.values())} of them wrong, {sure} decided, {wrong} WRONG"); sys.exit(wrong > 0)
