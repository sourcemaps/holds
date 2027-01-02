"""Does `serve` say whatever `check` says of the same folder? A folder with projects in it, in one language or several, whose files come, go, change, break, and start or stop to
belong to something. Half of the time, somebody asks about a folder inside of that, and then projects can begin above it. After each step, everything that `serve` has said so far has to be what a `check` says that knows nothing yet: the same lines, neither more nor less.
usage: serve_check.py HOLDS [steps, 25] [seed] [WORLD...]     worlds: rust workspace c java dotnet mixed. Several at once run side by side: JOBS=4"""
import collections, json, os, random, shutil, subprocess, sys, moment
from concurrent.futures import ThreadPoolExecutor
NOW = "pub fn now() -> bool { std::time::SystemTime::now().elapsed().is_ok() }\n"
SEVEN = "// holds: gives 1..=3\nfn seven() -> u8 { 7 }\n#[test] fn t() { seven(); }\n"
GOOD = "// holds: gives 1..=9\npub fn good(x: u8) -> u8 { x % 9 + 1 }\n"
BAD = "// holds: uses nothing\npub fn loud() { println!(\"!\") }\n"
PLAIN = "pub fn plain(x: u8) -> u8 { x / 2 }\n"
DAYS = "pub fn days(m: u8 /* holds: 1..=12 */) -> u8 { m }\n"
SHARED = '#[path = "../shared.rs"] pub mod shared;\n'
def package(name, more=""): return f'[package]\nname = "{name}"\nversion = "0.1.0"\nedition = "2021"\n{more}'
SELF = '[features]\nmore = []\n[dev-dependencies]\none = { path = ".", features = ["more"] }\n'
C = ["// holds: uses nothing\nint half(int x) { return x / 2; }\n", "#include <stdio.h>\n// holds: uses nothing\nint half(int x) { puts(\"!\"); return x; }\n", "int half(int x) { return x / 2; }\n", "// holds: uses nothing\nint half(int x { return x; }\n"]
J = lambda name, package="": [f"{package}public class {name} {{\n  // holds: gives 1..=9\n  static int one(int x) {{ return Math.floorMod(x, 9) + 1; }}\n}}\n", f"{package}public class {name} {{\n  // holds: uses nothing\n  static void loud() {{ System.out.println(1); }}\n}}\n",
    f"{package}public class {name} {{ static int two() {{ return 2; }} }}\n", f"{package}public class {name} {{\n  // holds: uses nothing\n  static int no( {{ return 1; }}\n}}\n"]
F = lambda name: [f"module {name}\n// holds: gives 1..=9\nlet one (x: byte) = x % 9uy + 1uy\n", f"module {name}\n// holds: uses nothing\nlet loud () = printfn \"!\"\n", f"module {name}\nlet two = 2\n", f"module {name}\n// holds: uses nothing\nlet no ( = 1\n"]
fsproj = lambda *files: '<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net8.0</TargetFramework></PropertyGroup><ItemGroup>' + "".join(f'<Compile Include="{one}" />' for one in files) + "</ItemGroup></Project>\n"
# For each file, all that it can be, and None if it isn't there. It begins with the first one
RUST = {"Cargo.toml": [package("one", SELF), package("one", SELF + "[workspace]\n"), package("one"), package("one", '[workspace]\nmembers = ["apart"]\n'), package("one", '[workspace]\nexclude = ["apart"]\n'), package("one", '[dependencies]\napart = { path = "apart" }\n[workspace]\n'), "[package\n", None],
    "src/lib.rs": [PLAIN, DAYS, PLAIN + "pub mod lost;\n", GOOD + SHARED, DAYS + "pub mod lost;\n" + SHARED, "#[cfg(feature = \"more\")]\npub mod lost;\n", "pub fn no( {\n", ""], "src/lost.rs": [None, GOOD, BAD, PLAIN, GOOD + "}\n", "pub fn f() -> u8 { crate::days(13) }\n"],
    "tests/it.rs": [SEVEN, "#[test] fn a() { one::days(13); }\n", SEVEN + "use one::days;\n", SEVEN + "fn no( {\n", GOOD + '#[path = "../shared.rs"] mod shared;\n', None], "tests/deep/part.rs": [None, GOOD, BAD], "examples/ex.rs": [None, "fn main() { one::plain(1); }\n" + BAD, "fn main() { one::days(14); }\n", BAD],
    "shared.rs": [None, GOOD, BAD, PLAIN, "// holds: gives 1..=3\npub fn of() -> u8 { if cfg!(feature = \"more\") { 7 } else { 2 } }\n"], "apart/Cargo.toml": [None, package("apart"), package("apart", "[workspace]\n"), "[package\n"],
    "apart/src/lib.rs": [None, GOOD, BAD, SHARED.replace("../", "../../"), DAYS + "pub fn f() -> u8 { days(13) }\n", "pub fn no( {\n" + BAD]}
