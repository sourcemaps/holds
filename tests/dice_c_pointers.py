"""Random C functions that get addresses. Each runs with many states: the same cell twice, an address into the middle of another one, a global, and null where it asks.
usage: dice_c_pointers.py HOLDS [functions, 100] [seed]    Three lines for each: one that's always right, one that leaves out something that has come out, and
one with just what came out. Nothing here is undefined, unless something is null that a function has asked about. So the inputs of each "mistake" are run as well."""
import collections, json, os, random, re, subprocess, sys, tempfile
holds, count, seed = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 100, int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6)
pick = random.Random(seed)
head = """#include <stdio.h>
#include <string.h>
typedef struct Cell { int v, w; struct Cell *next; short s[2]; } Cell;
int g; Cell one;
static int get(const Cell *c) { return c->v; }
static void set(Cell *c, int x) { c->v = x; }
static int is_there(const Cell *c) { return c ? 1 : 0; }
static int add(int a, int b) { return (int)((unsigned)a + (unsigned)b); }
static void swap(Cell *a, Cell *b) { Cell c = *a; *a = *b; *b = c; }
static void swap_ints(int *a, int *b) { int c = *a; *a = *b; *b = c; }
static int *second(Cell *c) { return &c->w; }
"""
def number(): return str(pick.choice([0, 1, 2, 3, 5, 7, 9, 15, -1, 100]))
def cell(): return pick.choice(["p", "p", "q", "q", "(&one)", "(&t)"])
def place(): return pick.choice([f"{cell()}->v", f"{cell()}->w", f"{cell()}->v", "*r", "*r", "g", "x", f"{cell()}->s[a & 1]", f"{cell()}->s[1]", f"*second({cell()})"])
def value(deep):
    if deep <= 0 or pick.random() < .25: return pick.choice(["a", number(), place(), place(), place()])
    a, b = value(deep - 1), value(deep - 1); how = pick.randrange(12)
    if how < 2: return f"add({a}, {b})"
    if how == 2: return f"({a} {pick.choice('&|^')} {b})"
    if how == 3: return f"({a} & {pick.choice([1, 3, 7, 15])})"
    if how == 4: return f"({a} {pick.choice(['<', '>', '==', '!='])} {b})"
    if how == 5: return f"({a} ? {b} : {value(deep - 1)})"
    if how == 6: return f"get({cell()})"
    if how == 7: return f"({cell()} == {cell()})"
    if how == 8: return f"(r == &{cell()}->{pick.choice('vw')})"
    if how == 9: return pick.choice(["(r == &g)", "(p->next != 0)", "(q->next == p)", "is_there(p)", "is_there(q)", "(p != 0)" if pick.random() < .3 else "(q == p)", "(r != &x)"])
    if how == 10: return f"({a} == {a})"
    return f"({a} * 0)" if pick.random() < .3 else a
def step(deep):
    how = pick.randrange(24)
    if how < 9: return f"{place()} = {value(2)};"
    if how == 9: return f"set({cell()}, {value(1)});"
    if how == 10: return f"swap({cell()}, {cell()});"
    if how == 11: return f"swap_ints(r, &{cell()}->{pick.choice('vw')});"
    if how == 12: return f"*{cell()} = *{cell()};"
    if how == 13: return pick.choice(["p = q;", "q = &one;", "r = &p->w;", "r = &t.v;", "r = &q->v;", "r = &g;", "q = p;", "p = &t;", "r = second(q);", "p->next = q;", "if (p->next) q = p;"])
    if how == 14: return f"memset(&{cell()}->{pick.choice(['w', 'v', 's'])}, 0, 4);"
    if how == 15: return f"memmove({cell()}->s, {cell()}->s, {pick.choice(['4', 'a', '2'])});"
    if how == 16: return f"memmove(&{cell()}->v, &{cell()}->{pick.choice('vw')}, {pick.choice(['4', 'a'])});"
    if how == 17: return f"x = {value(2)};"
    if deep <= 0: return f"x = add(x, {value(1)});"
    if how < 21: return f"if ({value(1)}) {{ {steps(deep - 1)} }}" + (f" else {{ {steps(deep - 1)} }}" if pick.random() < .5 else "")
    if how < 23: return f"for (int i = 0; i < {pick.choice(['2', '3', 'a'])}; i++) {{ {steps(deep - 1)} }}"
    return f"if (is_there({pick.choice('pq')})) {{ {steps(deep - 1)} }}"
