"""Random C expressions whose parts change what the others look at. gcc and clang both run them, with -O0 and -O2, and often in another order. The line says
what comes out with clang, so it has to be `unsure` wherever another one gives something else.
usage: dice_c_order.py HOLDS [functions, 150] [seed]"""
import collections, json, os, random, subprocess, sys, tempfile
holds, count, seed = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 150, int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6)
pick = random.Random(seed)
HEAD = """struct two { int a, b; }; struct bits { unsigned a : 4, b : 4; };
static int g, h; static int all[4]; static struct two both;
static int next(void) { return ++g & 7; } static int get(void) { return g & 7; } static int set(int x) { g = x & 7; return x & 3; } static int other(void) { return ++h & 7; }
static int put(int *p, int x) { *p = x & 7; return x & 1; } static int see(const int *p) { return *p & 7; } static void quietly(void) { g = (g + 3) & 7; }
static int minus(int a, int b) { return a - b; } static int first(int a, int b) { return a; } static int last(int a, int b) { return b; }
static struct two make(int a, int b) { struct two t = {a, b}; return t; } static int mixed(struct two t, int c) { return t.a * 2 + t.b - c; }
static int apply(int (*f)(int), int x) { return f(x); } static int twice(int x) { return x * 2 & 15; }
static int (*const table[])(int) = {twice, set};
#define SET(x) (set(x), 0)
#define LARGER(a, b) ((a) > (b) ? (a) : (b))
#define ONCE(a, b) ({ int one = (a), two = (b); one > two ? one : two; })
#define BOTH(a, b) minus(SET(a), b)
#define ADD(a, b) ((a) + (b))
#define TAKE(n, b) minus(n++, b)
#define DOWN(n, b) ((n)-- + (b))
#define PUT(p, b) (*(p)++ = (b))
"""
def small(): return pick.choice(["0", "1", "2", "3", "a", "5"])
def part(deep):
    how = pick.randrange(41 if deep > 0 else 20)
    if how < 20: return ["next()", "get()", f"set({small()})", "other()", "g", "h", f"(g = {small()})", "g++", "++x", "x", f"put(&x, {small()})", "see(&x)", "all[1]", small(), "own[1]", f"(own[a & 1] = {small()})", "t.a++", f"(t.b = {small()})", "t.b", "own[0]--"][how]
    a, b = part(deep - 1), part(deep - 1)
    return [f"minus({a}, {b})", f"last({a}, {b})", f"first({a}, {b})", f"({a}, {b})", f"({a} + {b})", f"({a} - {b})", f"({a} && {b})", f"({a} || {b})", f"({a} ? {b} : {part(0)})",
        f"({{ {a}; {b}; }})", f"({{ int y = {a}; quietly(); y; }})", f"((int[]){{{a}, {b}}})[{pick.randrange(2)}]", f"make({a}, {b}).{pick.choice('ab')}", f"mixed(make({a}, {b}), {part(0)})", f"((struct two){{{a}, {b}}}).{pick.choice('ab')}",
        f"{pick.choice(['SET', 'twice', 'see(&x) + twice'])}({a})", f"{pick.choice(['LARGER', 'ONCE', 'BOTH', 'ADD'])}({a}, {b})", f"apply({pick.choice(['twice', 'set'])}, {a})", f"{pick.choice(['TAKE', 'DOWN'])}({pick.choice(['g', 'x', 'all[0]', 'own[1]', 't.a', 'both.b'])}, {b})", f"table[{pick.choice(['0', '1', 'a & 1'])}]({a})", f"(all[{small()} & 3] = {a})"][how - 20]
def statement():
    return pick.choice([lambda: f"x = {part(2)};", lambda: f"x += {part(1)};", lambda: f"all[{part(1)} & 3] = {part(1)};", lambda: f"both = make({part(1)}, {part(1)}); x += both.a;", lambda: f"struct two s = {{{part(1)}, {part(1)}}}; x -= s.b;",
        lambda: f"if ({part(1)}) x = {part(1)};", lambda: f"for (int i = 0; i < 2; i++) x = {part(1)} & 7;", lambda: f"*(g & 1 ? &x : &h) = {part(1)};", lambda: f"{{ int *p = own + (a & 1); PUT(p, {part(1)}); x += p[-1] + {part(1)}; }}", lambda: f"both.a = {part(1)}, both.b = {part(1)};"])()
bodies = [f"{{ g = {small()}; h = 1; int x = 1, own[4] = {{1, 2}}; struct wide {{ int a, b, c; }} t = {{2, 1}}; {statement() if pick.random() < .5 else ''} int r = {part(2)}; return r * 8 + (g & 7); }}" for _ in range(count)]
def code(lines): return HEAD + "\n".join(f"{lines[i]}\nint f{i}(int a /* holds: 0..=3 */) {one}" for i, one in enumerate(bodies)) + "\n"
folder = tempfile.mkdtemp(prefix="dice-order-", dir=os.environ.get("HOLDS_DICE"))
with open(f"{folder}/run.c", "w") as file:
    file.write("#include <stdio.h>\n" + code([""] * count) + "#define RUN(n) for (int a = 0; a < 4; a++) { g = h = 0; all[0] = all[1] = all[2] = all[3] = 0; printf(\"%d \", f##n(a)); } puts(\"\");\nint main(void) {\n" + "".join(f"RUN({i})\n" for i in range(count)) + "}\n")
truth = {}
for name in ("clang -O0", "clang -O2", "gcc -O0", "gcc -O2"):
    made = subprocess.run([*name.split(), "-w", "run.c", "-o", "run"], cwd=folder, capture_output=True, text=True)
    if made.returncode: sys.exit(made.stderr[:2000])
    truth[name] = [[int(one) for one in line.split()] for line in subprocess.run(["./run"], cwd=folder, capture_output=True, text=True).stdout.splitlines()]
clang = truth["clang -O0"]
# The first one is there again as `main`, with a constructor in front of it, and gets a 2
MAIN = f"__attribute__((constructor)) static void begins(void) {{ h = 0; }}\n// holds: gives {clang[0][2]}\nint main(void) {{ int a = 2; {bodies[0]} }}\n"
with open(f"{folder}/ask.c", "w") as file: file.write(code([f"// holds: gives {min(one)}..={max(one)}" for one in clang]) + MAIN)
bodies.append(MAIN)
for one in truth.values(): one.append([one[0][2]])
said = subprocess.run([holds, "check", f"{folder}/ask.c"], capture_output=True, text=True)
answers = {one["function"]: one["types"][0] for one in map(json.loads, said.stdout.splitlines()) if one.get("function") and one.get("types")}
seen, wrong = collections.Counter(), 0
for i in range(count + 1):
    verdict = answers.get(f"f{i}" if i < count else "main", {}).get("verdict", "silent")
    odd = [name for name, all_ in truth.items() if not all(min(clang[i]) <= one <= max(clang[i]) for one in all_[i])]
    is_wrong = verdict == "silent" or verdict == "ok" and odd
    seen[f"{'differs' if odd else 'same'}: {verdict}"] += 1
    if is_wrong and (wrong := wrong + 1) < 6: print(f"WRONG f{i} {verdict}, but {odd[:1]} gives {truth[odd[0]][i] if odd else ''}: gives {min(clang[i])}..={max(clang[i])} {bodies[i]}")
print(f"seed {seed}: {wrong} WRONG. " + ", ".join(f"{one} {many}" for one, many in sorted(seen.items())), "" if not wrong else folder)