WORKSPACE = {"Cargo.toml": ['[workspace]\nmembers = ["a", "b"]\nresolver = "2"\n', '[workspace]\nmembers = ["a"]\nexclude = ["b"]\nresolver = "2"\n', '[workspace]\nmembers = ["b"]\nresolver = "2"\n', '[workspace]\nmembers = ["a", "b", "c"]\nresolver = "2"\n'],
    "a/Cargo.toml": [package("a", SELF.replace("one", "a")), package("a"), package("a", '[dependencies]\nb = { path = "../b" }\n')], "a/src/lib.rs": [DAYS, GOOD, SHARED.replace("../", "../../"), "pub fn no( {\n"], "a/tests/it.rs": [SEVEN, "#[test] fn a() { a::days(13); }\n", None], "b/Cargo.toml": [package("b"), package("b", SELF.replace("one", "b")), None],
    "b/src/lib.rs": [BAD, SHARED.replace("../", "../../"), GOOD, PLAIN], "b/tests/it.rs": [None, SEVEN, BAD], "b/src/lost.rs": [None, GOOD, PLAIN], "shared.rs": [GOOD, BAD, None], "c/Cargo.toml": [None, package("c")], "c/src/lib.rs": [None, BAD, SHARED.replace("../", "../../")]}
INC = '#include "../common.h"\n'
CWORLD = {"src/a.c": C + [INC + C[0]], "src/b.c": [None] + [one.replace("half", "other") for one in C] + [INC], "src/a.h": [None, "// holds: uses nothing\nstatic int in_head(int x) { return x; }\n"], "common.h": [None, "// holds: gives 1..=2\nstatic inline int both(void) { return 3; }\n"], "lone/x.c": [None] + C + [INC], "lone/y.c": [None] + [one.replace("half", "third") for one in C],
    "apart/src/z.c": [None] + C, "apart/Makefile": [None, "all: src/z.c\n\tcc -c src/z.c\n"], "Makefile": [None, "all:\n\tcc -c src/a.c\n"]}
