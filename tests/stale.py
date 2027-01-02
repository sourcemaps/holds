"""Does what's kept from the last time ever get in the way? A small project made at random, in one language. In each step one thing changes, anywhere in it, or a file of the
cache gets damaged. After that a `check` with the cache of all steps before has to say the same as one with an empty cache.
usage: stale.py HOLDS [steps, 12] [seed] [rust|c|java|dotnet ...]     DAMAGE=0..100: how often a file of the cache gets damaged, in percent. Several at once: JOBS=4"""
import collections, json, os, random, shutil, subprocess, sys, moment
from concurrent.futures import ThreadPoolExecutor
DAMAGE = int(os.environ.get("DAMAGE", 25))
NUMBERS = [0, 1, 2, 3, 5, 9, 13, 99]
GIVES = [(0, 0), (0, 1), (1, 3), (0, 9), (1, 10), (0, 40), (0, 99), (0, 200)]
USES = ["nothing", "nothing", "nothing", "clock", "prints", "clock, prints"]
# What a function can do. `N`: a number, `x`: its input, `CALL(..)`: calls another one, `OTHER`: that one's name. Two functions of one name stand behind `TWO`. `ASKS`: does
# something else as long as nobody has changed a global
COMMON = ["N", "x % 10", "x % (N + 1)", "CALL(x)", "CALL(N)", "CALL(x % 5)", "CALL(x) % 7 + N", "CALL(CALL(x))", "TWO(x)", "TWO(N) + CALL(x)", "ASKS"]


class Language:
    """`head` and `foot` stand around the functions of a file, `calls` is a call from another file."""
    limit, gives, uses = " /* holds: {0}..={1} */", "// holds: gives {0}..={1}\n", "// holds: uses {0}\n"

    def text(self, state, file):
        own = [at for at, one in enumerate(state.functions) if one["file"] == file]
        return "\n" * state.gap + self.head(state, file) + "".join(self.function(state, at, file) for at in own) + self.foot(state, file)

    def body(self, state, at, file):
        one = state.functions[at]; all_ = COMMON + self.bodies
        below = state.functions[one["calls"] % len(state.functions)]; name = self.name(one["calls"] % len(state.functions), below["file"], file)
        return all_[one["body"] % len(all_)].replace("ASKS", self.asks).replace("CALL(", name + "(").replace("OTHER", name).replace("N", str(one["number"]))

    def lines(self, one):
        lines = self.gives.format(*GIVES[one["gives"]]) if one["gives"] is not None else ""
        return lines + (self.uses.format(USES[one["uses"]]) if one["uses"] is not None else "")


