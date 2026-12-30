"""Random functions about numbers. The compiler runs each of them with every input, so the truth is known, and then the program gets asked.
usage: dice.py "COMMAND" [functions, 120] [seed]    Each function comes with a line that's right, and one that's wrong by the smallest bit."""
import collections, json, os, random, shlex, subprocess, sys, moment
command, count, seed = shlex.split(sys.argv[1]), int(sys.argv[2]) if len(sys.argv) > 2 else 120, int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6)
pick = random.Random(seed); kinds = ["u8", "i8", "u16", "i16", "u32", "i32", "u64", "i64"]
def number(kind): return str(pick.choice([0, 1, 2, 3, 5, 7, 10, 12, 31, 100, 127] + ([-1, -2, -7, -128] if kind[0] == "i" else [200, 255])))
def wrapped(kind): n = number(kind); return f"({n}{'' if n[0] == '-' else ''} as {kind})"
def sum_(kind, deep, names):
    if deep == 0 or pick.random() < .12: return pick.choice([f"({n} as {kind})" for n in names] + [wrapped(kind)])
    a, b = (sum_(kind, deep - 1, names) for _ in "ab"); how = pick.randrange(16)
    if how < 3: return f"({a} {pick.choice(['+', '-', '*'])} {b})"
    if how == 3: return f"({a}.{pick.choice(['wrapping_add', 'wrapping_mul', 'saturating_add', 'saturating_sub', 'min', 'max', 'rem_euclid', 'div_euclid', 'abs_diff'])}({b}) as {kind})"
    if how == 4: return f"({a} {pick.choice(['/', '%'])} ({b} | 1))"
    if how == 5: return f"({a} {pick.choice(['/', '%'])} {pick.choice('2357')})"
    if how == 6: return f"({a} {pick.choice(['&', '|', '^'])} {b})"
    if how == 7: return f"({a} {pick.choice(['<<', '>>'])} {pick.randrange(int(kind[1:]))})"
    if how == 8: other = pick.choice(kinds); return f"({sum_(other, deep - 1, names)} as {kind})"
    if how == 9: return f"(if {sum_(kind, deep - 1, names)} {pick.choice(['<', '>', '==', '!=', '<=', '>='])} {b} {{ {a} }} else {{ {sum_(kind, deep - 1, names)} }})"
    if how == 10: return f"{a}.checked_{pick.choice(['add', 'sub', 'mul', 'div', 'rem'])}({b}).unwrap_or({number(kind)})"
    if how == 11: return f"[{a}, {b}, {number(kind)}, {number(kind)}][({sum_('u8', deep - 1, names)} % {pick.choice('445')}) as usize]"
    if how == 12: return f"{{ let mut s: {kind} = {number(kind)}; for i in 0..({sum_('u8', 1, names)} % {pick.choice(['3', '6', '20'])}) {{ s = s {pick.choice(['+', '^', '-'])} (i as {kind} {pick.choice(['*', '+'])} {a}); }} s }}"
    if how == 13: return f"(match {sum_('u8', deep - 1, names)} {{ 0 => {a}, 1..=9 => {number(kind)}, {pick.randrange(10, 99)} | 200 => {number(kind)}, _ => {b} }})"
    if how == 14: return f"({a}.{pick.choice(['count_ones', 'leading_zeros', 'trailing_zeros'])}() as {kind})"
    return f"({a}.{pick.choice(['swap_bytes()', 'rotate_left(3)', 'rotate_right(5)', 'pow(2)', 'pow(3)'])} as {kind})"
functions = []
for i in range(count):
    kind, first, second = pick.choice(kinds), pick.choice(["u8", "i8", "u8"]), pick.choice(["u8", "i8", "bool", "bool"])
    functions.append((kind, first, second, sum_(kind, pick.choice([2, 3, 3, 4]), ["a", "b"])))