JWORLD = {"src/A.java": J("A"), "src/B.java": [None] + J("B") + ["public class B {\n  // holds: uses nothing\n  static int b() { return A.one(3); }\n}\n"], "src/test/java/T.java": [None] + J("T"), "other/C.java": [None] + J("C"), "sub/src/D.java": [None] + J("D"), "pom.xml": [None, "<project><modules><module>sub</module></modules></project>\n", "<project></project>\n"], "sub/pom.xml": [None, "<project></project>\n"]}
FWORLD = {"One.fsproj": [fsproj("A.fs"), fsproj("A.fs", "B.fs"), fsproj("A.fs", "../project/shared/S.fs")], "A.fs": F("A"), "B.fs": [None] + F("B"), "shared/S.fs": [None] + F("S"), "two/Two.fsproj": [None, fsproj("T.fs"), fsproj("T.fs", "../shared/S.fs"), fsproj("../B.fs", "T.fs")], "two/T.fs": [None] + F("T"), "lone.fsx": [None, "// holds: uses nothing\nlet f () = printfn \"!\"\n"]}
# Somebody has a limit, and somebody without a line of its own calls that: in a test, in a file that nobody builds, in another program
for one in ["src/a.c", "lone/x.c"]: CWORLD[one].append("int month(int m /* holds: 1..=12 */) { return m; }\n")
for at, one in enumerate(["src/b.c", "lone/y.c", "beside.c"]): CWORLD.setdefault(one, [None]).extend([f"int month(int);\nint calls{at}(void) {{ return month(13); }}\n", f"int month(int);\nint calls{at}(void) {{ return month(13) }}\n"])
JWORLD["src/A.java"].append("public class A {\n  static int month(int m /* holds: 1..=12 */) { return m; }\n  static int one(int x) { return 1; }\n}\n")
for one in ["src/test/java/T.java", "other/C.java", "src/B.java"]: JWORLD[one].extend(f"public class {one[-6]} {{\n  static int calls() {{ return A.month(13){end} }}\n}}\n" for end in [";", ""])
FWORLD["A.fs"].append("module A\nlet month (m: int) (* holds: 1..=12 *) = m\nlet one (x: byte) = 1uy\n"); FWORLD["B.fs"].extend(["module B\nlet calls () = A.month 13\n", "module B\nlet calls () = A.month 13 +\n"])
FWORLD["one.fsx"] = [None, "let month (m: int) (* holds: 1..=12 *) = m\n"]; FWORLD["other.fsx"] = [None, '#load "one.fsx"\nlet calls () = One.month 13\n', "let month = 13\n"]
# Links to files in here, beside it and to nowhere, and folders that a build makes
CWORLD["link.c"] = [None, "LINK src/b.c", "LINK lone/x.c", "LINK ../outside.c", "LINK src"]; CWORLD["src/in.c"] = [None, "LINK b.c", "LINK ../lone/y.c", "LINK ../../outside.c"]; CWORLD["build/made.c"] = [None, C[0], "int month(int);\nint made(void) { return month(13); }\n"]
JWORLD["src/test/java/L.java"] = [None, "LINK T.java", "LINK ../../../../outside.java"]; JWORLD["build/M.java"] = [None, *J("M")[:2]]; FWORLD["obj/I.fs"] = [None, *F("I")[:2], "module I\nlet x = A.month 13\n"]; FWORLD["link.fsx"] = [None, "LINK other.fsx", "LINK ../outside.fsx"]
RUST["src/lost.rs"] += ["LINK ../shared.rs", "LINK ../../outside.rs", "fn f() { one::days(13); one::days(14); one::plain(1); }\n"]; RUST["target/made.rs"] = [None, GOOD, "fn f() { one::days(13); }\n"]
MIXED = {**{name: RUST[name] for name in ["Cargo.toml", "src/lib.rs", "src/lost.rs", "tests/it.rs", "apart/Cargo.toml", "apart/src/lib.rs"]}, **{name: CWORLD[name] for name in ["src/b.c", "src/a.h", "lone/x.c"]}, "java/src/A.java": [None] + J("A"), "java/B.java": [None] + J("B"), "src/C.java": [None] + J("C")}
WORLDS = {"rust": RUST, "workspace": WORKSPACE, "c": CWORLD, "java": JWORLD, "dotnet": FWORLD, "mixed": MIXED}
def lines_of(text, root, cache):
    """Each line with the whole name of its file, whatever project it's in."""
    all_ = collections.Counter()
    for line in text:
        one = json.loads(line.replace(cache, "CACHE"))
        if one.get("done"): continue
        one["file"] = os.path.normpath(os.path.join(one.pop("project", root), one["file"])); all_[json.dumps(one, sort_keys=True).replace(root + "/", "")] += 1
    return all_