class Rust(Language):
    files = ["src/main.rs", "src/other.rs"]
    asks = "if G.load(std::sync::atomic::Ordering::Relaxed) == N { println!(); 1 } else { 2 }"
    bodies = ["if x < 5 { CALL(x) } else { N }", "{ G.store(N, std::sync::atomic::Ordering::Relaxed); G.load(std::sync::atomic::Ordering::Relaxed) }", "G.load(std::sync::atomic::Ordering::Relaxed)", "now()", "{ println!(\"{x}\"); N }",
        "each(OTHER, x)", "each(|one| one % 3 + N, x)", "if x == 0 { N } else { CALL(x - 1) }", "format!(\"{}\", x % 100).len() as u32", "TABLE[(x % 4) as usize]", "*Box::new(CALL(x))", "[N, x].iter().map(|one| OTHER(*one)).max().unwrap_or(N)",
        "(&A as &dyn V).of(x)", "(if x < 3 { &A as &dyn V } else { &B }).of(x)", "std::panic::catch_unwind(|| OTHER(x)).unwrap_or(N)", "KEPT.with(|one| one.get())", "vec![N; 3][(x % 3) as usize]", "x.checked_add(N).unwrap_or(N)"]

    def name(self, at, there, here): return f"f{at}" if there == here else f"crate::other::f{at}" if there else f"crate::f{at}"

    def function(self, state, at, file):
        one = state.functions[at]; limit = self.limit.format(1, 12) if one["limit"] else ""
        return f"{self.lines(one)}pub fn f{at}(x: u32{limit}) -> u32 {{ {self.body(state, at, file).replace('TWO(', 'two::<A>(')} }}\n"

    def head(self, state, file):
        text = "#![allow(warnings)]\nmod other;\n" if not file else ""
        if file: return "use crate::*;\n"
        two = [self.name(one % len(state.functions), state.functions[one % len(state.functions)]["file"], file) for one in state.two]
        text += f"use std::sync::atomic::AtomicU32;\npub static G: AtomicU32 = AtomicU32::new({state.numbers[0]});\npub const TABLE: [u32; 4] = [{', '.join(map(str, state.numbers[:4]))}];\nthread_local! {{ pub static KEPT: std::cell::Cell<u32> = std::cell::Cell::new({state.numbers[1]}); }}\n"
        text += f"pub trait V {{ fn of(&self, x: u32) -> u32; }}\npub struct A;\npub struct B;\nimpl V for A {{ fn of(&self, x: u32) -> u32 {{ {self.small(state, 0, two[0])} }} }}\nimpl V for B {{ fn of(&self, x: u32) -> u32 {{ {self.small(state, 1, two[1])} }} }}\nimpl Default for A {{ fn default() -> A {{ A }} }}\nimpl Default for B {{ fn default() -> B {{ B }} }}\n"
        text += f"{self.lines(state.shared)}pub fn two<T: V + Default>(x: u32) -> u32 {{ if x == 0 {{ T::default().of(x) }} else {{ two::<T>(x - 1) }} }}\n{self.lines(state.each)}pub fn each(by: impl Fn(u32) -> u32, x: u32) -> u32 {{ by(x % 9) }}\n"
        return text + "pub fn now() -> u32 { std::time::SystemTime::now().elapsed().map_or(0, |one| one.subsec_nanos()) % 5 }\n"

    def small(self, state, at, name): return [str(state.numbers[at]), f"{name}(x % 3)", "now()", "x % 4"][state.kinds[at] % 4]

    def foot(self, state, file):
        calls = " ".join(f'println!("{{}}", {self.name(at, one["file"], file)}(x));' for at, one in enumerate(state.functions))
        return "" if file else f"fn main() {{ let x = std::env::args().count() as u32; two::<B>(x % 3); {calls} }}\n"

    def more(self, state): return {"Cargo.toml": f'[package]\nname = "p"\nversion = "0.1.0"\nedition = "2021"\n[profile.dev]\noverflow-checks = {"true" if state.settings[0] else "false"}\n'}


