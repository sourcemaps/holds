"""Does each call get the right answer, on its own line? Random functions with many calls, and a real release build with default settings
that notes for all inputs which call ever gets a value outside of its line.   usage: dice_places.py COMMAND [functions, 120] [seed]"""
import collections, json, os, random, re, subprocess, sys, moment
command, count = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 120
seed = int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6); pick = random.Random(seed)
kinds = [(1, 12), (0, 9), (3, 200), (10, 255), (0, 255)]; ids = []  # ids: (function, line in its text)
def number(names, depth=0):
    if depth > 2 or pick.random() < 0.35: return pick.choice(names + [f"{pick.randrange(256)}u8"])
    a, b = number(names, depth + 1), number(names, depth + 1)
    return pick.choice([f"{a}.wrapping_add({b})", f"({a} % {pick.randrange(2, 30)})", f"({a} / {pick.randrange(2, 30)})", f"{a}.min({b})", f"{a}.max({b})", f"({a} ^ {b})", f"({a} & {b})", f"(if {a} > {b} {{ {a} }} else {{ {b} }})", f"({a} % 12 + 1)", f"{a}.saturating_sub({b})"])
def call(k, text, truth, check):  # one mention of h{k}: as holds sees it, or with a note behind it
    return f"{{ let v = {text}; see({check}, v >= {kinds[k][0]} && v <= {kinds[k][1]}); h{k}(v) }}" if truth else f"h{k}({text})"
def handed(k, truth, check): return f"|v| {{ see({check}, v >= {kinds[k][0]} && v <= {kinds[k][1]}); h{k}(v) }}" if truth else f"h{k}"
def body(i):  # the lines of one function, each as holds sees it and as the real build does
    out, names = [], ["a", "b"]
    for n in range(pick.randrange(2, 6)):
        k, x, y, how = pick.randrange(len(kinds)), number(names), number(names), pick.randrange(14); me = len(ids); ids.append((i, len(out) + 1))
        forms = [lambda t: f"let x{n} = {call(k, x, t, me)};", lambda t: f"let x{n} = if {x} > {y} {{ {call(k, x, t, me)} }} else {{ 1 }};", lambda t: f"let f{n} = |z: u8| {call(k, x + '.wrapping_add(z)', t, me)}; let x{n} = f{n}({y});",
                 lambda t: f"let x{n} = Some({x}).map({handed(k, t, me)}).unwrap_or(0);", lambda t: f"let x{n} = {y}.checked_sub({x}).map_or(7, {handed(k, t, me)});", lambda t: f"let mut x{n} = 0u8; for z in 0..({x} % 5) {{ x{n} ^= {call(k, 'z', t, me)}; }}",
                 lambda t: f"let x{n} = {call(k, x, t, me) if t else f'by!(h{k}, {x})'};", lambda t: f"let x{n} = match {x} {{ 0 => 3, z @ 1..=12 => {call(k, 'z', t, me)}, z => z }};", lambda t: f"let x{n} = [{x}, {y}].into_iter().map(|z| {call(k, 'z', t, me)}).fold(0u8, |p, q| p ^ q);",
                 lambda t: f"let x{n} = On({y}).{'plain' if t else f'go{k}'}({call(k, x, t, me) if t else x});", lambda t: f"let x{n}: u8 = {{ let v = [{x}; 2]; let s: &[u8] = &v; s.iter().copied().map({handed(k, t, me)}).max().unwrap_or(0) }};",
                 lambda t: f"let x{n} = same::<u8>({call(k, x, t, me)});", lambda t: f"let x{n} = {{ let w = Box::new({x}); {call(k, '*w', t, me)} }};", lambda t: f"let x{n} = if {x} > {y} && {y} > {x} {{ {call(k, x, t, me)} }} else {{ {y} }};"]
        out.append([forms[how](t) for t in (False, True)]); names.append(f"x{n}")
        if pick.random() < 0.2: j = pick.choice(names); m = pick.randrange(256); out.append([f"if {j} == {m} {{ return 1; }}"] * 2)
    out.append([" ^ ".join(names)] * 2); return out
