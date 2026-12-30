"""Like dice.py, but with whole bodies: loops, early returns, arrays, lists, closures, references, enums, Options, tuples, and calls of functions with a
line about their input. The compiled program runs every input, so the truth is known.   usage: dice_more.py "COMMAND" [functions, 100] [seed]"""
import collections, json, os, random, re, shlex, subprocess, sys, moment
command, count, seed = shlex.split(sys.argv[1]), int(sys.argv[2]) if len(sys.argv) > 2 else 100, int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6)
pick = random.Random(seed); INTS = ["u8", "i8", "u8", "u16", "i16", "u32", "i32", "u64", "i64", "usize"]
HEAD = """#![allow(arithmetic_overflow, unconditional_panic, unused, overflowing_literals)]
#[derive(Clone, Copy, PartialEq, Debug)] pub enum Kind { Small, Big(u8), Pair { a: u8, b: bool } }
#[derive(Clone, Copy)] pub struct Two { pub a: u8, pub b: i16 }
impl Two { pub fn sum(&self) -> i16 { self.b + self.a as i16 } pub fn more(&mut self, n: u8) { self.a = self.a.wrapping_add(n); self.b -= 1; } }
impl std::ops::Add for Two { type Output = Two; fn add(self, o: Two) -> Two { Two { a: self.a / 2 + o.a / 2, b: self.b ^ o.b } } }
"""
INPUTS = {  # kind: (all values, numbers that it's good for)
    "u8": ("(0..=255u8)", ["X"]), "i8": ("(-128..=127i8)", ["X"]), "bool": ("[false, true].into_iter()", ["X"]),
    "Option<u8>": ("(0..=256u16).map(|x| u8::try_from(x).ok())", ["X.unwrap_or(7)", "X.map_or(3, |v| v / 2)", "X.is_some()", "X.unwrap()", "(if let Some(v) = X { v } else { 9 })"]),
    "(u8, bool)": ("(0..512u16).map(|x| (x as u8, x > 255))", ["X.0", "X.1"]),
    "Kind": ("(0..=768u16).map(|x| if x < 256 { Kind::Big(x as u8) } else if x < 768 { Kind::Pair { a: x as u8, b: x > 511 } } else { Kind::Small })",
             ["(match X { Kind::Small => 1, Kind::Big(n) => n, Kind::Pair { a, b } => if b { a } else { 0 } })", "matches!(X, Kind::Big(3..=9))", "(X == Kind::Small)"]),
    "[u8; 1]": ("(0..=255u8).map(|x| [x])", ["X[0]", "X.iter().map(|v| v / 3).sum::<u8>()"]),
    "&u8": ("(0..=255u8).map(|x| &*Box::leak(Box::new(x)))", ["(*X)"])}
def leaf(names): return pick.choice(names) if names and pick.random() < .75 else str(pick.choice([0, 1, 2, 3, 7, 9, 12, 31, 100, 127]))
def value(kind, deep, names):
    if deep == 0 or pick.random() < .2: return f"({leaf(names)} as {kind})"
    a, b = value(kind, deep - 1, names), value(kind, deep - 1, names); how = pick.randrange(12)
    if how < 4: return f"({a} {pick.choice('+-*+-')} {b})"
    if how == 4: return f"({a} {pick.choice('/%')} {pick.choice(['2', '3', '10', '12'])})"
    if how == 5: return f"({a} {pick.choice('&|^')} {b})"
    if how == 6: return f"{a}.{pick.choice(['min', 'max', 'wrapping_add', 'saturating_sub', 'saturating_add'])}({b})"
    if how == 7: return f"({value(pick.choice(INTS), deep - 1, names)} as {kind})"
    if how == 8: return f"(if {test(deep - 1, names)} {{ {a} }} else {{ {b} }})"
    if how == 9: return f"({{ let two = Two {{ a: {value('u8', 1, names)}, b: {value('i16', 1, names)} }}; two.{pick.choice(['sum()', 'a', 'b'])} as {kind} }})"
    if how == 10: return f"{a}.checked_{pick.choice(['add', 'sub', 'mul'])}({b}).{pick.choice(['unwrap_or(1)', 'unwrap()', 'map_or(5, |v| v / 2)'])}"
    return f"({a} {pick.choice(['<<', '>>'])} {pick.randrange(7)})"