class C(Language):
    files = ["src/a.c", "src/b.c"]
    asks = "g == N ? (puts(\"!\"), 1) : 2"
    limit, gives, uses = " /* holds: {0}..={1} */", "// holds: gives {0}..={1}\n", "// holds: uses {0}\n"
    bodies = ["x < 5 ? CALL(x) : N", "(g = N, g)", "g", "now()", "(puts(\"!\"), N)", "each(OTHER, x)", "x == 0 ? N : CALL(x - 1)", "(unsigned)strlen(\"text\") + N", "table[x % 4]", "by[x % 2](x)", "copied(x, N)", "(unsigned)atoi(\"13\") % 9", "abs((int)(x % 9)) + N", "(kept_by(OTHER), run_kept(x))", "kept_here(x)", "(unsigned)isdigit((int)(x % 128))"]

    def name(self, at, there, here): return f"f{at}"

    def function(self, state, at, file):
        one = state.functions[at]; limit = self.limit.format(1, 12) if one["limit"] else ""
        return f"{self.lines(one)}unsigned f{at}(unsigned x{limit}) {{ return {self.body(state, at, file).replace('TWO(', 'two(')}; }}\n"

    def head(self, state, file): return f'#include "common.h"\n' + ("" if file else self.shared(state))

    def shared(self, state):
        two = [f"f{one % len(state.functions)}" for one in state.two]
        text = f"unsigned g = {state.numbers[0]};\nconst unsigned table[4] = {{{', '.join(map(str, state.numbers[:4]))}}};\nunsigned (*const by[2])(unsigned) = {{{', '.join(two)}}};\nstatic unsigned (*kept)(unsigned) = {two[0]};\n"
        text += f"{self.lines(state.shared)}unsigned two(unsigned x) {{ return x == 0 ? {Rust.small(self, state, 0, two[0])} : two(x - 1); }}\n{self.lines(state.each)}unsigned each(unsigned (*one)(unsigned), unsigned x) {{ return one(x % 9); }}\n"
        text += "void kept_by(unsigned (*one)(unsigned)) { kept = one; }\nunsigned run_kept(unsigned x) { return kept(x); }\nunsigned now(void) { return (unsigned)time(0) % 5; }\n"
        return text + "unsigned copied(unsigned x, unsigned n) { unsigned a[4] = {1, 2, 3, 4}, b[4]; memcpy(b, a, sizeof a); b[n % 4] = x; return b[(n + 1) % 4]; }\n"

    def foot(self, state, file): return "" if not file else "int main(void) { return (int)two(3); }\n"

    def more(self, state):
        functions = "".join(f"unsigned f{at}(unsigned x);\n" for at in range(len(state.functions)))
        head = "#include <ctype.h>\n#include <stdio.h>\n#include <stdlib.h>\n#include <string.h>\n#include <time.h>\nextern unsigned g;\nextern const unsigned table[4];\nextern unsigned (*const by[2])(unsigned);\n"
        head += f"unsigned two(unsigned x);\nunsigned each(unsigned (*one)(unsigned), unsigned x);\nvoid kept_by(unsigned (*one)(unsigned));\nunsigned run_kept(unsigned x);\nunsigned now(void);\nunsigned copied(unsigned x, unsigned n);\nstatic inline unsigned kept_here(unsigned x) {{ return x % 5 + {state.numbers[2]}; }}\n"
        return {"src/common.h": head + functions}


