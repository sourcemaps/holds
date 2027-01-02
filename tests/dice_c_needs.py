"""Random C functions that call the library through all kinds of ways, and lines that say what they use. The truth comes from running all of them with
every input: a macro in front of each library call writes down that it was called.
usage: dice_c_needs.py HOLDS [functions, 100] [seed]    WRONG: `kept`, and it called something else, or `broken`, and nothing else can be reached."""
import json, os, random, re, subprocess, sys, tempfile

holds, count, seed = sys.argv[1], int((sys.argv[2:] or [100])[0]), int((sys.argv[3:] or [random.randrange(10**6)])[0])
dice = random.Random(seed)
CALLS = [("clock", "time", "time(0)"), ("clock", "clock", "clock()"), ("random", "rand", "rand()"), ("environment", "getenv", 'getenv("HOME") != 0'), ("computer", "getpid", "getpid()"),
         ("prints", "puts", 'puts("a")'), ("prints", "printf", 'printf("%d", n)'), ("user", "getuid", "getuid()"), ("terminal", "isatty", "isatty(1)"), ("files", "access", 'access("/", 0)'),
         ("waits", "usleep", "usleep(0)"), ("files", "rename", 'rename("/none/a", "/none/b")'), ("folder", "getcwd", "getcwd(room, sizeof room) != 0")]
QUIET = ["abs(n)", 'strlen("abc")', "toupper(n)", "(free(malloc(8)), 1)", 'atoi("12")', 'sprintf(room, "%d", n)', "0"]
WORDS = sorted({one[0] for one in CALLS})
HEAD = """#include <ctype.h>
#include <setjmp.h>
#include <signal.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
#ifdef TRUTH
extern int used;
""" + "".join(f"#define {name}(...) (used |= {1 << WORDS.index(word)}, ({name})(__VA_ARGS__))\n" for word, name, _ in CALLS) + """#endif
extern char room[4096];
typedef struct { int kind; int (*run)(int); } Way;
"""

def call(n="n"):
    one = dice.choice(CALLS)[2] if dice.random() < .6 else dice.choice(QUIET)
    return re.sub(r"\bn\b", n, one)

def when():
    return dice.choice(["n > {a}", "n == {a}", "n % 4 == {b}", "n < {a} && n > {a}", "(n & 6) == {b}", "n > {a} || n < {b}", "n * 2 == {a}", "n > 70", "!n", "n + {a} < {b}"]).format(a=dice.randint(0, 40), b=dice.randint(0, 3))

helpers, functions, bodies = [], [], []
def helper(is_first):
    name = f"h{len(helpers)}"
    kind = dice.randrange(6)
    text = {
        0: f"static int {name}(int n) {{ return (int)({call()}); }}",
        1: f"static int {name}(int n) {{ if ({when()}) return (int)({call()}); return n; }}",
        2: f"#define MAKE_{name}(NAME, WHAT) static int NAME(int n) {{ return (int)(WHAT) + n % 2; }}\nMAKE_{name}({name}, {call()})",
        3: f"static inline int {name}(int n) {{ switch (n % 5) {{ case 0: return 1; case 1: (void)({call()}); /* fall through */ case 2: return 2; default: return (int)({call()}); }} }}",
        4: f"static int {name}(int n, ...) {{ va_list all; va_start(all, n); int x = va_arg(all, int); va_end(all); return x > 3 ? (int)({call()}) : n; }}\n#define {name}(n) {name}(n, (n) & 7)",
        5: f"static int {name}(int n) {{ static int had; if (!had) {{ had = 1; }} return n > 200 ? (int)({call()}) : n; }}",
    }[kind if is_first or kind != 4 else 0]
    helpers.append((name, kind != 4))
    return text

def body():
    one = dice.choice(helpers)[0]
    plain = dice.choice([name for name, is_plain in helpers if is_plain])
    other = dice.choice([name for name, is_plain in helpers if is_plain])
    c, w = call(), when()
    return dice.choice([
        f"return (int)({c});",
        f"if ({w}) return (int)({c}); return n;",
        f"int x = 0; for (int i = 0; i < n % 5; i++) x ^= {one}(i); return x;",
        f"int (*f)(int) = {w} ? {plain} : {other}; return f(n);",
        f"Way way = {{n, {plain}}}; if ({w}) way.run = {other}; return way.run(way.kind);",
        f"static const Way ways[] = {{{{1, {plain}}}, {{2, {other}}}}}; return ways[n & 1].run(n);",
        f"jmp_buf back; if (setjmp(back)) return (int)({c}); if ({w}) longjmp(back, 1); return 0;",
        f"int left = n; again: if (left > 4) {{ left -= 5; goto again; }} if (left == {dice.randint(0, 6)}) (void)({c}); return left;",
        f"return {w} && {one}(n);",
        f"return ({w}) ? {one}(n) : {plain}(n + 1);",
        f"int x = ({{ int y = {one}(n); y & 1; }}); return x;",
        f"return _Generic(n, int: {plain}, default: {other})(n);",
        f"int x = n; do {{ if (x == {dice.randint(0, 9)}) {{ (void)({c}); break; }} }} while (--x > 0); return x;",
        f"return elsewhere{dice.randrange(5)}(n);",
        f"qsort(room, 4, 1, {dice.choice(['by_bytes', 'by_call'])}); return n;",
        f"unsigned x = (unsigned)n; if (x > 100u) (void)({c}); return {one}((int)x);",
        f"if (sizeof(long) == 4) return (int)({c}); return {plain}(n);",
        f"volatile int x = {w}; if (x) return (int)({c}); return 0;",
        f"int all[3] = {{ [1] = {one}(n) }}; return all[1];",
        f"(void)sizeof({c}); return n;",
    ])

