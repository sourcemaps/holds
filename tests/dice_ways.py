"""Every way to write a function with a line, times every way to call it: free, in an `impl`, a trait or a macro, as a constant function, with a pattern, a name or a type for its line;
called directly, by another name, through a pointer, a closure, an iterator, a constant, a macro, a generic function. The number is written down, so it's known whether it fits.
Wrong: "ok" for one that doesn't, "mistake" for one that does, an error, and silence.   usage: dice_ways.py HOLDS [cases, 150] [seed] [anything: show what stays unsure]"""
import collections, json, os, random, re, subprocess, sys, moment
holds, count = os.path.abspath(sys.argv[1]), int(sys.argv[2]) if len(sys.argv) > 2 else 150
seed = int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6); pick = random.Random(seed)
NAMES = ["days", "month", "new", "get", "len", "from_u8", "r#try", "map", "f", "größe", "is", "next", "set_day"]


def limit():
    """The type of the input, what the line says, one number that fits and one that doesn't, what has to stand in front of it, and whether it can be constant."""
    low, high = pick.choice([(1, 12), (0, 5), (3, 200), (7, 7)]); good, bad = pick.choice([low, high]), pick.choice([high + 1, low - 1] if low else [high + 1])
    return pick.choice([
        ("u8", f"{low}..={high}", f"{good}", f"{bad}", ""), ("u8", f"{low}..={high}", f"{good}", f"{bad}", ""), ("i32", f"{low}..={high}", f"{good}", f"{bad}", ""), ("usize", f"{low}..{high + 1}", f"{good}", f"{bad}", ""),
        ("i64", f"-{high}..=-{low}" if low else f"-{high}..=0", f"-{good}", f"-{bad}" if bad >= 0 else "1", ""), ("u8", f"LOW..=HIGH", f"{good}", f"{bad}", f"pub const LOW: u8 = {low}; pub const HIGH: u8 = {high};"),
        ("Option<u8>", f"None | Some({low}..={high})", pick.choice(["None", f"Some({good})"]), f"Some({bad})", ""), ("(u8, i8)", f"({low}..={high}, _)", f"({good}, -1)", f"({bad}, 1)", ""),
        ("Kind", "Kind::A | Kind::B(1..=5)", pick.choice(["Kind::A", "Kind::B(5)"]), pick.choice(["Kind::C", "Kind::B(6)"]), "#[derive(Clone, Copy)] pub enum Kind { A, B(u8), C }"),
        ("char", "'a'..='f'", "'f'", "'g'", ""), ("u64", f"{low} | {high} | 1000..", pick.choice([f"{good}", "1000"]), "999", ""), ("Result<u8, ()>", f"Ok({low}..={high})", f"Ok({good})", pick.choice(["Err(())", f"Ok({bad})"]), ""),
        ("Num", f"{low}..={high}", f"{good}", f"{bad}", f"pub type Num = u16;"), ("Lim", None, f"{good}", f"{bad}", f"pub type Lim = u16; // holds: {low}..={high}"),
        ("Few", None, pick.choice(["None", f"Some({good})"]), f"Some({bad})", f"pub type Lim = u16 /* holds: {low}..={high} */; pub type Few = Option<Lim>;")])


