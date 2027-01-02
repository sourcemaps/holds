"""Random C functions that look at a place in a variable as some kind of number: by its name, a few bytes further, as if another struct lay there, through a condition or a kept
address. A compiler counts on nobody looking at an `int` as a `float`, and -O2 makes use of it. Which kind lies at each byte is known here, so it's known which look is allowed.
usage: dice_c_kinds.py HOLDS [functions, 120] [seed]    WRONG: `ok`, and something gets looked at as another kind, or a compiler gives something else.
How many were allowed and still are `unsure` stands there as well."""
import collections, json, os, random, subprocess, sys, tempfile
holds, count, seed = os.path.abspath(sys.argv[1]), int((sys.argv[2:] or [120])[0]), int((sys.argv[3:] or [random.randrange(10**6)])[0])
pick = random.Random(seed)
SIZES = {"int": 4, "unsigned": 4, "float": 4, "long": 8, "double": 8, "short": 2, "char *": 8}
KIND = {"unsigned": "int"}
# What lies where: the name of each part, its first byte, and its kind
MIXED = [("a", 0, "long"), ("b", 8, "int"), ("c", 12, "short"), ("d", 14, "short"), ("e", 16, "double"), ("f", 24, "char *"), ("g[0]", 32, "float"), ("g[1]", 36, "float"), ("g[2]", 40, "float"), ("in.h", 48, "int"), ("in.i", 56, "long")]
OTHER = [("a", 0, "double"), ("b", 8, "float"), ("c", 12, "short"), ("d", 14, "short"), ("e", 16, "long"), ("f[0]", 24, "int"), ("f[1]", 28, "int"), ("g[0]", 32, "int"), ("g[1]", 36, "float"), ("g2", 40, "unsigned"), ("in.h", 48, "float"), ("in.i", 56, "long")]
HEAD = """struct mixed { long a; int b; short c, d; double e; char *f; float g[3]; struct { int h; long i; } in; };
struct other { double a; float b; short c, d; long e; int f[2]; int g[1]; float g1; unsigned g2; struct { float h; long i; } in; };
struct mixed one; static struct mixed many[3]; int ints[6]; static long longs[3]; double lonely; float floats[4]; void *keeps;
"""
OTHER = [("g1", at, kind) if name == "g[1]" else (name, at, kind) for name, at, kind in OTHER]
parts = lambda name, kind, many: [(f"{name}[{at}]", at * SIZES[kind], kind) for at in range(many)]
def rooms(is_local):
    """Name, address of its beginning, and what lies in there."""
    if is_local: return [("mine", "&mine", [(f"mine.{n}", at, k) for n, at, k in MIXED]), ("row", "row", parts("row", "int", 5)), ("wide", "&wide", [("wide", 0, "long")])]
    at = pick.randrange(3)
    return [("one", "&one", [(f"one.{n}", a, k) for n, a, k in MIXED]), ("many", f"&many[{at}]", [(f"many[{at}].{n}", a, k) for n, a, k in MIXED]), ("many", "many", [(f"many[1].{n}", 64 + a, k) for n, a, k in MIXED]),
            ("ints", "ints", parts("ints", "int", 6)), ("longs", "longs", parts("longs", "long", 3)), ("lonely", "&lonely", [("lonely", 0, "double")]), ("floats", "floats", parts("floats", "float", 4))]
LOCALS = "struct mixed mine = {0}; int row[5] = {0}; long wide = 0; "
def place(of=None):
    """A place, the kind of number that lies there, an expression for its address as some kind, which one, and whether that's allowed."""
    while True:
        name, begin, all = of or pick.choice(rooms(pick.randrange(3) == 0))
        kinds = {at: kind for _, at, kind in all}
        part, at, kind = pick.choice(all)
        new = pick.choice([kind] * 3 + list(SIZES))
        how = pick.choice(["name", "name", "bytes", "further", "other", "pointer"])
        if how == "name": text, to = f"({new} *)&{part}", at
        elif how == "pointer": text, to = f"({new} *)(void *)&{part}", at
        elif how == "bytes":
            to = at + pick.choice([0, 0, 0, SIZES[new] if SIZES[new] < SIZES[kind] else 0])
            text = f"({new} *)((char *){begin} + {to})"
        elif how == "further":
            n = pick.choice([1, 1, 2, 3]); to = at + n * SIZES[new]; text = f"({new} *)&{part} + {n}"
        else:
            if not any(one in part for one in ("one", "many", "mine")) or begin == "many": continue
            field, to, lies = pick.choice(OTHER)
            new = pick.choice([lies, lies, new]); text = f"({new} *)&((struct other *){begin})->{field}"
        # Each look at an even place, and at the numbers that it knows
        inside = next(((n, a, k) for n, a, k in all if a <= to and to + SIZES[new] <= a + SIZES[k]), None)
        if not inside or to % SIZES[new]: continue
        real = kinds.get(to)
        return inside, text, new, real is not None and KIND.get(real, real) == KIND.get(new, new)