top = HEAD + "int by_bytes(const void *a, const void *b);\nint by_call(const void *a, const void *b);\n" + "".join(f"int elsewhere{i}(int n);\n" for i in range(5))
code = [helper(i < 3 or dice.random() < .8) for i in range(12)]
while not any(one[1] for one in helpers): code.append(helper(False))
second = [helper(True) for _ in range(5)]
mine = helpers[-5:]
del helpers[-5:]
second += [f"int elsewhere{i}(int n) {{ {'if (' + when() + ') ' if dice.random() < .5 else ''}return {mine[i][0]}(n); {'return 0;'} }}" for i in range(5)]
second += ["char room[4096];", "int by_bytes(const void *a, const void *b) { return *(const char *)a - *(const char *)b; }", f"int by_call(const void *a, const void *b) {{ int n = 3; (void)({call()}); return 0; }}"]
bodies = [body() for _ in range(count)]

folder = tempfile.mkdtemp(prefix="needs-", dir=os.environ.get("HOLDS_DICE"))
os.makedirs(folder + "/src")
write = lambda name, text: open(f"{folder}/{name}", "w").write(text)
main = "\n#undef printf\nint used;\nint (*const all[])(int) = {" + ", ".join(f"f{i}" for i in range(count)) + "};\nint main(void) { FILE *out = fdopen(3, \"w\"); for (int i = 0; i < " + str(count) + "; i++) { used = 0; for (int n = 0; n <= 255; n++) { memset(room, 0, 9); all[i](n); } fprintf(out, \"%d\\n\", used); } return 0; }\n"
source = lambda says: top + "\n".join(code) + "\n" + "".join(f"{says(i)}int f{i}(int n /* holds: 0..=255 */) {{ {one} }}\n" for i, one in enumerate(bodies))
write("truth.c", source(lambda i: "") + main)
write("src/b.c", top + "\n".join(second) + "\n")
subprocess.run(["gcc", "-w", "-DTRUTH", "-o", folder + "/truth", folder + "/truth.c", folder + "/src/b.c"], check=True)
pipe, into = os.pipe()
runs = subprocess.Popen(["bash", "-c", f'exec 3>&{into}; exec "$0"', folder + "/truth"], pass_fds=[into], stdout=subprocess.DEVNULL, stdin=subprocess.DEVNULL)
os.close(into)
used = [int(one) for one in os.fdopen(pipe).read().split()]
assert runs.wait() == 0 and len(used) == count, "the truth didn't run"
os.remove(folder + "/truth.c"); os.remove(folder + "/truth")

says = []
for one in used:
    allowed = one
    if one and dice.random() < .6: allowed &= ~(1 << dice.choice([at for at in range(len(WORDS)) if one >> at & 1]))
    if dice.random() < .3: allowed |= 1 << dice.randrange(len(WORDS)) & ~one if allowed == one else 0
    says.append(allowed)
words = lambda bits: ", ".join(word for at, word in enumerate(WORDS) if bits >> at & 1) or "nothing"
write("src/a.c", source(lambda i: f"// holds: uses {words(says[i])}\n"))
ran = subprocess.run([holds, "check", "src/a.c", "src/b.c"], cwd=folder, capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": folder + "/cache"})
answers = {one["function"]: one for one in map(json.loads, ran.stdout.splitlines()) if one.get("function")}
wrong, seen = 0, {}
for i, one in enumerate(used):
    promise, is_right = answers.get(f"f{i}", {}).get("promise"), not one & ~says[i]
    seen[("fits: " if is_right else "does not fit: ") + str(promise)] = seen.get(("fits: " if is_right else "does not fit: ") + str(promise), 0) + 1
    if promise == ("broken" if is_right else "kept") or promise is None:
        wrong += 1
        print(f"WRONG f{i}: `uses {words(says[i])}` is {promise}, and it called {words(one)}: {bodies[i]}")
    elif os.environ.get("SHOW") == promise and is_right: print(f"{promise} f{i}: {bodies[i]}, {answers[f'f{i}'].get('why') or answers[f'f{i}']['open']}")
print(f"seed {seed}: {wrong} WRONG. " + ", ".join(f"{name} {number}" for name, number in sorted(seen.items())))
if wrong: print("  in " + folder)
else: subprocess.run(["rm", "-r", folder])
sys.exit(wrong > 0)