def steps(deep): return " ".join(step(deep) for _ in range(pick.choice([1, 1, 2, 3])))
# Which of the two it asks about itself, before anything else. The other one is never null
asks = [pick.choice(["", "", "p", "q"]) for _ in range(count)]
def body(i): return "{ int x = " + number() + "; Cell t = {1, 2, 0, {3, 4}}; " + (f"if (!{asks[i]}) return {pick.randrange(16)}; " if asks[i] else "") + " ".join(step(2) for _ in range(pick.choice([1, 2, 3, 4]))) + f" return ({value(3)}) & 15; }}"
functions = [body(i) for i in range(count)]
def code(line): return head + "\n".join(f"{line(i)}int f{i}(int a /* holds: 0..=4 */, Cell *p, Cell *q, int *r) {one}" for i, one in enumerate(functions)) + "\n"
folder = tempfile.mkdtemp(prefix="dice-c-", dir=os.environ.get("HOLDS_DICE"))
def run(name, text, say, **more):
    with open(f"{folder}/{name}", "w") as file: file.write(text)
    return subprocess.run(say, capture_output=True, text=True, cwd=folder, **more)
main = code(lambda i: "") + "static int (*const all[])(int, Cell *, Cell *, int *) = {" + ", ".join(f"f{i}" for i in range(count)) + """};
int main(void) {
    int f, a, np, nq, nr, z, v[4]; Cell x, y;
    while (scanf("%d %d %d %d %d %d %d", &f, &a, &np, &nq, &nr, &z, &g) == 7) {
        for (int i = 0; i < 3; i++) {
            int next; if (scanf("%d %d %d %d %d", v, v + 1, v + 2, v + 3, &next) != 5) return 1;
            Cell c = {v[0], v[1], next == 1 ? &x : next == 2 ? &y : 0, {v[2], v[3]}}; *(i == 0 ? &x : i == 1 ? &y : &one) = c;
        }
        Cell *p = np == 0 ? 0 : np == 1 ? &x : &one, *q = nq == 0 ? 0 : nq == 1 ? &y : nq == 2 ? p : &one;
        int *r = nr == 1 ? &z : nr == 2 ? &g : nr == 3 ? &one.w : nr == 4 && p ? &p->v : nr == 5 && p ? &p->w : q ? &q->v : &z;
        printf("%d\\n", all[f](a, p, q, r));
    }
}
"""
def small(): return pick.choice([0, 1, 2, 3, 5, 7, 8, 9, 15, 16, 100, -1, -2, 2147483647, -2147483648, pick.randrange(-20, 20)])
def lies(): return f"{small()} {small()} {small() % 65536 - 32768} {small() % 65536 - 32768} {pick.choice([0, 0, 1, 2])}"
def state(i): return f"{i} {pick.randrange(5)} {0 if asks[i] == 'p' and pick.random() < .1 else pick.choice([1, 1, 2])} {0 if asks[i] == 'q' and pick.random() < .1 else pick.choice([1, 1, 2, 3])} {pick.randrange(1, 7)} {small()} {small()} {lies()} {lies()} {lies()}"
for name, says in (("gcc", ["gcc", "-O1", "-fsanitize=address,undefined", "-fno-sanitize-recover=all"]), ("clang", ["clang", "-O2"]),
    # gcc looks at nothing for `p->v == p->v`, not even with its sanitizer
    ("all", ["clang", "-O0", "-fsanitize=undefined", "-fsanitize-trap=undefined"])):
    done = run(f"{name}.c", main, [*says, "-w", f"{name}.c", "-o", name])
    if done.returncode: sys.exit(done.stderr[:3000])