def check(holds, root, cache):
    ran = subprocess.run([holds, "check", "--json", root], capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": cache}); return ran.returncode, lines_of(ran.stdout.splitlines(), root, cache)
class Serve:
    def __init__(self, holds, root, cache):
        self.root, self.cache = root, cache; self.p = subprocess.Popen([holds, "serve", root], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, env={**os.environ, "HOLDS_CACHE": cache}); self.known = {}; self.wrong = []; self.ended = None; self.hear()
    def hear(self):
        for line in self.p.stdout:
            one = json.loads(line)
            if one.get("done"): return
            gone = one.pop("gone", False); key = (one.get("project"), one["file"], one["function"]) if one["function"] else json.dumps(one, sort_keys=True)
            if not gone: self.known[key] = line
            elif self.known.pop(key, None) is None: self.wrong.append(f"never said before: {line}")
        self.ended = self.p.wait()
    def tell(self, path):
        if self.ended is not None: return
        try: self.p.stdin.write(path + "\n"); self.p.stdin.flush()
        except BrokenPipeError: pass  # it has ended by itself, and `hear` finds out how
        self.hear()
    def end(self): self.p.stdin.close(); return self.p.wait(30)
def walk(holds, world, steps, seed):
    pick, said, wrong, count = random.Random(f"{world} {seed}"), [], 0, collections.Counter()
    with moment.folder("serve-check") as top:
        top = os.path.realpath(top); root = top + "/project"; now = {}
        def put(name, text):
            path = f"{root}/{name}"; now[name] = text
            if os.path.islink(path) or os.path.exists(path) and (text or "").startswith("LINK "): os.remove(path)
            if text is not None: os.makedirs(os.path.dirname(path), exist_ok=True); os.symlink(text[5:], path) if text.startswith("LINK ") else open(path, "w").write(text)
            elif os.path.exists(path):
                os.remove(path)
                while path not in (root, asked) and not os.listdir(os.path.dirname(path)): path = os.path.dirname(path); path not in (root, asked) and os.rmdir(path)
        slots = WORLDS[world]; inside = sorted({os.path.dirname("/".join(name.split("/")[:deep])) for name in slots for deep in range(2, 6)} - {"", "build", "obj", "target"}); asked = root if pick.random() < .5 else f"{root}/{pick.choice(inside)}"
        [open(f"{top}/outside.{end}", "w").write(text) for end, text in [("c", C[1]), ("rs", BAD), ("java", J("L")[1]), ("fsx", "// holds: gives 1\nlet one () = 1\n")]]
        os.makedirs(asked); [put(name, all_[0]) for name, all_ in slots.items()]; serve = Serve(holds, asked, top + "/serve"); did = "at the beginning"
        for step in range(steps + 1):
            if step:
                names = pick.sample(list(slots), pick.choice([1, 1, 1, 2]))
                for name in names: put(name, pick.choice([one for one in slots[name] if one != now[name]]))
                did = ", ".join(f"{name} = {json.dumps(now[name])}" for name in names)
                if serve: [serve.tell(f"{root}/{name}") for name in names]
                else: serve = Serve(holds, asked, top + "/serve")
            number, truth = check(holds, asked, top + "/fresh"); shutil.rmtree(top + "/fresh", ignore_errors=True); has = lines_of(serve.known.values(), asked, top + "/serve"); count["lines"] += sum(truth.values()); count["not read"] += sum("wasn't read" in one for one in truth)
            if serve.ended is not None:
                # There's nothing in there that anybody knows. Then `check` has to say so, too, and the next step may bring something
                if (serve.ended, number, len(truth)) != (3, 3, 0): wrong += 1; said.append(f"{world}, seed {seed}, step {step}: {did}: serve ends with {serve.ended}, and check with {number} and {len(truth)} lines")
                if step < steps and wrong < 4: serve = None
                continue
            if has != truth or serve.wrong:
                wrong += 1; said.append(f"{world}, seed {seed}, step {step}: {did}" + "".join(f"\n   only check: {one}" for one in list((truth - has))[:3]) + "".join(f"\n   only serve: {one}" for one in list((has - truth))[:3]) + "".join("\n   " + one for one in serve.wrong)); serve.wrong = []
                if wrong > 3: break
        if serve and serve.ended is None and serve.end(): wrong += 1; said.append(f"{world}, seed {seed}: serve ends badly")
    return wrong, "\n".join(said + [f"{world}, seed {seed}: {step} steps, {count['lines']} lines, {count['not read']} of them about files that nobody has read, {wrong} WRONG" + f" (asked about {os.path.relpath(asked, root)})" * (asked != root)])
if __name__ == "__main__":
    holds, steps, seed = os.path.abspath(sys.argv[1]), int(sys.argv[2]) if len(sys.argv) > 2 else 25, int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6)
    with ThreadPoolExecutor(int(os.environ.get("JOBS", 4))) as pool: all_ = list(pool.map(lambda world: walk(holds, world, steps, seed), sys.argv[4:] or WORLDS))
    print("\n".join(one[1] for one in all_)); sys.exit(sum(one[0] for one in all_) > 0)
