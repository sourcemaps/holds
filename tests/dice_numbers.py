"""Products, quotients, remainders, shifts and roots of two unknown numbers, several of them in one function and compared with each other, with 8 to 128 bits.
rustc runs each function with every input (sums wrap, as in a release), so the truth is known. Then each one gets asked twice: with a line that's right, and with one that's wrong by one.
Wrong: "ok" for the wrong line, or "mistake" for the right one.   usage: dice_numbers.py COMMAND [functions, 80] [seed] [anything: show what stays unsure]"""
import collections, json, os, random, subprocess, sys, moment
command, count = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 80
seed = int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6); pick = random.Random(seed)
KINDS = {f"{sign}{bits}": (-(1 << bits - 1) if sign == "i" else 0, (1 << bits - (sign == "i")) - 1) for sign in "iu" for bits in (8, 16, 32, 64, 128)}
def small(kind):
    """A few numbers next to each other, somewhere in this kind."""
    low, high = KINDS[kind]; size = pick.randrange(1, 13)
    first = pick.choice([0, 0, 1, 2, max(low, -size // 2), max(low, -5), high - size, low, high // 2, 60, 1 << (high.bit_length() // 2)])
    return max(low, first), min(high, max(low, first) + size)
def function(at):
    """The inputs with their ranges, the kind of the answer, and the lines of the body."""
    kind = pick.choice(list(KINDS)); inputs = [(name, *small(kind)) for name in "abc"[:pick.choice([2, 2, 3])]]; bits = int(kind[1:])
    names, lines = [one[0] for one in inputs], []
    def one(): return pick.choice(names)
    def constant(): return str(pick.choice([0, 1, 2, 3, 5, 7, 10, 100]))
    def value():
        a, b, how = one(), one(), pick.randrange(14)
        if pick.random() < .2: b = f"{b}.wrapping_{pick.choice(['add', 'sub'])}({constant()})"
        if how < 3: return f"{a}.wrapping_mul({b})"
        if how == 3: return f"{a} * {b}"
        if how < 6: return f"{{ let d = {b}; if d == 0 {{ return {one()}; }} {a}.wrapping_{pick.choice(['div', 'rem'])}(d) }}"
        if how == 6: return f"{a} {pick.choice('/%')} {b}"
        if how < 9: return f"{a}.wrapping_{pick.choice(['shl', 'shr'])}({b} as u32)"
        if how == 9: return f"{a} {pick.choice('^&|')} {b}"
        if how == 10:
            other = pick.choice(list(KINDS)); return f"({a} as {other}).wrapping_{pick.choice(['mul', 'add', 'sub'])}({b} as {other}) as {kind}"
        if how == 11: return f"({a} as f64 {pick.choice('*/')} {b} as f64) as {kind}"
        if how == 12: return f"({a} as f64 * {a} as f64).sqrt() as {kind}"
        return f"{a}.wrapping_{pick.choice(['add', 'sub'])}({pick.choice([b, constant()])})"
    for number in range(pick.randrange(2, 5)):
        lines.append(f"let x{number} = {value()};"); names += [f"x{number}"] * 2
        if number and pick.random() < .8:
            test = f"{one()} {pick.choice(['<', '>', '<=', '>=', '==', '!='])} {one()}" if pick.random() < .8 else f"{one()} {pick.choice(['<', '>', '=='])} {constant()}"
            lines.append(f"if {test} {{ return {pick.choice([constant(), one()])}; }}")
    return inputs, kind, lines + [f"x{number}"]
def text(name, one, limits=("", "", "")):
    inputs, kind, lines = one
    return f"pub fn {name}({', '.join(f'{name}: {kind} /* holds: {low}..={high} */' for name, low, high in inputs)}) -> {kind}{limits} {{\n    " + "\n    ".join(lines) + "\n}\n"
all_ = [function(at) for at in range(count)]
with moment.folder("numbers") as folder:
    main = ["#![allow(unused, arithmetic_overflow, unconditional_panic)]\n"] + [text(f"f{at}", one, "") for at, one in enumerate(all_)] + ["fn main() { std::panic::set_hook(Box::new(|_| {}));\n"]
    for at, (inputs, kind, _) in enumerate(all_):
        loops = " ".join(f"for {name} in ({low}{kind}..={high})" + " {" for name, low, high in inputs)
        main.append(f"let mut m: Option<({kind}, {kind})> = None; {loops} if let Ok(x) = std::panic::catch_unwind(|| f{at}({', '.join(one[0] for one in inputs)})) {{ m = Some(m.map_or((x, x), |m| (m.0.min(x), m.1.max(x)))); }} {'}' * len(inputs)} if let Some(m) = m {{ println!(\"{at} {{}} {{}}\", m.0, m.1); }}\n")
    open(folder + "/main.rs", "w").write("".join(main) + "}\n")
    built = subprocess.run(["rustc", "--edition=2021", "-Cdebuginfo=0", "-Coverflow-checks=off", "-o", folder + "/main", folder + "/main.rs"], capture_output=True, text=True)
    if built.returncode: sys.exit(f"seed {seed}: {built.stderr[:1500]}")
    truth = {int(at): (int(low), int(high)) for at, low, high in map(str.split, subprocess.run([folder + "/main"], capture_output=True, text=True).stdout.splitlines())}
    parts, wrong_lines = ["#![allow(unused, arithmetic_overflow, unconditional_panic)]\n"], {}
    for at, (low, high) in truth.items():
        parts.append(text(f"right{at}", all_[at], f" /* holds: {low}..={high} */"))
        if low < high:
            wrong_lines[at] = pick.choice([(low + 1, high), (low, high - 1)]); parts.append(text(f"wrong{at}", all_[at], f" /* holds: {wrong_lines[at][0]}..={wrong_lines[at][1]} */"))
    open(folder + "/lib.rs", "w").write("".join(parts)); ran = subprocess.run([command, "check", folder + "/lib.rs"], capture_output=True, text=True)
said = {one["function"]: one for one in map(json.loads, ran.stdout.splitlines()) if one.get("function")}
if ran.returncode > 2 or not said: sys.exit(f"seed {seed}: {ran.stdout[:300]} {ran.stderr[-300:]}")
counts, wrong = collections.Counter(), 0
for name, is_right, limits in [(f"right{at}", True, one) for at, one in truth.items()] + [(f"wrong{at}", False, one) for at, one in wrong_lines.items()]:
    found = [one for one in said.get(name, {}).get("types", []) if one["what"].startswith("gives")]; verdict = found[0]["verdict"] if found else "silent"
    counts[f"{'right' if is_right else 'wrong'}: {verdict}"] += 1
    if verdict in ("silent", "mistake" if is_right else "ok"):
        wrong += 1; print(f"WRONG, {found or 'silent'}\n{text(name, all_[int(name[5:])], f' /* holds: {limits[0]}..={limits[1]} */')}")
    elif verdict == "unsure" and len(sys.argv) > 4: print(found[0].get("why"), text(name, all_[int(name[5:])], f" /* holds: {limits[0]}..={limits[1]} */"))
print(f"seed {seed}: {wrong} WRONG. " + ", ".join(f"{name} {many}" for name, many in sorted(counts.items()))); sys.exit(wrong > 0)