def case(at):
    ty, line, good, bad, before = limit(); is_right = pick.random() < .5; value = good if is_right else bad
    name = pick.choice(NAMES); plain = name.removeprefix("r#"); who = f"{'r' if is_right else 'm'}_{at}"
    text = f"x: {ty}" + (f" /* holds: {line} */" if line else "")
    above = pick.random() < .2 and line is not None
    if above: text = f"x: {ty}"
    note = f"// holds: x is {line}\n" if above else ""
    kind = pick.choice(["free"] * 4 + ["const"] * 2 + ["assoc", "method", "trait", "default", "macro", "nested", "unsafe", "extern", "inline", "generic", "import", "second", "lifetime"])
    body = "{ let _ = x; 1 }"; call = lambda v: f"{name}({v})"; path = name; use = ""; can_const = False
    if kind == "const": define = f"{note}pub const fn {name}({text}) -> u8 {body}"; can_const = True
    elif kind == "assoc": define = f"pub struct S; impl S {{\n{note}pub const fn {name}({text}) -> u8 {body} }}"; path = f"S::{name}"; can_const = True
    elif kind == "method": define = f"pub struct S; impl S {{\n{note}pub fn {name}(&self, {text}) -> u8 {body} }}"; path = f"(|x| S.{name}(x))"; call = lambda v: f"S.{name}({v})"
    elif kind == "trait": define = f"pub trait T {{ fn {name}(x: {ty}) -> u8; }} pub struct S; impl T for S {{\n{note}fn {name}({text}) -> u8 {body} }}"; path = pick.choice([f"S::{name}", f"<S as T>::{name}"])
    elif kind == "default": define = f"pub trait T {{\n{note}fn {name}(&self, {text}) -> u8 {body} }} pub struct S; impl T for S {{}}"; path = f"(|x| S.{name}(x))"; call = lambda v: f"S.{name}({v})"
    elif kind == "macro": define = f"macro_rules! made {{ ($n:ident) => {{ {'' if above else ''}pub fn $n(x: {ty}) -> u8 {body} }} }} made!(inner);\n{note}pub fn {name}({text}) -> u8 {{ inner(x) }}"
    elif kind == "nested": define = f"pub mod deep {{ use super::*;\n{note}pub fn {name}({text}) -> u8 {body} }}"; path = f"deep::{name}"
    elif kind == "import": define = f"pub mod deep {{ use super::*;\n{note}pub fn {name}({text}) -> u8 {body} }} use deep::{name} as other;"; path = "other"
    elif kind == "unsafe": define = f"{note}pub unsafe fn {name}({text}) -> u8 {body}"; path = f"(|x| unsafe {{ {name}(x) }})"; call = lambda v: f"unsafe {{ {name}({v}) }}"
    elif kind == "extern": define = f"{note}pub extern \"C\" fn {name}({text}) -> u8 {body}"
    elif kind == "inline": define = f"{note}#[inline(always)] pub fn {name}({text}) -> u8 {body}"
    elif kind == "generic": define = f"{note}pub fn {name}<Q: Copy>({text}, _: Q) -> u8 {body}"; path = f"(|x| {name}(x, 0u8))"; call = lambda v: f"{name}({v}, {pick.choice(['1u8', chr(34) + 'q' + chr(34), '()'])})"
    elif kind == "second": define = f"{note}pub fn {name}(a: &str, {text}) -> u8 {body}"; path = f"(|x| {name}(\"\", x))"; call = lambda v: f"{name}(\"{v}\", {v})".replace('"\'', '"').replace('\'"', '"') if "'" not in v else f"{name}(\"\", {v})"
    elif kind == "lifetime": define = f"{note}pub fn {name}<'a>({text}, y: &'a u8) -> u8 {{ let _ = x; *y }}"; path = f"(|x| {name}(x, &3))"; call = lambda v: f"{name}({v}, &3)"
    else: define = f"{note}pub fn {name}({text}) -> u8 {body}"
    if call(value).startswith(name) and path != name: base = path; call = lambda v: f"{base}({v})"
    direct = call(value)
    ways = [lambda: f"pub fn {who}() -> u8 {{ {direct} }}"] * 3 + [
        lambda: f"pub fn {who}() -> u8 {{ let f = {path}; f({value}) }}", lambda: f"pub fn {who}() -> u8 {{ let v: {ty} = {value}; {call('v')} }}", lambda: f"pub fn {who}() -> u8 {{ [{value}].into_iter().map({path}).sum() }}",
        lambda: f"pub fn {who}() -> Option<u8> {{ Some({value}).map(|y| {call('y')}) }}", lambda: f"pub fn {who}(a: bool) -> u8 {{ if a {{ {direct} }} else {{ {call(good)} }} }}", lambda: f"pub fn {who}() -> String {{ format!(\"{{}}{{}}\", 1, {direct}) }}",
        lambda: f"pub fn {who}(n: u8) -> u8 {{ match n {{ 3 if {direct} == 1 => 2, _ => 3 }} }}", lambda: f"pub fn {who}() -> bool {{ matches!({direct}, 1..=3) }}", lambda: f"macro_rules! go {{ ($e:expr) => {{ $e }} }} pub fn {who}() -> u8 {{ go!({direct}) }}",
        lambda: f"macro_rules! go2 {{ ($($t:tt)*) => {{ pub fn {who}() -> u8 {{ $($t)* }} }} }} go2!{{ {direct} }}", lambda: f"pub fn {who}() -> Vec<u8> {{ (0..3).map(|_| {direct}).collect() }}", lambda: f"pub fn {who}() -> u8 {{ let f: Box<dyn Fn({ty}) -> u8> = Box::new({path}); f({value}) }}",
        lambda: f"fn apply(f: impl Fn({ty}) -> u8, v: {ty}) -> u8 {{ f(v) }}\npub fn {who}() -> u8 {{ apply({path}, {value}) }}", lambda: f"pub struct A<'l>(pub &'l u8); impl A<'_> {{ pub fn {who}(&self) -> u8 {{ {direct} + *self.0 }} }}", lambda: f"pub async fn {who}() -> u8 {{ std::future::ready(1).await + {direct} }}",
        lambda: f"pub fn {who}() -> std::thread::JoinHandle<u8> {{ std::thread::spawn(|| {direct}) }}", lambda: f"pub fn {who}() -> u8 {{ struct D; impl Drop for D {{ fn drop(&mut self) {{ {direct}; }} }} let _d = D; 1 }}", lambda: f"pub fn {who}() -> u8 {{ let Some(z) = Some({direct}) else {{ return 0 }}; z }}",
        lambda: f"pub fn {who}() -> u8 {{ static L: std::sync::LazyLock<u8> = std::sync::LazyLock::new(|| {direct}); *L }}", lambda: f"pub static {who.upper()}: std::sync::LazyLock<u8> = std::sync::LazyLock::new(|| {direct});",
        lambda: f"thread_local! {{ pub static {who.upper()}: u8 = {direct}; }}", lambda: f"pub fn {who}() -> u8 {{ mod more {{ pub fn go() -> u8 {{ 1 }} }} loop {{ if more::go() == 1 {{ break {direct} }} }} }}", lambda: f"pub fn {who}() -> u8 {{ {direct} /* {name}(0) */ }} // {name}({bad})"]
    if can_const: ways += [lambda: f"pub const {who.upper()}: u8 = {direct};", lambda: f"pub static {who.upper()}: u8 = {direct} + 1;", lambda: f"pub fn {who}() -> u8 {{ const Z: u8 = {direct}; Z }}", lambda: f"pub fn {who}() -> u8 {{ const {{ {direct} }} }}", lambda: f"pub struct A; impl A {{ pub const {who.upper()}: u8 = {direct}; }}", lambda: f"pub trait B {{ const {who.upper()}: u8 = {direct}; }}"] * 2
    return f"pub mod c{at} {{ use super::*;\n{before}\n{define}\n{pick.choice(ways)()}\n}}\n"