allow = "#![allow(arithmetic_overflow, unconditional_panic, unused, overflowing_literals)]\n"
def write(line): return allow + "\n".join(f"{line(i)}pub fn f{i}(a: {one[1]}, b: {one[2]}) -> {one[0]} {{ {one[3]} }}" for i, one in enumerate(functions)) + "\n"
def values(kind): return "[false, true]" if kind == "bool" else f"({kind}::MIN..={kind}::MAX)"
with moment.folder("random") as top:
    runs = "\n".join(f"""  {{ let mut low = i128::MAX; let mut high = i128::MIN; for a in {values(one[1])} {{ for b in {values(one[2])} {{ if let Ok(x) = std::panic::catch_unwind(|| f{i}(a, b)) {{ low = low.min(x as i128); high = high.max(x as i128); }} }} }} println!("{{low}} {{high}}"); }}""" for i, one in enumerate(functions))
    open(top + "/truth.rs", "w").write(write(lambda i: "") + f"fn main() {{ std::panic::set_hook(Box::new(|_| ()));\n{runs}\n}}\n")
    made = subprocess.run(["rustc", "--edition=2021", "-Copt-level=1", "-Coverflow-checks=off", "-o", top + "/truth", top + "/truth.rs"], capture_output=True, text=True)
    if made.returncode: sys.exit(made.stderr[:3000])
    truth = [tuple(map(int, line.split())) for line in subprocess.run([top + "/truth"], capture_output=True, text=True).stdout.splitlines()]
    assert len(truth) == count
    tally, wrong, shown = collections.Counter(), [], []
    for name, cut in ("right", (0, 0)), ("low", (1, 0)), ("high", (0, 1)):
        def line(i):
            low, high = truth[i][0] + cut[0], truth[i][1] - cut[1]
            return f"// holds: gives {low}..={high}\n" if low <= high else ""
        os.makedirs(f"{top}/{name}"); path = f"{top}/{name}/lib.rs"; open(path, "w").write(write(line))
        ran = subprocess.run([*command, "check", path], capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": top + "/cache"})
        said = [json.loads(line_) for line_ in ran.stdout.splitlines()]
        if len(said) < count: sys.exit(f"only {len(said)} answers: {ran.stdout[-500:]} {ran.stderr[-1500:]}")
        for one in said:
            if "types" not in one: continue
            v, i = one["types"][0]["verdict"], int(one["function"][1:]); tally[f"{name}: {v}"] += 1
            if v == "mistake": at = dict(part.split(" = ") for part in one["types"][0]["at"].split(", ")); shown.append((i, *(at.get(x, "false" if kind == "bool" else "0") for x, kind in zip("ab", functions[i][1:3])), truth[i][0] + cut[0], truth[i][1] - cut[1]))
            if v == ("mistake" if name == "right" else "ok"): wrong.append(f"WRONG {v} ({name}): {line(i)}{functions[i]} {one['types']}")
    # does each input that it gives really show the mistake? One that it leaves out doesn't matter
    runs = "\n".join(f'  if std::panic::catch_unwind(|| f{i}({a}, {b})).map_or(true, |x| ({low}..={high}).contains(&(x as i128))) {{ println!("WRONG EXAMPLE f{i}({a}, {b}) for {low}..={high}"); }}' for i, a, b, low, high in shown)
    open(top + "/shown.rs", "w").write(write(lambda i: "") + f"fn main() {{ std::panic::set_hook(Box::new(|_| ()));\n{runs}\n}}\n")
    made = subprocess.run(["rustc", "--edition=2021", "-Copt-level=1", "-Coverflow-checks=off", "-o", top + "/shown", top + "/shown.rs"], capture_output=True, text=True)
    if made.returncode: sys.exit(made.stderr[:3000])
    wrong += subprocess.run([top + "/shown"], capture_output=True, text=True).stdout.splitlines()
print("\n".join(wrong)); print(f"seed {seed}: {len(wrong)} WRONG. " + ", ".join(f"{k} {n}" for k, n in sorted(tally.items()))); sys.exit(bool(wrong))