def test(deep, names):
    kind = pick.choice(INTS); how = pick.randrange(6)
    if how == 0 and deep: return f"({test(deep - 1, names)} {pick.choice(['&&', '||'])} {test(deep - 1, names)})"
    if how == 1: return f"({pick.choice(['1..=9', '0..100', '10..=20'])}).contains(&{value('i32', deep, names)})"
    return f"{value(kind, deep, names)} {pick.choice(['<', '>', '==', '!=', '<=', '>='])} {value(kind, max(deep - 1, 0), names)}"
def body(n, deep, names, takes, answer, leans):  # names: numbers and bools that can be read. The variables x, y, l, s can be changed
    out = []
    for _ in range(n):
        how, v = pick.randrange(17), pick.choice("xy"); kind = KINDS[v]
        inner = lambda more=(): " ".join(body(pick.choice([1, 2]), deep - 1, names + list(more), takes, answer, leans))
        if how < 3: out.append(f"{v} = {value(kind, 2, names)};")
        elif how == 3: out.append(f"{v} {pick.choice(['+=', '-=', '^=', '*='])} {value(kind, 1, names)};")
        elif how == 4 and deep: out.append(f"if {test(1, names)} {{ {inner()} }} else {{ {inner()} }}")
        elif how == 5 and deep: out.append(f"for i in 0..{pick.choice(['3u8', '5u8', '(a_number % 6) as u8', '12u8'])} {{ {inner(['i'])} }}".replace("a_number", f"({leaf(names)} as u8)"))
        elif how == 6 and deep: out.append(f"{{ let mut k = {value('u8', 1, names)} % {pick.choice(['4', '9'])}; while k > 0 {{ k -= 1; {inner(['k'])} {pick.choice(['', '', 'if ' + test(1, names + ['k']) + ' { break; }'])} }} }}")
        elif how == 7: out.append(f"if {test(1, names)} {{ return {answer(names)}; }}")
        elif how == 8: out.append(f"l[({value('usize', 1, names)} % 4)] = {value('u8', 1, names)};")
        elif how == 9: out.append(f"{v} = {pick.choice(['l.iter().map(|w| *w as u32).sum::<u32>()', 'l[1]', 'l.iter().copied().max().unwrap()', 'l.iter().filter(|w| **w > 3).count()', 'l.len()'])} as {kind};")
        elif how == 10: out.append(f"s.more({value('u8', 1, names)}); {v} = s.{pick.choice(['a', 'b', 'sum()'])} as {kind};")
        elif how == 11: out.append(f"{{ let f = |q: u8| {value('u8', 1, names + ['q'])}; {v} = f({value('u8', 1, names)}) as {kind}; }}")
        elif how == 12: out.append(f"{{ let r = &mut {v}; *r = {value(kind, 1, [one for one in names if one != v])}; }}")
        elif how == 13: out.append(f"{{ let mut v: Vec<u8> = Vec::new(); for i in 0..({value('u8', 1, names)} % 3) {{ v.push(i); }} v.push({value('u8', 1, names)}); {v} = v{pick.choice(['[0]', '.len()', '.pop().unwrap_or(4)', '.iter().sum::<u8>()'])} as {kind}; }}")
        elif how == 14: out.append(takes(names))
        else: out.append(leans(names, v))
    return out
