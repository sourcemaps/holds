"""Random functions that catch panics (`catch_unwind`, `resume_unwind`, `AssertUnwindSafe`) or inspect `std::thread::panicking()` in `Drop`.
Every function is run for real across all inputs 0..=255 so the true argument ranges, return ranges, and outside needs are known.
Wrong: "ok" where a real run exceeds the range, "mistake" where none does, "kept" where an outside need really runs, "broken" where none does, or silence.
usage: dice_crash.py COMMAND [functions, 80] [seed]"""
import collections, json, os, random, subprocess, sys, moment

command, count = os.path.abspath(sys.argv[1]), int(sys.argv[2]) if len(sys.argv) > 2 else 80
seed = int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6)
pick = random.Random(seed)

HEAD = """#![allow(unused, static_mut_refs, arithmetic_overflow, unconditional_panic)]
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
struct OnDrop<F: FnMut()>(Option<F>);
impl<F: FnMut()> Drop for OnDrop<F> {
    fn drop(&mut self) { if let Some(mut f) = self.0.take() { f(); } }
}
fn guard<F: FnMut()>(f: F) -> OnDrop<F> { OnDrop(Some(f)) }
"""

def num(var="x"):
    k = pick.choice([1, 2, 3, 5, 7, 10, 12, 13, 15, 20, 50])
    return pick.choice([
        f"{k}", f"{var} % {k} + 1", f"{var} % {k}", f"{var}.min({k})",
        f"({var} / {pick.choice([2, 3, 5, 10, 20])})", f"if {var} > {k} {{ {pick.choice([1, 5, 12, 13, 20])} }} else {{ {pick.choice([1, 3, 12, 14])} }}",
    ])

def maybe_panic(var="x"):
    k = pick.choice([0, 1, 3, 10, 50, 100, 200, 255])
    return pick.choice([
        f"if {var} > {k} {{ panic!(); }}",
        f"assert!({var} <= {k});",
        f"let _ = 100u8 / ({var}.saturating_sub({k}));",
        f"let _ = [1u8, 2][({var} > {k}) as usize * 2];",
        "panic!();",
        "let _ = 1;",
    ])

def make_fn(i):
    kind = pick.choice([
        "after_catch", "branch_catch", "match_catch", "mut_catch",
        "nested_catch", "drop_panicking", "drop_in_catch", "drop_forget",
        "needs_drop", "needs_after_catch",
    ])
    a, b, c = num(), num(), num()
    p, p2 = maybe_panic(), maybe_panic()
    if kind == "after_catch":
        return ("call", kind, f"let _ = catch_unwind(|| {{ {p} }}); t{i}({a})")
    if kind == "branch_catch":
        return ("call", kind, f"if catch_unwind(|| {{ {p} }}).is_err() {{ t{i}({a}) }} else {{ t{i}({b}) }}")
    if kind == "match_catch":
        return ("call", kind, f"match catch_unwind(|| {{ {p} {a} }}) {{ Ok(v) => t{i}(v), Err(_) => t{i}({b}) }}")
    if kind == "mut_catch":
        return ("call", kind, f"let mut v: u8 = {a}; let _ = catch_unwind(AssertUnwindSafe(|| {{ v = {b}; {p} v = {c}; }})); t{i}(v)")
    if kind == "nested_catch":
        return ("call", kind, f"let outer = catch_unwind(|| {{ let r = catch_unwind(|| {{ {p} }}); if let Err(e) = r {{ if x % 2 == 0 {{ resume_unwind(e) }} }} }}); if outer.is_err() {{ t{i}({a}) }} else {{ t{i}({b}) }}")
    if kind == "drop_panicking":
        cond = pick.choice(["std::thread::panicking()", "!std::thread::panicking()", "true"])
        return ("call", kind, f"let _g = guard(|| {{ if {cond} {{ t{i}({a}); }} }}); {p} {b}")
    if kind == "drop_in_catch":
        cond = pick.choice(["std::thread::panicking()", "!std::thread::panicking()"])
        return ("call", kind, f"let _ = catch_unwind(|| {{ let _g = guard(|| {{ if {cond} {{ t{i}({a}); }} }}); {p} }}); {b}")
    if kind == "drop_forget":
        return ("call", kind, f"let g = guard(|| {{ t{i}({a}); }}); {p} std::mem::forget(g); {b}")
    if kind == "needs_drop":
        cond = pick.choice(["std::thread::panicking()", "!std::thread::panicking()", "true"])
        return ("needs", kind, f"let _g = guard(|| {{ if {cond} {{ need{i}(); }} }}); {p} x")
    return ("needs", kind, f"if catch_unwind(|| {{ {p} }}).is_err() {{ need{i}(); }} x")

