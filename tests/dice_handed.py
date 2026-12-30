"""Closures that go through generic functions of the project itself, one into the other. Every input is tried here, so it's known what each `t` ever gets.
Wrong: "ok" where something doesn't fit, "mistake" where everything does, and saying nothing.   usage: dice_handed.py COMMAND [functions, 100] [seed]"""
import collections, json, os, random, subprocess, sys, moment
command, count = os.path.abspath(sys.argv[1]), int(sys.argv[2]) if len(sys.argv) > 2 else 100
seed = int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6); pick = random.Random(seed)
HEAD = """#![allow(unused, static_mut_refs)]
fn once<F: Fn(u8) -> u8>(f: F, a: u8) -> u8 { f(a) }
fn twice<F: FnMut(u8) -> u8>(mut f: F, a: u8) -> u8 { let b = f(a); f(b / 2) }
fn some(f: impl Fn(u8) -> u8, a: u8) -> u8 { if a > 99 { f(a / 5) } else { a } }
fn not<F: Fn(u8) -> u8>(_: F, a: u8) -> u8 { a ^ 9 }
fn each<F: FnMut(u8) -> u8>(f: F, a: u8) -> u8 { [a, a / 3, 7].into_iter().map(f).fold(0, |x, y| x ^ y) }
fn both<F: Fn(u8) -> u8, G: Fn(u8) -> u8>(f: F, g: G, a: u8) -> u8 { g(f(a)) }
fn through<F: Fn(u8) -> u8>(f: F, a: u8) -> u8 { once(|b| some(&f, b), a) }
fn dynamic<F: Fn(u8) -> u8>(f: F, a: u8) -> u8 { let g: &dyn Fn(u8) -> u8 = &f; g(a | 1) }
struct Has<F>(F, u8);
impl<F: Fn(u8) -> u8> Has<F> { fn goes(&self, a: u8) -> u8 { (self.0)(a.min(self.1)) } }
fn has<F: Fn(u8) -> u8>(f: F, a: u8) -> u8 { Has(f, 200).goes(a) }
fn back<F: Fn(u8) -> u8>(f: F) -> impl Fn(u8) -> u8 { move |a| f(a / 2) }
"""
def number(names):
    a, k = pick.choice(names), pick.randrange(1, 60)
    return pick.choice([f"{a} % {k}", f"{a} / {k % 7 + 1}", f"{a}.min({k})", f"({a} & {k}) + {k}", f"{a}.wrapping_add({k})", f"{a}", f"{a}.max({k}) - {k}", f"if {a} > {k} {{ {k} }} else {{ {a} }}"])
def value(i, names, deep):
    if deep == 0 or pick.random() < .15: return f"t{i}({number(names)})"
    own = f"v{deep}"; inner = value(i, [*names, own] if pick.random() < .6 else [own], deep - 1); f = f"|{own}: u8| {{ {inner} }}"; a = number(names)
    how = pick.choice(["once", "twice", "some", "not", "each", "both", "through", "dynamic", "has", "back", "let"])
    if how == "both": return f"both({f}, |w{deep}| {value(i, [f'w{deep}', *names], 0)}, {a})"
    if how == "back": return f"back({f})({a})"
    if how == "let": return f"{{ let f{deep} = {f}; once(&f{deep}, {a}) ^ f{deep}(3) }}"
    return f"{how}({f}, {a})"
bodies = [value(i, ["a"], pick.choice([1, 1, 2, 3])) for i in range(count)]
def write(about, first): return HEAD + "\n".join(f"pub fn t{i}(n: u8{about(i)}) -> u8 {{ {first(i)}n }}\npub fn f{i}(a: u8) -> u8 {{ {body} }}" for i, body in enumerate(bodies)) + "\n"
with moment.folder("handed") as top:
    calls = "\n".join(f"for a in 0..=255 {{ f{i}(a); }}" for i in range(count))
    open(top + "/truth.rs", "w").write(write(lambda i: "", lambda i: f"unsafe {{ L[{i}] = L[{i}].min(n as i32); H[{i}] = H[{i}].max(n as i32); }} ") + f"static mut L: [i32; {count}] = [999; {count}]; static mut H: [i32; {count}] = [-1; {count}];\nfn main() {{ {calls}\n unsafe {{ for i in 0..{count} {{ println!(\"{{}} {{}}\", L[i], H[i]); }} }} }}\n")
    made = subprocess.run(["rustc", "--edition=2021", "-Copt-level=1", "-Coverflow-checks=off", "-Cdebug-assertions=off", "-o", top + "/truth", top + "/truth.rs"], capture_output=True, text=True)
    if made.returncode: sys.exit(made.stderr[:3000])
    truth = [tuple(map(int, line.split())) for line in subprocess.run([top + "/truth"], capture_output=True, text=True).stdout.splitlines()]; tally, wrong = collections.Counter(), []
    for cut in 0, 1:
        # the line that's just right, and one that leaves out the biggest number
        lines = [(low, high - cut) if low < high else (low, high) if high >= 0 else (3, 3) for low, high in truth]; path = f"{top}/{cut}.rs"; open(path, "w").write(write(lambda i: f" /* holds: {lines[i][0]}..={lines[i][1]} */", lambda i: ""))
        said = {}
        for one in map(json.loads, subprocess.run([command, "check", path], capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": top + "/cache"}).stdout.splitlines()):
            if one.get("error"): wrong.append(f"an error: {one}")
            if one.get("function"): said[one["function"]] = {each["verdict"] for each in one.get("types", [])}
        for i, (low, high) in enumerate(truth):
            is_right = lines[i] == (low, high) or high < 0; got = said.get(f"f{i}", set()); got = "mistake" if "mistake" in got else "unsure" if "unsure" in got else "ok" if got else "nothing"
            tally[f"{'right' if is_right else 'wrong'}: {got}"] += 1
            if got == "nothing" or got == ("mistake" if is_right else "ok"): wrong.append(f"WRONG {got}, really {low}..={high}, the line says {lines[i]}\n  f{i}: {bodies[i]}")
print("\n".join(wrong[:6])); print(f"seed {seed}: {len(wrong)} WRONG. " + ", ".join(f"{k} {n}" for k, n in sorted(tally.items()))); sys.exit(bool(wrong))
