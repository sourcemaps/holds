"""Functions `pub fn NAME(a: u8) -> u8 { .. }`. Each one gets run with every input, so it's known what `days(..)` gets, what comes out, and whether `eff!()` ever runs.
Then holds gets asked twice: with lines that just fit, and with lines that leave out the biggest number.
Wrong: "ok" or "kept" where a real run says otherwise, "mistake" or "broken" where none does, a missing need, and silence.
usage: scenes.py HOLDS FILE.rs.. [-e EDITION, 2024] [-v: show what stays unsure]      Other tests write such functions and call `judged`."""
import collections, json, os, re, subprocess, sys, tempfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
START = re.compile(r"^pub fn (\w+)\(a: u8\) -> u8", re.M)
ORDER = "std::sync::atomic::Ordering::SeqCst"


def real(head, names, bodies):
    """The program that finds out what's true."""
    atom = lambda name, first: f"static {name}: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new({first});\n"
    text = head[0] + atom("EFF", 0) + f"macro_rules! eff {{ () => {{ EFF.store(1, {ORDER}) }} }}\n" + head[1]
    for name, body in zip(names, bodies):
        text += atom(f"L_{name}", 999) + atom(f"H_{name}", -1) + f"#[inline(never)] pub fn d_{name}(n: u8) -> u8 {{ L_{name}.fetch_min(n as i32, {ORDER}); H_{name}.fetch_max(n as i32, {ORDER}); n }}\n{body}"
    text += "fn main() { std::panic::set_hook(Box::new(|_| {}));\n"
    for name in names:
        text += f"{{ EFF.store(0, {ORDER}); let (mut l, mut h) = (999, -1); for a in 0..=255u8 {{ if let Ok(r) = std::panic::catch_unwind(|| {name}(a)) {{ l = l.min(r as i32); h = h.max(r as i32); }} }}"
        text += f" println!(\"@{name} {{}} {{}} {{l}} {{h}} {{}}\", L_{name}.load({ORDER}), H_{name}.load({ORDER}), EFF.load({ORDER})); }}\n"
    return text + "}\n"


