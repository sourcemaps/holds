"""Values that get set by code, such as `static G: LazyLock<u8> = LazyLock::new(|| days(3))`, some of them with a function or another value in the same line.
Wrong: "ok" where a month doesn't fit, "mistake" where all do, and saying nothing at all.   usage: dice_values.py COMMAND [values, 150] [seed] [anything: show what stays unsure]"""
import json, random, subprocess, sys, moment
command, count = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 150
seed = int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6); pick = random.Random(seed)
HEAD = """#![allow(dead_code, unused, static_mut_refs)]
use std::{collections::HashMap, sync::{LazyLock, Mutex, atomic::{AtomicU8, Ordering}}};
pub type F = fn(u8) -> u8;
pub fn days(month: u8 /* holds: 1..=12 */) -> u8 { month * 2 }
pub static COUNT: AtomicU8 = AtomicU8::new(3);
pub fn count(x: u8) { COUNT.store(x, Ordering::SeqCst) }
pub static THREE: LazyLock<u8> = LazyLock::new(|| 3);
pub static MANY: LazyLock<Vec<u8>> = LazyLock::new(|| (0..20).collect());
pub fn half(x: u8) -> u8 { x / 2 }
"""
def number():
    """A number, and all that it can be."""
    a, b = pick.randrange(0, 15), pick.randrange(1, 14)
    return pick.choice([(f"{a}", {a}), (f"*THREE + {a}", {3 + a}), (f"MANY[{a}]", {a}), (f"half({a})", {a // 2}), (f"std::env::args().count() as u8 % {b} + {a}", set(range(a, a + b))), (f"COUNT.load(Ordering::SeqCst) % {b} + {a}", set(range(a, a + b))),
                        (f"\"{'x' * a}\".len() as u8", {a}), (f"[{a}, {b}, 7].into_iter().max().unwrap()", {max(a, b, 7)}), (f"{{ let mut s = 0; let mut i = 0; while i < {a} {{ i += 1; s += 1; }} s }}", {a})])
def code():
    """An expression that calls `days`, and what it calls it with."""
    (n, all_), (m, more), a, b = number(), number(), pick.randrange(0, 4), pick.randrange(8, 15)
    return pick.choice([(f"days({n})", all_), (f"{{ let x = {n}; days(x) }}", all_), (f"days({n}) ^ days({m})", all_ | more), (f"({a}..={b}).map(days).fold(0, |a, b| a ^ b)", set(range(a, b + 1))), (f"({a}..{b}).map(|x| days(x)).fold(0, |a, b| a ^ b)", set(range(a, b))),
                        (f"{{ let f = |x: u8| days(x % {b} + {a}); f({n}) ^ f({m}) }}", {x % b + a for x in all_ | more}), (f"{{ let x = {n}; if x > {b} {{ days({m}) }} else {{ 3 }} }}", more if any(x > b for x in all_) else set()),
                        (f"{{ let x = {n}; if x >= 1 && x <= {b} {{ days(x) }} else {{ x }} }}", {x for x in all_ if 1 <= x <= b}), (f"{{ static IN: LazyLock<u8> = LazyLock::new(|| days({n})); *IN }}", all_), (f"Some({n}).map(days).unwrap_or(1)", all_),
                        (f"{{ let mut s = 0u8; for i in 0..{b} {{ s ^= days(i % {b} + {a}); }} s }}", {i + a for i in range(b)}), (f"{{ let mut all = HashMap::new(); all.insert(1, {n}); days(all[&1]) }}", all_), (f"{{ let v: Vec<u8> = vec![{n}, {m}]; v.iter().map(|one| days(*one)).fold(0, |a, b| a ^ b) }}", all_ | more)])
WAYS = ["pub static G: LazyLock<u8> = LazyLock::new(|| E);", "pub static G: fn() -> u8 = || E;", "pub static G: LazyLock<Mutex<u8>> = LazyLock::new(|| Mutex::new(E));", "pub static G: LazyLock<Vec<u8>> = LazyLock::new(|| vec![E, 3]);", "pub const G: fn() -> u8 = || E;",
        "thread_local! { pub static G: u8 = E; }", "pub static G: LazyLock<HashMap<u8, u8>> = LazyLock::new(|| {\n    let mut all = HashMap::new();\n    all.insert(3, E);\n    all\n});", "pub static G: (u8, fn() -> u8) = (3, || E);"]
MORE = ["", "", " pub fn f() -> u8 { E }", " pub static H: LazyLock<u8> = LazyLock::new(|| E);", " pub fn f() -> u8 { 3 }", " pub static H: F = |x| days(x % 12 + 1);", "\npub fn f() -> u8 { E }"]
text, truth = [HEAD], {}
for i in range(count):
    way, more, (put, gets), (put2, gets2) = pick.choice(WAYS), pick.choice(MORE), code(), code()
    line = way.replace("E", put, 1) if "E" in way else way
    truth[f"G{i}"] = (any(not 1 <= x <= 12 for x in gets), i)
    if "E" in more: truth[f"{'f' if 'fn f' in more else 'H'}{i}"] = (any(not 1 <= x <= 12 for x in gets2), i)
    text.append((way.replace(" G", f" G{i}").replace("E", "\0", 1).replace("\0", put) + more.replace(" f()", f" f{i}()").replace(" H", f" H{i}").replace("E", "\0", 1).replace("\0", put2)))
with moment.folder("values") as folder:
    open(folder + "/lib.rs", "w").write("\n".join(text) + "\n"); ran = subprocess.run([command, "check", folder + "/lib.rs"], capture_output=True, text=True)
all_ = list(map(json.loads, ran.stdout.splitlines()))
if ran.returncode > 2 or not all_: sys.exit(f"seed {seed}: {[one for one in all_ if 'error' in one][:3]} {ran.stderr[-300:]}")
said, unclear, owner, line = {}, set(), {}, HEAD.count("\n") + 2
for i, one in enumerate(text[1:]):
    # Whatever follows a value begins in its last line, or in the next one. An `IN` that begins in a line of its own answers for itself, and so for the one around it
    for at, part in enumerate(one.split("\n")):
        owner[line + at] = f"f{i}" if "pub fn" in part and "static IN" not in part.split("pub fn")[0] else f"G{i}"
        if part.count("static IN") > 1: unclear.add(line + at)
    line += one.count("\n") + 1
for one in all_:
    found = [one] if not one["function"] else one.get("types") or []
    name = one["function"] or one["name"]
    # Two of them in one line have the same name, and nobody can tell whose mistake it is
    is_unclear = name.startswith("IN:") and one["line"] in unclear
    said.setdefault(owner[one["line"]] if name.startswith("IN:") else name, set()).update("either" if is_unclear and each["verdict"] == "mistake" else each["verdict"] for each in found if each["what"] == "calls days")
wrong, sure = 0, 0
for name, (is_wrong, at) in truth.items():
    found, near = said.get(name, set()), [one for one, (_, spot) in truth.items() if spot == at]
    # Somebody in there has made the mistake, so one of them has to be wrong
    if any("either" in said.get(one, ()) for one in near): found = found | {"mistake" if is_wrong or not any(truth[one][0] for one in near) else "unsure"}
    verdict = "mistake" if "mistake" in found else "unsure" if "unsure" in found else "ok" if found else "silent"
    sure += verdict in ("ok", "mistake")
    # What nobody can tell apart in one line may stand at the other one
    is_said = any(one != name and spot == at and "unsure" in said.get(one, ()) for one, (_, spot) in truth.items())
    if verdict == ("ok" if is_wrong else "mistake") or verdict == "silent" and not is_said:
        wrong += 1; print(f"{name} is {'wrong' if is_wrong else 'right'}, not {verdict}:\n  {text[at + 1]}")
    elif verdict == "unsure" and len(sys.argv) > 4: print(f"unsure, {'wrong' if is_wrong else 'right'}: {name} {text[at + 1]}")
print(f"seed {seed}: {len(truth)} values and functions, {sum(one[0] for one in truth.values())} of them wrong, {sure} decided, {wrong} WRONG"); sys.exit(wrong > 0)
