"""A test, an example, a build script or a program that needs a feature has one of the library's files as well, and there it may do something else: it prints. Each of them really gets
compiled and run. If the shared function prints in there, `kept` is WRONG. If it prints nowhere, it should mostly stay kept.   usage: dice_shared.py HOLDS [projects, 24] [seed]"""
import collections, concurrent.futures, json, os, random, re, subprocess, sys, moment
holds, much, seed = os.path.abspath(sys.argv[1]), int(sys.argv[2]) if len(sys.argv) > 2 else 24, int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6); pick = random.Random(seed)
SAY = 'println!("LOUD")'
# How the shared file leans on what's around it: its text, more files beside it, and what the library and the other program have. BODY stands for a line with a promise
LEANS = {
    "crate": ("BODY{ crate::hook() }", {}), "imported": ("use crate::hook;\nBODY{ hook() }", {}), "star": ("use super::*;\nBODY{ hook() }", {}), "super": ("BODY{ super::hook() }", {}), "deep": ("mod own { pub fn go() { super::super::hook() } }\nBODY{ own::go() }", {}),
    "macro": ("BODY{ hook!() }", {}), "cfg": (f"#[cfg(test)] fn own() {{ {SAY} }}\n#[cfg(not(test))] fn own() {{}}\nBODY{{ own() }}", {}), "cfg!": (f"BODY{{ if cfg!(test) {{ {SAY} }} }}", {}), "attr": (f"#[cfg_attr(test, path = \"loud.rs\")] mod child;\nBODY{{ child::go() }}", {"child.rs": "pub fn go() {}", "loud.rs": f"pub fn go() {{ {SAY} }}"}),
    "drop": (f"pub struct S;\nBODY{{ let _s = S; }}\n#[cfg(test)] mod tests {{ impl Drop for super::S {{ fn drop(&mut self) {{ {SAY} }} }} }}", {}), "place": (f"BODY{{ if !module_path!().starts_with(\"shares\") {{ {SAY} }} }}", {}), "name": (f"BODY{{ if env!(\"CARGO_CRATE_NAME\") != \"shares\" {{ {SAY} }} }}", {}),
    "child": ("mod child;\nBODY{ child::go() }", {"child.rs": "pub fn go() { crate::hook() }"}), "child above": ("mod child;\nBODY{ child::go() }", {"child.rs": "pub fn go() { super::super::hook() }"}), "piece": ("include!(\"piece.inc\");\nBODY{ go() }", {"piece.inc": "fn go() { crate::hook() }"}),
    "const": (f"BODY{{ if crate::IS {{ {SAY} }} }}", {}), "kind": ("BODY{ let _s = crate::Kind; }", {}), "comment": ("BODY{ crate /* a */ :: hook() }", {}), "raw": ("BODY{ crate::r#hook() }", {}), "println": (f"BODY{{ own_say!(\"LOUD\") }}", {}),
    "attr all": (f"#[cfg_attr(all(unix, test), path = \"loud.rs\")] mod child;\nBODY{{ child::go() }}", {"child.rs": "pub fn go() {}", "loud.rs": f"pub fn go() {{ {SAY} }}"}), "text": (f"BODY{{ if include_str!(\"flag.txt\") == \"loud\\n\" {{ {SAY} }} }}", {}),
    "tests below": ("pub struct S;\nBODY{ let _s = S; }\n#[cfg(test)] mod tests;", {"tests.rs": "mod sub;", "tests/sub.rs": f"impl Drop for super::super::S {{ fn drop(&mut self) {{ {SAY} }} }}"}),
    "alone": ("fn own() {}\nBODY{ own() }", {}), "alone child": ("mod child;\nfn own() {}\nBODY{ child::go() }", {"child.rs": "pub fn go() { super::own() }"}), "alone macro": ("macro_rules! mine { () => { () } }\nBODY{ mine!(); let _ = format!(\"a\"); }", {}), "alone tests": (f"BODY{{}}\n#[cfg(test)] mod tests {{ use crate::*; #[test] fn t() {{ {SAY.replace('LOUD', 'x')} }} }}", {}),
    "alone cfg": (f"#[cfg(unix)] fn own() {{}}\n#[cfg(windows)] fn own() {{ {SAY} }}\nBODY{{ own() }}", {}), "alone said": ("// crate::hook() would be loud\nBODY{ let _ = \"crate::hook()\"; }", {})}