items = [make_fn(i) for i in range(count)]

def write_truth():
    parts = [HEAD, f"static mut L: [i32; {count}] = [999; {count}]; static mut H: [i32; {count}] = [-1; {count}]; static mut RAN: [bool; {count}] = [false; {count}];\n"]
    for i, (mode, _, body) in enumerate(items):
        if mode == "call":
            parts.append(f"pub fn t{i}(n: u8) -> u8 {{ unsafe {{ L[{i}] = L[{i}].min(n as i32); H[{i}] = H[{i}].max(n as i32); }} n }}\n")
        else:
            parts.append(f"fn need{i}() {{ unsafe {{ RAN[{i}] = true; }} }}\n")
        parts.append(f"pub fn f{i}(x: u8) -> u8 {{ {body} }}\n")
    calls = "\n".join(f"  for x in 0..=255u8 {{ let _ = catch_unwind(|| f{i}(x)); }}" for i in range(count))
    parts.append(f"fn main() {{ std::panic::set_hook(Box::new(|_| {{}}));\n{calls}\n  unsafe {{ for i in 0..{count} {{ println!(\"{{}} {{}} {{}}\", L[i], H[i], RAN[i] as u8); }} }}\n}}\n")
    return "".join(parts)

def write_check(cut, truth):
    parts = [HEAD]
    lines = {}
    for i, (mode, _, body) in enumerate(items):
        low, high, ran = truth[i]
        if mode == "call":
            lo, hi = (low, high - cut) if low < high else (low, high) if high >= 0 else (1, 12)
            lines[i] = (lo, hi)
            parts.append(f"pub fn t{i}(n: u8 /* holds: {lo}..={hi} */) -> u8 {{ n }}\n")
            parts.append(f"pub fn f{i}(x: u8) -> u8 {{ {body} }}\n")
        else:
            parts.append(f"fn need{i}() {{ let _ = std::time::Instant::now(); }}\n")
            parts.append(f"// holds: uses nothing\npub fn f{i}(x: u8) -> u8 {{ {body} }}\n")
    return "".join(parts), lines

with moment.folder("crash") as top:
    open(top + "/truth.rs", "w").write(write_truth())
    built = subprocess.run(["rustc", "--edition=2021", "-Copt-level=1", "-Coverflow-checks=off", "-o", top + "/truth", top + "/truth.rs"], capture_output=True, text=True)
    if built.returncode:
        sys.exit(f"seed {seed}: {built.stderr[:3000]}")
    truth = [tuple(map(int, line.split())) for line in subprocess.run([top + "/truth"], capture_output=True, text=True).stdout.splitlines()]
    assert len(truth) == count
    tally, wrong = collections.Counter(), []
    for cut in (0, 1):
        src, lines = write_check(cut, truth)
        path = f"{top}/c{cut}.rs"
        open(path, "w").write(src)
        ran = subprocess.run([command, "check", path], capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": top + "/cache"})
        said = {}
        for one in map(json.loads, ran.stdout.splitlines()):
            if one.get("error"):
                wrong.append(f"error: {one}")
            if one.get("function"):
                said[one["function"]] = one
        for i, (mode, kind, body) in enumerate(items):
            one = said.get(f"f{i}")
            if not one:
                wrong.append(f"MISSING f{i} ({kind})")
                continue
            low, high, ran_need = truth[i]
            if mode == "call":
                verdicts = {t["verdict"] for t in one.get("types", [])}
                got = "mistake" if "mistake" in verdicts else "unsure" if "unsure" in verdicts else "ok" if verdicts else "silent"
                is_right = lines[i] == (low, high) or high < 0
                tally[f"{'right' if is_right else 'wrong'}: {got}"] += 1
                if got == "silent" or got == ("mistake" if is_right else "ok"):
                    wrong.append(f"WRONG {got} ({kind}), real {low}..={high}, limit {lines[i]}\n  f{i}: {body}")
            elif cut == 0:
                got = one.get("promise") or "silent"
                tally[f"needs({'ran' if ran_need else 'never'}): {got}"] += 1
                if got == "silent" or (ran_need and got == "kept") or (not ran_need and got == "broken"):
                    wrong.append(f"WRONG promise={got} ({kind}), ran={ran_need}\n  f{i}: {body}")

print("\n".join(wrong[:8]))
print(f"seed {seed}: {len(wrong)} WRONG. " + ", ".join(f"{k} {n}" for k, n in sorted(tally.items())))
sys.exit(bool(wrong))