class Java(Language):
    files = ["src/A.java", "src/B.java"]
    asks = "G == N ? said(1) : 2"
    bodies = ["x < 5 ? CALL(x) : N", "set(N)", "G", "now()", "said(N)", "each(p.OTHER, x)", "each(one -> Math.floorMod(one, 3) + N, x)", "x == 0 ? N : CALL(x - 1)", "String.valueOf(Math.floorMod(x, 100)).length()", "TABLE[Math.floorMod(x, 4)]", "new int[] {N, x}[Math.floorMod(x, 2)]",
        "new One().of(x)", "(x < 3 ? new One() : new Two()).of(x)", "caught(x, N)", "Math.max(x, N)", "KEPT.of(x)", "java.util.List.of(1, 2, N).get(Math.floorMod(x, 3))", "\"text\".length() + N", "Later.H", "Math.floorMod(x, 9) + N"]

    def name(self, at, there, here): return f"{'AB'[there]}.f{at}"

    def function(self, state, at, file):
        one = state.functions[at]; limit = self.limit.format(1, 12) if one["limit"] else ""
        body = self.body(state, at, file).replace("TWO(", "A.two(")
        while "p." in body and "p.A.f" in body or "p.B.f" in body: body = body.replace("p.A.f", "A::f").replace("p.B.f", "B::f")
        return "  " + self.lines(one).replace("\n", "\n  ") + f"public static int f{at}(int x{limit}) {{ return {body}; }}\n"

    def head(self, state, file):
        if file: return "public class B extends Base {\n"
        return "public class A extends Base {\n"

    def foot(self, state, file): return "}\n" if file else "  public static void main(String[] all) { System.out.println(two(all.length)); }\n}\n"

    def more(self, state):
        two = [self.name(one % len(state.functions), state.functions[one % len(state.functions)]["file"], None) for one in state.two]
        start = ["", f"static {{ G = {state.numbers[3]}; }}", "static { H = Base.G + 1; }", f"static {{ H = {two[0]}(2); }}"][state.kinds[2] % 4]
        base = f"public class Base {{\n  public static int G{f' = {state.numbers[0]}' if state.settings[0] else ''};\n  {'final ' if state.settings[1] else ''}static int[] TABLE = {{{', '.join(map(str, state.numbers[:4]))}}};\n  interface V {{ int of(int x); }}\n"
        base += f"  static class One implements V {{ public int of(int x) {{ return {self.small(state, 0, two[0])}; }} }}\n  static class Two implements V {{ public int of(int x) {{ return {self.small(state, 1, two[1])}; }} }}\n  {'final ' if state.settings[2] else ''}static V KEPT = new One();\n"
        base += "  " + self.lines(state.shared).replace("\n", "\n  ") + "public static int two(int x) { return x <= 0 ? new One().of(0) : two(x - 1); }\n  " + self.lines(state.each).replace("\n", "\n  ") + "static int each(java.util.function.IntUnaryOperator by, int x) { return by.applyAsInt(Math.floorMod(x, 9)); }\n"
        base += "  static int set(int n) { G = n; return G; }\n  static int now() { return (int) (System.currentTimeMillis() % 5); }\n  static int said(int n) { System.out.println(n); return n; }\n"
        base += "  static int caught(int x, int n) { try { return A.f0(x); } catch (RuntimeException one) { return n; } }\n}\n"
        return {"src/Base.java": base, "src/Later.java": f"public class Later {{\n  static int H = {state.numbers[2]};\n  {start}\n}}\n"}

    def small(self, state, at, name): return [str(state.numbers[at]), f"{name}(Math.floorMod(x, 3))", "now()", "Math.floorMod(x, 4)"][state.kinds[at] % 4]


class Dotnet(Language):
    files = ["A.fs", "B.fs"]
    asks = "(if G = N then (printfn \"!\"; 1) else 2)"
    limit = " (* holds: {0}..={1} *)"
    bodies = ["(if x < 5 then CALL(x) else N)", "(G <- N; G)", "G", "now()", "(printfn \"!\"; N)", "each OTHER x", "each (fun one -> one % 3 + N) x", "(if x <= 0 then N else CALL(x - 1))", "table.[abs (x % 4)]", "(One() :> V).Of x", "(if x < 3 then One() :> V else Two() :> V).Of x",
        "(try CALL(x) with _ -> N)", "(string (abs (x % 100))).Length", "max x N", "List.length [N; x]", "\"text\".Length + N", "(match x with 0 -> N | _ -> 3)", "kept.Of x"]

    def name(self, at, there, here): return f"f{at}"

    def body(self, state, at, file):
        # Only what stands above it is there
        one = dict(state.functions[at]); above = [other for other, its in enumerate(state.functions) if (its["file"], other) < (file, at)]
        if not above: one["body"] = [0, 1, 2][one["body"] % 3]
        else: one["calls"] = above[one["calls"] % len(above)]
        old, state.functions[at] = state.functions[at], one
        try: return Language.body(self, state, at, file)
        finally: state.functions[at] = old

    def function(self, state, at, file):
        one = state.functions[at]; limit = self.limit.format(1, 12) if one["limit"] else ""
        return f"{self.lines(one)}let f{at} (x: int{limit}) : int = {self.body(state, at, file).replace('TWO(', 'two(')}\n"

    def head(self, state, file):
        if file: return "module B\nopen Base\nopen A\n"
        return "module A\nopen Base\n"

    def foot(self, state, file): return "" if not file else "[<EntryPoint>]\nlet main all = two all.Length\n"

    def more(self, state):
        small = lambda at: [str(state.numbers[at]), "now ()", "x % 4"][state.kinds[at] % 3]
        start = ["", f"G <- {state.numbers[3]}\n", "printfn \"starts\"\n"][state.kinds[2] % 3]
        base = f"module Base\nlet mutable G = {state.numbers[0]}\nlet table = [| {'; '.join(map(str, state.numbers[:4]))} |]\nlet now () : int = System.DateTime.UtcNow.Second % 5\ntype V = abstract Of: int -> int\n"
        base += f"type One() = interface V with member _.Of x = {small(0)}\ntype Two() = interface V with member _.Of x = {small(1)}\n{'let mutable' if state.settings[0] else 'let'} kept = One() :> V\n"
        base += f"{self.lines(state.shared)}let rec two (x: int) : int = if x <= 0 then (One() :> V).Of 0 else two (x - 1)\n{self.lines(state.each)}let each (by: int -> int) (x: int) : int = by (abs (x % 9))\n{start}"
        project = '<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><OutputType>Exe</OutputType><TargetFramework>net8.0</TargetFramework>' + ("<CheckForOverflowUnderflow>true</CheckForOverflowUnderflow>" if state.settings[1] else "") + "</PropertyGroup><ItemGroup>"
        return {"Base.fs": base, "P.fsproj": project + '<Compile Include="Base.fs" /><Compile Include="A.fs" /><Compile Include="B.fs" /></ItemGroup></Project>\n'}