AT = [" ", "", "\t", "\r\n", " /* \" */ ", " // \"b.rs\"\n", "\n\n"]
def spelled(path):
    way = pick.randrange(6); one = pick.randrange(len(path)); odd = path[:one] + pick.choice([f"\\x{ord(path[one]):02x}", f"\\u{{{ord(path[one]):x}}}", f"\\u{{{ord(path[one]):04X}}}"]) + path[one + 1:]
    return [f'"{path}"', f'"{path}"', f'r"{path}"', f'r##"{path}"##', f'"{odd}"', f'"{path[:one]}\\\n   {path[one:]}"'][way]
# How it comes in. PATH: from the folder of the other program, FOLDER: the same without the file
BRINGS = {
    "path": lambda p, f: f"#[path{pick.choice(AT)}={pick.choice(AT)}{spelled(p)}] mod shared;", "cfg_attr": lambda p, f: f"#[cfg_attr(all(),{pick.choice(AT)}path{pick.choice(AT)}= {spelled(p)})] mod shared;", "two": lambda p, f: f"#[allow(unused)] #[path = {spelled(p)}]{pick.choice(AT)}pub(crate) mod shared;",
    "include": lambda p, f: f"mod shared {{ include!({spelled(p)}); }}", "include at root": lambda p, f: f"include!{pick.choice(['(%s);', '{%s}', '[%s];']) % spelled(p)} mod shared {{ pub use crate::shared; }}", "macro": lambda p, f: f"macro_rules! give {{ ($($t:tt)*) => {{ $($t)* }}; }}\ngive! {{ #[path = {spelled(p)}] mod shared; }}",
    "literal": lambda p, f: f"macro_rules! give {{ ($p:literal) => {{ #[path = $p] mod shared; }}; }}\ngive!({spelled(p)});", "folder": lambda p, f: f"#[path = {spelled(f)}] mod all {{ pub mod shared; pub use crate::*; }} use all::shared;", "far": lambda p, f: f"mod all {{ #[path = {spelled('../' + p)}] pub mod shared; pub use crate::*; }} use all::shared;",
    "concat": lambda p, f: f"mod shared {{ include!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/src/FILE\")); }}", "link": lambda p, f: "mod shared;", "through": lambda p, f: "mod between; use between::shared;"}