functions, within = [], []  # within: what h takes, and what it does
for i in range(count):
    kinds = [pick.choice(list(INPUTS)), pick.choice(["u8", "bool", "i8", "bool"])]; KINDS = {"x": pick.choice(INTS), "y": pick.choice(INTS)}
    good = [("(" + one.replace("X", name) + " as i32)") for name, kind in zip("ab", kinds) for one in pick.sample(INPUTS[kind][1], min(2, len(INPUTS[kind][1])))]
    names = good + ["x", "y"]; form = pick.choice(["number", "number", "option", "pair", "bool", "kind"]); number = pick.choice(INTS)
    answer = {"number": lambda n: value(number, 1, n), "option": lambda n: pick.choice(["None", f"Some({value('u8', 1, n)})", f"({test(1, n)}).then_some({value('u8', 1, n)})"]), "pair": lambda n: f"({value('u8', 1, n)}, {test(1, n)})",
              "bool": lambda n: test(1, n), "kind": lambda n: pick.choice([f"Kind::Big({value('u8', 1, n)})", "Kind::Small", f"Kind::Pair {{ a: {value('u8', 1, n)}, b: {test(0, n)} }}"])}[form]
    def call(n): v = pick.choice("xy"); return f"{v} ^= (t{i}({value('u8', 1, n)}) & 1) as {KINDS[v]};"
    if pick.random() < .35:  # one that calls itself, with something smaller
        low, high, less = 0, pick.choice([9, 40, 255]), pick.choice(["n / 2", "n / 3", "n - 1", "n.saturating_sub(7)"])
        does = f"if {pick.choice(['n < 2', 'n == 0', 'n < 3 || n == 77'])} {{ {value('u8', 1, ['n'])} }} else {{ let m = h{i}({less}); {value('u8', 2, ['n', 'm'])} }}"
    else: low = pick.choice([0, 0, 1, pick.randrange(200)]); high = pick.randrange(low, 256); does = value("u8", pick.choice([1, 2]), ["n"])
    within.append((low, high, does))
    def leans(n, v): one = value("u8", 1, n); return f"{v} = h{i}({pick.choice([one, f'({one} % {high - low + 1} + {low})' if high - low < 255 else one])}) as {KINDS[v]};"
    text = " ".join([f"let mut x: {KINDS['x']} = {value(KINDS['x'], 1, good)}; let mut y: {KINDS['y']} = {value(KINDS['y'], 1, good)}; let mut l = [1u8, 7, x as u8, 3]; let mut s = Two {{ a: y as u8, b: 5 }};"] + body(pick.choice([2, 3, 5]), 2, names, call, answer, leans) + ([call(names)] if pick.random() < .5 else []) + [answer(names)])
    functions.append((kinds, {"number": number, "option": "Option<u8>", "pair": "(u8, bool)", "bool": "bool", "kind": "Kind"}[form], form, text))
def write(line, about, gives="", note=""): return HEAD + "\n".join(f"pub fn h{i}(n: u8 /* holds: {within[i][0]}..={within[i][1]} */) -> u8 {gives and gives(i)} {{ {note.replace('#', str(i + count))} {within[i][2]} }}\npub fn t{i}(n: u8{about(i)}) -> u8 {{ {note.replace('#', str(i))} n }}\n{line(i)}pub fn f{i}(a: {one[0][0]}, b: {one[0][1]}) -> {one[1]} {{ {one[3]} }}" for i, one in enumerate(functions)) + "\n"
NUMBER = {"number": "(1, x as i128)", "option": "match x { None => (0, 1), Some(x) => (1, x as i128) }", "pair": "(1, x.0 as i128)", "bool": "(1, x as i128)", "kind": "match x { Kind::Big(x) => (1, x as i128), Kind::Small => (0, 1), _ => (0, 2) }"}
def pattern(form, low, high, other):  # other: 1 is None or Kind::Small, 2 is Kind::Pair
    parts = [f"{low}..={high}"] if low <= high else []
    if form == "pair": return f"({low}..={high}, _)" if parts else ""
    if form == "bool": return ("true | false" if low < high else str(bool(low)).lower()) if parts else ""
    if form == "option": parts = [f"Some({one})" for one in parts] + ["None"] * (other & 1)
    if form == "kind": parts = [f"Kind::Big({one})" for one in parts] + ["Kind::Small"] * (other & 1)
    return " | ".join(parts)