with moment.folder("ways") as top:
    cases, whole = [], []
    for at in range(count): cases.append(case(at))
    edition = pick.choice(["2021", "2024"]); head = "#![allow(warnings)]\n"
    while True:
        text = head + "".join(cases); open(top + "/lib.rs", "w").write(text)
        made = subprocess.run(["rustc", "--edition", edition, "--crate-type=lib", "--emit=metadata", "-o", top + "/x.rmeta", top + "/lib.rs"], capture_output=True, text=True)
        if not made.returncode: break
        bad = {int(one) for one in re.findall(r"--> \S*lib\.rs:(\d+):", made.stderr)}; line, kept = 2, []
        for one in cases:
            size = one.count("\n")
            if not any(line <= each < line + size for each in bad): kept.append(one)
            line += size
        if len(kept) == len(cases): sys.exit(made.stderr[:2000])
        if len(kept) < len(cases) * .7: print(f"only {len(kept)} of {len(cases)} compile\n{made.stderr[:600]}")
        cases = kept
    os.makedirs(top + "/p/src"); open(top + "/p/src/lib.rs", "w").write(text); open(top + "/p/Cargo.toml", "w").write(f'[package]\nname = "made"\nversion = "0.1.0"\nedition = "{edition}"\n')
    ran = subprocess.run([holds, "check", "--json", top + "/p"], capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": top + "/cache"}); said, wrong, tally = {}, [], collections.Counter()
    # By the line, because a value or a `drop` inside of a function has its own name
    whose = ["", ""] + [re.search(r"\b([mrMR]_\d+)\b", one)[1].lower() for one in cases for _ in range(one.count("\n"))]
    for one in map(json.loads, ran.stdout.splitlines()):
        for each in one.get("types", []) + [one]:
            if "verdict" in each: said.setdefault(whose[each["line"]], [set(), []]); said[whose[each["line"]]][0].add(each["verdict"]); said[whose[each["line"]]][1].append(each)
        if one.get("error") and "verdict" not in one: wrong.append(f"an error: {one}")
    for one in cases:
        name = re.search(r"\b([mrMR]_\d+)\b", one)[1].lower(); found, all = said.get(name, (set(), []))
        got = "mistake" if "mistake" in found else "unsure" if "unsure" in found else "ok" if found else "silent"; tally[f"{'right' if name[0] == 'r' else 'wrong'}: {got}"] += 1
        if got == "silent" or got == {"r": "mistake", "m": "ok"}[name[0]]: wrong.append(f"{got} for {name}:\n{one}")
        elif got == "unsure" and len(sys.argv) > 4: print([each.get("why") for each in all if each["verdict"] == "unsure"], one)
print("\n".join(wrong[:8])); print(f"seed {seed}, edition {edition}: {len(cases)} cases, {len(wrong)} WRONG. " + ", ".join(f"{k} {n}" for k, n in sorted(tally.items()))); sys.exit(bool(wrong))