class State:
    def __init__(self, pick, language):
        self.pick, self.language, self.gap, self.two = pick, language, 0, [pick.randrange(9), pick.randrange(9)]
        self.functions = [self.fresh() for _ in range(pick.randint(7, 12))]; self.shared, self.each = self.fresh(), self.fresh()
        # At first, most of the lines are to be right: only then can a change take something away
        self.numbers, self.kinds, self.settings = [pick.choice(NUMBERS[:5]) for _ in range(4)], [pick.randrange(4) for _ in range(3)], [pick.random() < .5 for _ in range(3)]

    def fresh(self):
        pick = self.pick; maybe = lambda many, often: pick.randrange(many) if pick.random() < often else None
        return {"file": pick.randrange(2), "limit": pick.random() < .15, "gives": maybe(len(GIVES), .8), "uses": maybe(len(USES), .7), "body": pick.randrange(len(COMMON) if pick.random() < .5 else 99), "calls": pick.randrange(9), "number": pick.choice(NUMBERS)}

    def change(self):
        """One thing, and says which."""
        pick = self.pick; at = pick.choice([0, 1, 2, 3, 4, 5, 6, 7, 7, 8, 8, 9, 9, 9, 10, 11])
        if at < 6:
            many = len(self.functions); number = pick.randrange(many + 2); one = [*self.functions, self.shared, self.each][number]; what = pick.choice(["file", "limit", "gives", "uses", "body", "body", "body", "calls", "number", "number"])
            one[what] = self.fresh()[what]; return f"f{number}: {what}" if number < many else ["two", "each"][number - many] + ": " + what
        if at == 6: self.gap = pick.randrange(3); return "empty lines at the top"
        if at == 7: self.two[pick.randrange(2)] = pick.randrange(9); return "who stands behind two"
        if at == 8: self.numbers[pick.randrange(4)] = pick.choice(NUMBERS); return "a number at the start"
        if at == 9: self.kinds[pick.randrange(3)] = pick.randrange(4); return "what the two do, or the start"
        if at == 10: which = pick.randrange(3); self.settings[which] = not self.settings[which]; return "a setting"
        if len(self.functions) > 2 and pick.random() < .5: self.functions.pop(); return "a function less"
        self.functions.append(self.fresh()); return "a function more"

    def files(self): return {**{name: self.language.text(self, at) for at, name in enumerate(self.language.files)}, **self.language.more(self)}