with moment.folder("random") as top:
    runs = "\n".join(f"""  {{ let (mut low, mut high, mut other) = (i128::MAX, i128::MIN, 0); unsafe {{ (LOW[{i + count}], HIGH[{i + count}]) = (999, -1); }} for a in {INPUTS[one[0][0]][0]} {{ for b in {INPUTS[one[0][1]][0]} {{ if let Ok(x) = std::panic::catch_unwind(|| f{i}(a, b)) {{ let (is, n): (i32, i128) = {NUMBER[one[2]]}; if is == 1 {{ low = low.min(n); high = high.max(n); }} else {{ other |= n; }} }} }} }} let (l, h, m, n) = unsafe {{ (LOW[{i}], HIGH[{i}], LOW[{i + count}], HIGH[{i + count}]) }}; let all: Vec<u8> = ({within[i][0]}..={within[i][1]}u8).filter_map(|n| std::panic::catch_unwind(|| h{i}(n)).ok()).collect();
    println!("{{low}} {{high}} {{other}} {{l}} {{h}} {{m}} {{n}} {{}} {{}}", all.iter().min().map_or(-1, |x| *x as i32), all.iter().max().map_or(-1, |x| *x as i32)); }}""" for i, one in enumerate(functions))
    open(top + "/truth.rs", "w").write(write(lambda i: "", lambda i: "", "", "unsafe { LOW[#] = LOW[#].min(n as i32); HIGH[#] = HIGH[#].max(n as i32); }") + f"static mut LOW: [i32; {count * 2}] = [999; {count * 2}]; static mut HIGH: [i32; {count * 2}] = [-1; {count * 2}];\nfn main() {{ std::panic::set_hook(Box::new(|_| ()));\n{runs}\n}}\n")
    made = subprocess.run(["rustc", "--edition=2021", "-Copt-level=1", "-Coverflow-checks=off", "-Ccodegen-units=8", "-o", top + "/truth", top + "/truth.rs"], capture_output=True, text=True)
    if made.returncode: sys.exit(made.stderr[:3000])
    truth = [tuple(map(int, line.split())) for line in subprocess.run([top + "/truth"], capture_output=True, text=True, timeout=100).stdout.splitlines()]
    assert len(truth) == count, len(truth)
    tally, wrong, why = collections.Counter(), [], collections.Counter()
    def ask(name, cut, line, about, checks):
        os.makedirs(f"{top}/{name}"); path = f"{top}/{name}/lib.rs"; open(path, "w").write(write(line, about, leaned(cut)))
        ran = subprocess.run([*command, "check", path], capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": top + "/cache"}); said = [json.loads(one) for one in ran.stdout.splitlines()]
        if keep := os.environ.get("KEEP"): open(f"{keep}/{name}.rs", "w").write(write(line, about, leaned(cut)))
        if len(said) < count: sys.exit(f"seed {seed}, {name}: only {len(said)} answers: {ran.stdout[-500:]} {ran.stderr[-1500:]}")
        for one in said:
            if one.get("error"): sys.exit(f"seed {seed}, {name}: {one}")
            if not re.fullmatch(r"[fh]\d+", one["function"]): continue
            i = int(one["function"][1:])
            # each call has an answer of its own, and here it's about all calls of one function
            all = {}
            for t in one.get("types", []):
                had = all.get(t["what"].replace("hands on", "calls")); all[t["what"].replace("hands on", "calls")] = max([one for one in (had, t) if one], key=lambda one: ["ok", "unsure", "mistake"].index(one["verdict"]))
            for what, t in all.items():
                t = {**t, "what": what}
                part = " ".join(t["what"].split()[:1 if t["what"][0] == "g" else 2]).rstrip("0123456789"); part = {"calls t": "calls", "calls h": "leans"}.get(part, part) if one["function"][0] == "f" else {"gives": "h"}.get(part, "itself"); right = checks(i, part); tally[f"{name} {part}: {t['verdict']}"] += 1; why[t.get("why")] += t["verdict"] == "unsure"
                if right is not None and t["verdict"] == ("mistake" if right else "ok"): wrong.append(f"WRONG {t} ({name})\n  {truth[i]} {line(i)}  t{i}(n: u8{about(i)})\n  f{i}({functions[i][0]}) -> {functions[i][1]} {{ {functions[i][3]} }}")
    def covered(i, cut):  # the numbers and the others that the line has. A Kind::Pair can't be said in a comment
        low, high, other, *_ = truth[i]
        return (low, high - 1, other) if cut and low < high else (low, high, 0 if cut else other)
    def gives(cut): return lambda i: (lambda text: f"// holds: gives {text}\n" if text else "")(pattern(functions[i][2], *covered(i, cut)))
    def about(cut): return lambda i: "" if truth[i][3] > truth[i][4] - cut else f" /* holds: {truth[i][3] + cut}..={truth[i][4]} */"
    def leaned(cut): return lambda i: "" if truth[i][7] < 0 else f"/* holds: {truth[i][7]}..={truth[i][8] - (cut and truth[i][7] < truth[i][8])} */"
    def is_right(cut):  # is this line true?
        def check(i, part):
            if part == "itself": return True
            if part == "h": return cut == 0 or truth[i][7] == truth[i][8]
            if part == "leans": return truth[i][5] > truth[i][6] or truth[i][5] >= within[i][0] and truth[i][6] <= within[i][1]
            if part == "calls": return cut == 0
            low, high, other = covered(i, cut); return high >= truth[i][1] and truth[i][2] & ~(other & 1) == 0
        return check
    for name, cut in ("right", 0), ("wrong", 1): ask(name, cut, gives(cut), about(cut), is_right(cut))
print("\n".join(wrong[:6])); print(f"seed {seed}: {len(wrong)} WRONG. " + ", ".join(f"{k} {n}" for k, n in sorted(tally.items())) + (f"\n{why.most_common(4)}" if "why" in sys.argv else "")); sys.exit(bool(wrong))