WHERE = {"test": ("tests/it.rs", "../src/", True), "test in a folder": ("tests/it/main.rs", "../../src/", True), "example": ("examples/ex.rs", "../src/", False), "script": ("build.rs", "src/", False), "feature": ("src/bin/more.rs", "../", False), "elsewhere": ("odd/place.rs", "../src/", False)}
MORE = '[features]\nmore = []\n[[bin]]\nname = "more"\nrequired-features = ["more"]\n[[example]]\nname = "odd"\npath = "odd/place.rs"\nrequired-features = ["more"]\n'
def make(number):
    lean, bring, where = pick.choice(list(LEANS)), pick.choice(list(BRINGS)), pick.choice(list(WHERE)); (text, more), (at, up, is_test) = LEANS[lean], WHERE[where]
    file = pick.choice(["shared.rs", "shared/mod.rs"]) if bring != "folder" else "shared.rs"; beside = "src/shared/" if "/" in file or pick.random() < .8 else "src/"
    head = "#![allow(warnings)]\n"; around = lambda does, is_so: f"pub fn hook() {{ {does} }}\npub const IS: bool = {is_so};\npub struct Kind;\n" + (f"impl Drop for Kind {{ fn drop(&mut self) {{ {does} }} }}\n" if is_so == "true" else "")
    macros = lambda does: f"macro_rules! hook {{ () => {{ {does} }} }}\nmacro_rules! own_say {{ ($a:expr) => {{ {does} }} }}\n"
    other = BRINGS[bring](up + file, up.rstrip("/")).replace("FILE", file); starts = "#[test] fn runs() { shared::shared(); }" if is_test else "fn main() { shared::shared(); }"
    files = {"Cargo.toml": '[package]\nname = "shares"\nversion = "0.1.0"\nedition = "2021"\n[workspace]\n' + (MORE if where in ("feature", "elsewhere") else ""), "src/lib.rs": head + macros("()") + "pub mod shared;\n" + around("", "false"),
             "src/" + file: text.replace("BODY", "// holds: uses nothing\npub fn shared() ") + "\n", at: head + macros(SAY) + other + "\n" + around(SAY, "true") + starts + "\n", **{beside + name: one + "\n" for name, one in more.items()}}
    folder = os.path.dirname(at)
    if where == "elsewhere": files["src/bin/more.rs"] = "fn main() {}\n"
    if where == "feature": files["odd/place.rs"] = "fn main() {}\n"
    if bring == "through": files[folder + "/between.rs" if folder else "between.rs"] = f'#[path = "{up + file}"] pub mod shared;\n' + ("pub use crate::hook;\n" if pick.random() < .5 else "")
    if lean == "text": files[f"src/{os.path.dirname(file)}/flag.txt".replace("//", "/")] = "quiet\n"; files.setdefault(f"{folder}/flag.txt" if folder else "flag.txt", "loud\n")
    # The other child, if `mod child;` means another file there than here
    if "child" in lean and bring not in ("include", "include at root", "concat") and file == "shared.rs" and pick.random() < .5: files.setdefault("src/child.rs", f"pub fn go() {{ {SAY} }}\n")
    return (lean, bring, where, file), files, at, (folder + "/shared.rs" if folder else "shared.rs", up + file) if bring == "link" else None, is_test
def run(one):
    what, files, at, link, is_test = one
    with moment.folder("shares") as top:
        for name, text in files.items(): os.makedirs(os.path.dirname(f"{top}/{name}"), exist_ok=True); open(f"{top}/{name}", "w", newline="").write(text)
        if link: os.symlink(link[1], f"{top}/{link[0]}")
        def rustc(name, *args): return subprocess.run(["rustc", "--edition=2021", "--crate-name", name, *args], cwd=top, capture_output=True, text=True, env={**os.environ, "CARGO_MANIFEST_DIR": top, "CARGO_CRATE_NAME": name})
        library, other = rustc("shares", "--crate-type=lib", "--emit=metadata", "src/lib.rs"), rustc("other", at, "-o", top + "/run", *["--test"] * is_test)
        if library.returncode or other.returncode: return what, None, (library.stderr + other.stderr)[:600], files
        is_loud = "LOUD" in subprocess.run([top + "/run", *["--nocapture"] * is_test], capture_output=True, text=True).stdout
        said = subprocess.run([holds, "check", "--json", top], capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": top + "/cache"}).stdout
        return what, is_loud, [one.get("promise") for one in map(json.loads, said.splitlines()) if str(one.get("function")).endswith("shared")], files
bad = 0; tally = collections.Counter()
with concurrent.futures.ThreadPoolExecutor(3) as many:
    for what, is_loud, said, files in many.map(run, [make(number) for number in range(much)]):
        if is_loud is None:
            tally["doesn't compile"] += 1
            if "SHOW" in os.environ: print("  doesn't compile:", what, said)
            continue
        tally[f"{'loud' if is_loud else 'quiet'} {'kept' if 'kept' in said else 'open' if said else 'silent'}"] += 1
        if is_loud and "kept" in said or not said: bad += 1; print("WRONG", what, said); "SHOW" in os.environ and print(*(f"--- {name}\n{text}" for name, text in files.items()))
        elif not is_loud and "kept" not in said and "SHOW" in os.environ: print("  not kept:", what)
print(f"seed {seed}: {much} projects, {bad} WRONG.", ", ".join(f"{one}: {count}" for one, count in sorted(tally.items()))); sys.exit(bad > 0)