def damage(cache, pick):
    """Each folder has the same chance, or the compiler's own ones would get it all."""
    path = cache
    while os.path.isdir(path):
        inside = sorted(os.listdir(path))
        if not inside: return None
        path = os.path.join(path, pick.choice(inside))
    if os.path.islink(path) or not os.path.isfile(path): return None
    data = open(path, "rb").read(); how = pick.choice(["half", "empty", "zeros", "letter"])
    if how == "letter" and data: at = pick.randrange(len(data)); data = data[:at] + bytes([data[at] ^ (1 << pick.randrange(7))]) + data[at + 1:]
    else: data = {"half": data[:len(data) // 2], "empty": b"", "zeros": b"\0" * len(data)}.get(how, data)
    was = os.stat(path); os.chmod(path, 0o600); open(path, "wb").write(data)
    if pick.random() < .5: os.utime(path, ns=(was.st_atime_ns, was.st_mtime_ns))
    return f"{how} in {os.path.relpath(path, cache)}"


def check(holds, root, cache):
    ran = subprocess.run([holds, "check", "--json", root], capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": cache})
    return ran.returncode, collections.Counter(ran.stdout.replace(cache, "CACHE").splitlines()), ran.stderr


KEEP = os.environ.get("KEEP")


def walk(holds, name, steps, seed):
    pick, said, count = random.Random(f"{name} {seed}"), [], collections.Counter()
    state, before = State(pick, {"rust": Rust, "c": C, "java": Java, "dotnet": Dotnet}[name]()), None
    with moment.folder("stale") as top:
        top = os.path.realpath(top); root, now = top + "/project", {}
        for step in range(steps + 1):
            did = state.change() if step else "at the beginning"; hurt = None
            if step and pick.randrange(100) < DAMAGE: hurt = damage(top + "/old", pick); did = f"{hurt}, and {did}" if pick.random() < .5 else hurt or did
            for file, text in state.files().items():
                if now.get(file) != text: now[file] = text; path = f"{root}/{file}"; os.makedirs(os.path.dirname(path), exist_ok=True); open(path, "w").write(text)
            old, fresh = check(holds, root, top + "/old"), check(holds, root, top + "/fresh"); shutil.rmtree(top + "/fresh", ignore_errors=True)
            count["lines"] += sum(fresh[1].values()); count["not read"] += sum("wasn't read" in one or '"error"' in one for one in fresh[1]); count["changed"] += before not in (None, fresh[1]); before = fresh[1]
            count["ok"] += sum('"ok"' in one or '"kept"' in one for one in fresh[1])
            if old[:2] != fresh[:2]:
                count["WRONG"] += 1; said.append(f"{name}, seed {seed}, step {step}: {did}: {old[0]} instead of {fresh[0]}" + "".join(f"\n   old cache: {one[:400]}" for one in list(old[1] - fresh[1])[:3]) + "".join(f"\n   empty one: {one[:400]}" for one in list(fresh[1] - old[1])[:3]))
                if KEEP: shutil.copytree(root, f"{KEEP}/{name}-{seed}-{step}", dirs_exist_ok=True)
                shutil.rmtree(top + "/old")
    return count["WRONG"], "\n".join(said + [f"{name}, seed {seed}: {steps} steps, {count['changed']} of them changed something, {count['lines']} lines, {count['ok']} of them fine, {count['not read']} not read, {count['WRONG']} WRONG"])


if __name__ == "__main__":
    holds, steps, seed = os.path.abspath(sys.argv[1]), int(sys.argv[2]) if len(sys.argv) > 2 else 12, int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6)
    with ThreadPoolExecutor(int(os.environ.get("JOBS", 4))) as pool: all_ = list(pool.map(lambda name: walk(holds, name, steps, seed), sys.argv[4:] or ["rust", "c", "java", "dotnet"]))
    print("\n".join(one[1] for one in all_)); sys.exit(sum(one[0] for one in all_) > 0)