def judged(holds, text, edition="2024", verbose=False, where=""):
    """What's wrong, and how often it said what."""
    parts = [(m.start(), m[1]) for m in START.finditer(text)]
    names, ends = [one[1] for one in parts], [one[0] for one in parts[1:]] + [len(text)]
    own = lambda name, body: re.sub(r"\bdays\b", f"d_{name}", body)
    bodies = [own(name, text[at:end]) for (at, name), end in zip(parts, ends)]
    before = text[:parts[0][0]]; inner = re.compile(r"^#!\[.*\]\n", re.M)
    head = ("#![allow(warnings)]\n" + "".join(inner.findall(before)), inner.sub("", before))
    tally, wrong = collections.Counter(), []
    with tempfile.TemporaryDirectory(prefix="holds-made-") as top:
        with open(top + "/real.rs", "w") as file: file.write(real(head, names, bodies))
        made = subprocess.run(["rustc", "--edition", edition, "-Awarnings", "-Copt-level=1", "-Cdebug-assertions=off", "-o", top + "/real", top + "/real.rs"], capture_output=True, text=True)
        if made.returncode: sys.exit(f"{where}\n{made.stderr[:4000]}")
        ran = subprocess.run([top + "/real"], capture_output=True, text=True, timeout=300)
        truth = {one.split()[0][1:]: tuple(map(int, one.split()[1:])) for one in ran.stdout.splitlines() if one.startswith("@")}
        if len(truth) != len(names): sys.exit(f"{where}: only {len(truth)} of {len(names)} ran: {ran.stderr[-300:]}")
        for cut in 0, 1:
            asked = head[0] + "macro_rules! eff { () => { println!(\"eff\") } }\n" + head[1]
            shorter = lambda low, high: (3, 3) if high < 0 else (low, high - (cut and high > low))
            for name, body in zip(names, bodies):
                (dl, dh), (l, h) = shorter(*truth[name][:2]), shorter(*truth[name][2:4])
                asked += f"pub fn d_{name}(n: u8 /* holds: {dl}..={dh} */) -> u8 {{ n }}\n// holds: uses nothing\n// holds: gives {l}..={h}\n{body}"
            os.makedirs(top + f"/p{cut}/src")
            with open(top + f"/p{cut}/src/lib.rs", "w") as file: file.write(asked)
            with open(top + f"/p{cut}/Cargo.toml", "w") as file: file.write(f'[package]\nname = "made"\nversion = "0.1.0"\nedition = "{edition}"\n')
            ran = subprocess.run([holds, "check", "--json", top + f"/p{cut}"], capture_output=True, text=True, timeout=600, env={**os.environ, "HOLDS_CACHE": top + "/cache"})
            said = collections.defaultdict(list)
            for one in map(json.loads, ran.stdout.splitlines()):
                if "function" not in one or one.get("error") and not one["function"]: wrong.append(f"strange: {one}")
                else: said[one["function"]].append(one)
            for name, body in zip(names, bodies):
                dl, dh, l, h, eff = truth[name]; all = said.get(name)
                def bad(what): wrong.append(f"{what}, cut {cut}\n  {text[parts[names.index(name)][0]:][:700].split(chr(10) + 'pub fn ')[0]}")
                if not all: bad("WRONG: not listed"); continue
                needs, is_open = {n for one in all for n in one["needs"]}, any(one["open"] for one in all)
                promise, types = {one.get("promise") for one in all}, [t for one in all for t in one.get("types", [])]
                if eff and not is_open and "prints" not in needs: bad(f"WRONG: it prints, and says {needs}")
                if eff and "kept" in promise: bad("WRONG: kept, and it prints")
                if not eff and "broken" in promise and not needs - {"prints"}: bad("FALSE ALARM: broken, and it never prints")
                tally["promise " + ("kept" if "kept" in promise else "broken" if "broken" in promise else "open")] += 1
                for what in "call", "gives":
                    if what == "call" and f"d_{name}" not in body: continue
                    mine = [t for t in types if t["what"].startswith("calls d_") == (what == "call")]; verdicts = {t["verdict"] for t in mine}
                    got = "mistake" if "mistake" in verdicts else "unsure" if "unsure" in verdicts else "ok" if mine else "silent"
                    low, high = (dl, dh) if what == "call" else (l, h); is_right = not cut or low >= high
                    tally[f"{what} {'right' if is_right else 'wrong'}: {got}"] += 1
                    if got == "silent" or got == ("mistake" if is_right else "ok"): bad(f"{'FALSE ALARM' if got == 'mistake' else 'WRONG: ' + got} at {what}, really {low}..={high}")
                    if verbose and got == "unsure" and not cut: print(f"  {name} {what}: {'; '.join(sorted({str(t.get('why')) for t in mine if t['verdict'] == 'unsure'}))}"[:200])
    return wrong, tally


def compiling(text, edition):
    """Without the functions that rustc refuses. Random ones move something twice now and then."""
    while True:
        with tempfile.TemporaryDirectory(prefix="holds-made-") as top:
            with open(top + "/some.rs", "w") as file: file.write("fn days(n: u8) -> u8 { n }\nmacro_rules! eff { () => { println!() } }\n" + text)
            made = subprocess.run(["rustc", "--edition", edition, "--crate-type=lib", "--emit=metadata", "-Awarnings", "-o", top + "/some.rmeta", top + "/some.rs"], capture_output=True, text=True)
        if not made.returncode: return text
        lines = text.split("\n"); bad = {int(one) - 3 for one in re.findall(r"--> \S*some\.rs:(\d+):", made.stderr)}
        bad = {one for one in bad if START.match(lines[one])}
        if not bad: sys.exit(made.stderr[:3000])
        text = "\n".join(line for at, line in enumerate(lines) if at not in bad)


def told(wrong, tally, before=""):
    print("\n".join(wrong[:8])); print(f"{before}{len(wrong)} WRONG. " + ", ".join(f"{k} {n}" for k, n in sorted(tally.items()))); sys.exit(bool(wrong))


if __name__ == "__main__":
    args = sys.argv[1:]; edition, is_loud = "2024", "-v" in args; args = [one for one in args if one != "-v"]
    if "-e" in args: at = args.index("-e"); edition = args[at + 1]; del args[at:at + 2]
    wrong, tally = [], collections.Counter()
    for file in args[1:]:
        with open(file) as one: found = judged(os.path.abspath(args[0]), one.read(), edition, is_loud, file)
        wrong += found[0]; tally += found[1]
    told(wrong, tally)