def put(kind, one): return f"({kind})&one" if kind == "char *" and one else f"({kind})0" if kind == "char *" else str(one)
helpers, functions = {}, []
for at in range(count):
    (part, _, kind), text, new, is_fine = place()
    way = pick.choice(["here", "here", "call", "choice", "kept"])
    name = lambda one: one.replace(" *", "_address")
    if way == "call":
        helper = f"both_{name(kind)}_{name(new)}"
        helpers[helper] = f"__attribute__((noinline)) static int {helper}({kind} *a, {new} *b) {{ *a = {put(kind, 1)}; *b = {put(new, 0)}; return *a == {put(kind, 1)}; }}\n"
        body = f"return {helper}(&{part}, {text});"
    elif way == "choice":
        # Both ways have to be allowed. The second one leads to the same kind of number
        (part2, _, kind2), text2, new2, is_fine2 = place()
        if new2 != new: (part2, _, kind2), text2, is_fine2 = (part, 0, kind), text, is_fine
        is_fine = is_fine and is_fine2
        body = f"{part} = {put(kind, 1)}; {part2} = {put(kind2, 1)}; {new} *p = k ? {text} : {text2}; *p = {put(new, 0)}; return ({part} == {put(kind, 1)}) + ({part2} == {put(kind2, 1)});"
    elif way == "kept": body = f"{part} = {put(kind, 1)}; keeps = {text}; *({new} *)keeps = {put(new, 0)}; return {part} == {put(kind, 1)};"
    else: body = f"{part} = {put(kind, 1)}; {new} *p = {text}; *p = {put(new, 0)}; return {part} == {put(kind, 1)};"
    functions.append((is_fine, way, f"int f{at}(int k) {{ {LOCALS if any(one in body for one in ('mine', 'row', 'wide')) else ''}{body} }}"))
folder = tempfile.mkdtemp(prefix="dice-kinds-", dir=os.environ.get("HOLDS_DICE"))
code = HEAD + "".join(helpers.values()) + "\n".join(one[2] for one in functions)
open(f"{folder}/run.txt", "w").write(code + "\n#include <stdio.h>\nint main(void) {\n" + "".join(f'    printf("%d %d\\n", f{at}(0), f{at}(1));\n' for at in range(count)) + "}\n")
def run(*how):
    subprocess.run([*how, "-w", "-xc", "run.txt", "-o", "run"], cwd=folder, check=True)
    said = subprocess.run([f"{folder}/run"], capture_output=True, text=True).stdout.splitlines(); os.remove(f"{folder}/run")
    return [tuple(map(int, one.split())) for one in said]
truth = run("gcc", "-O0", "-fno-strict-aliasing")
fast = [run("gcc", "-O2"), run("clang", "-O2")]
if any(len(one) != count for one in [truth, *fast]): sys.exit(f"it didn't run: {folder}")
lines = [f"// holds: gives {min(one)}..={max(one)}" for one in truth]
open(f"{folder}/a.c", "w").write(HEAD + "".join(helpers.values()) + "\n".join(f"{line}\n{one[2]}" for line, one in zip(lines, functions)) + "\n")
said = subprocess.run([holds, "check", folder], capture_output=True, text=True).stdout.splitlines()
answers = {one["function"]: one for one in map(json.loads, said) if one.get("function")}
seen, wrong = collections.Counter(), 0
for at, (is_fine, way, text) in enumerate(functions):
    verdict = (answers.get(f"f{at}", {}).get("types") or [{"verdict": "silent"}])[0]["verdict"]
    is_odd = any(not min(truth[at]) <= one <= max(truth[at]) for other in fast for one in other[at])
    seen[f"{'allowed' if is_fine else 'not allowed'}: {verdict}"] += 1
    seen["a compiler makes something else of it"] += is_odd
    if is_odd and is_fine: print(f"the generator counts that as allowed, and it isn't: {text}")
    if verdict not in ("ok", "unsure") or verdict == "ok" and (not is_fine or is_odd):
        wrong += 1
        if wrong < 20: print(f"WRONG f{at} is {verdict}, {way}, {'allowed' if is_fine else 'not allowed'}{', and a compiler makes something else of it' if is_odd else ''}: {text}")
    elif os.environ.get("SHOW") and is_fine and verdict != "ok": print(f"needless: {text}")
print(f"seed {seed}: {wrong} WRONG. " + ", ".join(f"{one} {many}" for one, many in sorted(seen.items())), folder if wrong else "")
if not wrong: __import__("shutil").rmtree(folder)
sys.exit(wrong > 0)