bodies = [body(i) for i in range(count)]
def text(truth):
    helps = [f"pub fn h{k}(n: u8{'' if truth else f' /* holds: {lo}..={hi} */'}) -> u8 {{ n.rotate_left({k}) ^ {k * 7} }}" for k, (lo, hi) in enumerate(kinds)]
    helps += ["pub fn same<T>(x: T) -> T { x }", "#[derive(Clone, Copy)] pub struct On(pub u8);", "impl On { pub fn plain(self, n: u8) -> u8 { self.0 ^ n } " + " ".join(f"pub fn go{k}(self, n: u8{'' if truth else f' /* holds: {lo}..={hi} */'}) -> u8 {{ self.0 ^ n.rotate_left({k}) ^ {k * 7} }}" for k, (lo, hi) in enumerate(kinds)) + " }", "macro_rules! by { ($f:ident, $e:expr) => { $f($e) } }"]
    first = {}
    for i, lines in enumerate(bodies):
        helps.append(f"pub fn f{i}(a: u8, b: u8) -> u8 {{"); first[i] = sum(one.count("\n") + 1 for one in helps); helps += [one[truth] for one in lines] + ["}"]
    return "\n".join(helps) + "\n", first
with moment.folder("places") as top:
    source, first = text(False); open(top + "/lib.rs", "w").write(source); real, _ = text(True)
    if keep := os.environ.get("KEEP"): open(keep + "/places.rs", "w").write(source)
    real = "#![allow(warnings)]\nstatic mut BAD: [bool; %d] = [false; %d]; #[inline(never)] fn see(i: usize, fits: bool) { if !fits { unsafe { BAD[i] = true; } } }\n" % (len(ids), len(ids)) + real + "fn main() { for a in 0..=255u8 { for b in 0..=255u8 { " + " ".join(f"std::hint::black_box(f{i}(a, b));" for i in range(count)) + " } } for i in 0..%d { println!(\"{}\", unsafe { BAD[i] }); } }" % len(ids)
    open(top + "/main.rs", "w").write(real); made = subprocess.run(["rustc", "-O", "--edition=2021", top + "/main.rs", "-o", top + "/main"], capture_output=True, text=True)
    if made.returncode: sys.exit(f"seed {seed}: the test itself is wrong: {made.stderr[:1500]}")
    bad = [one == "true" for one in subprocess.run([top + "/main"], capture_output=True, text=True).stdout.split()]
    ran = subprocess.run([command, "check", top + "/lib.rs"], capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": top + "/cache"}); said = collections.defaultdict(list)
    for one in map(json.loads, ran.stdout.splitlines()):
        if one.get("error"): sys.exit(f"seed {seed}: {one}")
        for t in one.get("types", []): said[t["line"]].append(t)
    wrong, tally = [], collections.Counter()
    for (i, line), is_bad in zip(ids, bad):
        n = first[i] + line; got = said.pop(n, []); all = {t["verdict"] for t in got}; v = "mistake" if "mistake" in all else "unsure" if "unsure" in all else "ok" if all else "SILENT"
        tally[f"{'wrong' if is_bad else 'right'} call: {v}"] += 1
        if v == "SILENT" or v == ("ok" if is_bad else "mistake"): wrong.append(f"WRONG f{i} line {n}: {v}, and the call is {'wrong' if is_bad else 'right'}: {source.splitlines()[n - 1]}  {got}")
    wrong += [f"WRONG line {n}: nothing is called there: {got}" for n, got in said.items() if any(t["what"][0] in "ch" for t in got)]
print("\n".join(wrong[:8])); print(f"seed {seed}: {len(ids)} places, {len(wrong)} WRONG. " + ", ".join(f"{k} {n}" for k, n in sorted(tally.items()))); sys.exit(bool(wrong))