def results(states):
    """What comes out for each. "undefined": gcc's sanitizer has stopped it. None: the compilers differ."""
    both = []
    for name in ("gcc", "clang", "all"):
        ran = subprocess.run([f"{folder}/{name}"], input="\n".join(states) + "\n", capture_output=True, text=True)
        both.append(ran.stdout.split())
        if len(both[-1]) < len(states): return [one for state in states for one in results([state])] if len(states) > 1 else ["undefined"]
    return [int(one[0]) if len(set(one)) == 1 else None for one in zip(*both)]
MANY = 500
came = results([state(i) for i in range(count) for _ in range(MANY)])
assert "undefined" not in came, folder
seen_of = [set(came[i * MANY:i * MANY + MANY]) for i in range(count)]
def limits(i, which):
    lo, hi = min(seen_of[i]), max(seen_of[i])
    if which == "right": return 0, 15
    if which == "seen": return lo, hi
    return (lo + 1, hi) if lo < hi and i % 2 else (lo, hi - 1) if lo < hi else (lo + 1, hi + 1)
def given(at):
    """The state that an example names. What it leaves out can be anything."""
    named = dict(re.findall(r"(?:^|, )([apqr]) = (.*?)(?=, [apqr] = |$)", at))
    def of(text):
        def field(name): return re.search(rf"\b{name}: (-?\d+)", text)
        s = re.search(r"\bs: \[(-?\d+|_), (-?\d+|_)\]", text); s = s.groups() if s else ("_", "_")
        return " ".join([one.group(1) if one else str(small()) for one in map(field, "vw")] + [str(small() % 100) if one == "_" else one for one in s] + ["0" if "next: null" in text else str(pick.choice([0, 1, 2]))])
    p, q, r = named.get("p", ""), named.get("q", ""), named.get("r", "")
    a = named.get("a") or str(pick.randrange(5))
    np = 0 if p == "null" else 1; nq = 0 if q == "null" else 2 if "the same one" in q else 1
    z = r if re.fullmatch(r"-?\d+", r) else small()
    return f"{a} {np} {nq} 1 {z} {small()} {of(p)} {of(q)} {lies()}"
seen, wrong = collections.Counter(), 0
for which in ("right", "left out", "seen"):
    said = run("ask.c", code(lambda i: "// holds: gives %d..=%d\n" % limits(i, which)), [holds, "check", f"{folder}/ask.c"])
    answers = {one["function"]: one["types"][0] for one in map(json.loads, said.stdout.splitlines()) if one.get("function") and one.get("types")}
    for i in range(count):
        if None in seen_of[i]: seen["compilers differ"] += 1; continue
        one = answers.get(f"f{i}"); verdict = one["verdict"] if one else "nothing"; why = ""
        seen[f"{which}: {verdict}"] += 1
        if verdict == "nothing": why = "nothing is said"
        elif verdict == "ok" and which == "left out": why = f"it gives {sorted(seen_of[i])}"
        elif verdict == "mistake":
            low, high = limits(i, which)
            got = results([f"{i} " + given(one["at"]) for _ in range(20)])
            if all(one not in (None, "undefined") and low <= one <= high for one in got): why = f"with these inputs it gives {sorted(set(got))}"
        if why:
            wrong += 1
            print(f"WRONG seed {seed} f{i}, {which}: {one}, but {why}\n  int f{i}(int a, Cell *p, Cell *q, int *r) {functions[i]}")
print(f"seed {seed}: {wrong} WRONG.", ", ".join(f"{key} {many}" for key, many in sorted(seen.items())), folder if wrong else "")
if not wrong: __import__("shutil").rmtree(folder)
sys.exit(1 if wrong else 0)
