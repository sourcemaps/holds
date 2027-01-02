"""Random C functions with all kinds of statements, types and helpers, in two files. The truth comes from running all of them with every input, with
gcc and clang, and gcc's sanitizers say where something is undefined.
usage: dice_c_flow.py HOLDS [functions, 100] [seed]    Half of the lines are right, and half are too narrow by one. WRONG: `ok` where something else
comes out or something is undefined, or `mistake` at a line that's right."""
import json, os, random, subprocess, sys, tempfile

holds, count, seed = sys.argv[1], int((sys.argv[2:] or [100])[0]), int((sys.argv[3:] or [random.randrange(10**6)])[0])
dice = random.Random(seed)
TOP = """#include <stdarg.h>
#include <stdint.h>
#include <string.h>
#define LIMIT(x, most) do { if ((x) > (most)) (x) = (most); } while (0)
#define EACH(i, n) for (int i = 0; i < (n); i++)
#define SWAP(a, b) do { __typeof__(a) old_ = (a); (a) = (b); (b) = old_; } while (0)
typedef enum { RED, GREEN = 5, BLUE } Color;
typedef struct { signed char low; unsigned short wide; int whole; } Box;
typedef struct { unsigned a : 3; int b : 4; unsigned long c : 40; _Bool d : 1; } Bits;
typedef union { uint32_t all; unsigned char each[4]; uint16_t half[2]; int8_t small; } Mix;
typedef struct { Box box; int many; int list[4]; } Big;
extern int shared; extern const int table[8]; extern unsigned char bytes[8];
int far_away(int x); Box make_box(int x, int y); void change(int *p, int by); int pick(int (*f)(int), int x); int first_of(int many, ...);
static inline int clip(int x) { return x < -100 ? -100 : x > 100 ? 100 : x; }
"""
SECOND = """int shared = 3; const int table[8] = {4, -1, 7, 0, 12, 3, 9, 100}; unsigned char bytes[8] = {1, 2, 200, 4, 0, 255, 7, 8};
static int clip2(int x) { return x & 15; }
int far_away(int x) { return A; }
Box make_box(int x, int y) { Box b = {x, y, x - y}; return b; }
void change(int *p, int by) { if (by B) *p = clip(*p + by); else *p C; }
int pick(int (*f)(int), int x) { return x D ? f(x) : -1; }
int first_of(int many, ...) { va_list all; va_start(all, many); int x = 0; EACH(i, many) { int one = va_arg(all, int); if (one > x) x = one; } va_end(all); return x; }
"""
small = lambda: str(dice.randint(0, 9))
def value(deep=0):
    if deep > 2 or dice.random() < .3: return dice.choice(["n", "m", "x", "y", "u", small(), small(), "c", "(int)l"])
    a, b = (lambda: value(deep + 1)), (lambda: value(deep + 1))
    return dice.choice([
        lambda: f"clip({a()}) + clip({b()})", lambda: f"(clip({a()}) - {small()})", lambda: f"(clip({a()}) * {small()})", lambda: f"({a()} & {dice.choice([1, 3, 7, 15, 255])})", lambda: f"({a()} ^ {small()})",
        lambda: f"({a()} / {dice.randint(1, 9)})", lambda: f"({a()} % {dice.randint(2, 9)})", lambda: f"({when(deep + 1)} ? {a()} : {b()})", lambda: f"table[{a()} & 7]", lambda: f"bytes[{a()} & 7]",
        lambda: f"(unsigned char)({a()})", lambda: f"(signed char)({a()})", lambda: f"(short)({a()})", lambda: f"far_away({a()})", lambda: f"make_box({a()}, {b()}).{dice.choice(['low', 'wide'])}",
        lambda: f"(int)((Mix){{ .all = {a()} }}).{dice.choice(['each[0]', 'each[3]', 'half[1]', 'small'])}", lambda: f"(clip({a()}) {dice.choice(['>> 1', '>> 3', '<< 2'])})", lambda: f"({when(deep + 1)})", lambda: f"~clip({a()})",
        lambda: f"pick({dice.choice(['clip', 'far_away', 'twice'])}, {a()})", lambda: f"_Generic({dice.choice(['l', 'c', 'x'])}, long: 1, int: 2, default: {small()})", lambda: f"first_of(3, {a()}, {small()}, {b()})", lambda: f"(int)sizeof({dice.choice(['Box', 'Bits', 'l', 'c + c', 'Big'])})",
        lambda: f"((unsigned)({a()}) >> {dice.randint(20, 31)})", lambda: f"(int)((unsigned)({a()}) % {dice.randint(3, 99)}u)", lambda: f"(int)strlen(\"{'a' * dice.randint(0, 5)}\")", lambda: f"({{ int z = {a()}; z & 31; }})"])()
def when(deep=0):
    a, b = (lambda: value(deep + 1)), (lambda: value(deep + 1))
    return dice.choice([lambda: f"{a()} > {b()}", lambda: f"{a()} == {small()}", lambda: f"{a()} != {b()}", lambda: f"{a()} < {small()}", lambda: f"!({a()})", lambda: f"({a()} & 3) == 2",
        lambda: f"{a()} > {small()} && {b()} < {small()}", lambda: f"{a()} || {b()} > 5", lambda: f"(unsigned)({a()}) > (unsigned)({b()})", lambda: f"c > 'c'"])()
def step(deep=0):
    v, w, s = value, when, (lambda: step(deep + 1))
    plain = [lambda: f"x = {v()};", lambda: f"y = {v()};", lambda: f"u = {v()};", lambda: f"c = {v()};", lambda: f"l = {v()};", lambda: f"x = clip(x) + {small()};", lambda: f"y {dice.choice(['^=', '|=', '&='])} {small()};",
        lambda: f"change(&{dice.choice(['x', 'y'])}, {v()});", lambda: "SWAP(x, y);", lambda: f"LIMIT({dice.choice(['x', 'y', 'u'])}, {small()});", lambda: f"{{ Bits b = {{0}}; b.{dice.choice('abcd')} = {v()}; x = (int)b.{dice.choice('abcd')}; }}",
        lambda: f"{{ Big b = {{ .many = {v()}, .list = {{ 1, {v()} }} }}; Big *p = &b; Big other = *p; p->list[{v()} & 3] = 7; y = other.list[1] + p->list[{dice.randint(0, 3)}] % 50; }}".replace("other.list[1] +", "clip(other.list[1]) +"),
        lambda: f"{{ int list[5]; memset(list, {dice.choice([0, 0, 255])}, sizeof list); list[{v()} & 3] = {v()}; EACH(i, 5) x = clip(x + clip(list[i])); }}", lambda: f"{{ shared = {v()}; y = clip(shared); shared = 3; }}",
        lambda: f"{{ static int kept; kept = {v()}; x = kept; }}", lambda: f"{{ const char *t = {w()} ? \"abc\" : \"xy\"; c = t[{v()} & 1]; }}", lambda: f"{{ Color k = {w()} ? RED : {w()} ? GREEN : BLUE; y = k; }}", lambda: f"x = (y = {small()}, y + 1);", lambda: "x = clip(x), x++;", lambda: "u--;"]
    if deep > 2: return dice.choice(plain)()
    return dice.choice(plain * 1 + [lambda: f"if ({w()}) {{ {s()} }}", lambda: f"if ({w()}) {{ {s()} }} else {{ {s()} }}", lambda: f"if ({w()}) return {v()};",
        lambda: f"switch ({v()} & 3) {{ case 0: {s()} {dice.choice(['break;', '/* fall through */'])} case 1: {s()} break; {dice.choice(['default:', 'case 3:'])} {s()} }}",
        lambda: f"EACH(i, {dice.choice(['3', '4', 'n & 3', 'm'])}) {{ {s()} {dice.choice(['', 'if (x > 9) break;', 'if (i == 1) continue;'])} y ^= i; }}", lambda: f"{{ int k = {v()} & 7; while (k-- > 0) {{ {s()} }} }}", lambda: f"{{ int k = 0; do {{ {s()} }} while (++k < {small()}); }}",
        lambda: f"{{ int k = 0; again{(at := dice.randrange(10**9))}: if (k++ < 2 && ({w()})) {{ {s()} goto again{at}; }} }}", lambda: f"if ({w()}) goto end;"])()
bodies = [" ".join(step() for _ in range(dice.randint(2, 6))) for _ in range(count)]
inner = lambda text: text.replace("far_away(", "clip2(")
helper = SECOND
for sign, new in {"A": dice.choice(["x > 50 ? 50 : x & 63", "clip(x) + clip2(x)", "table[x & 7]", "x % 10"]), "B": dice.choice(["> 3", "< 0", "& 1"]), "C": dice.choice(["= by", "= 1", "&= 7"]), "D": dice.choice(["> 0", "!= 4", "& 2"])}.items():
    helper = helper.replace(f" {sign};", f" {new};").replace(f"by {sign})", f"by {new})").replace(f"x {sign} ?", f"(x {new}) ?").replace(f"*p {sign};", f"*p {new};")
folder = tempfile.mkdtemp(prefix="flow-", dir=os.environ.get("HOLDS_DICE"))
def write(name, text): open(f"{folder}/{name}", "w").write(text)
def source(lines): return TOP + "static int twice(int x) { return clip(x) * 2; }\n" + "".join(f"{lines(i)}int f{i}(int n /* holds: 0..=63 */, int m /* holds: 0..=3 */) {{ int x = n, y = m; unsigned u = 7; char c = 'a'; long l = -2; {one} goto end; end: return {'clip(x + 0) + clip(y)' if i % 3 else 'x'}; }}\n" for i, one in enumerate(bodies))
write("b.c", TOP + helper)
write("Makefile", "all: a.c b.c\n\tcc -o all a.c b.c\n")
NOTE = "static int bad; " + " ".join(f"void __ubsan_on_report(void) {{ bad = 1; }}" for _ in range(1))
write("truth.c", source(lambda i: "") + "#include <stdio.h>\n" + NOTE + "\nint (*const all[])(int, int) = {" + ", ".join(f"f{i}" for i in range(count)) + "};\nint main(void) { for (int i = 0; i < " + str(count) + "; i++) { int low = 0x7fffffff, high = -low - 1; bad = 0; for (int n = 0; n < 64; n++) for (int m = 0; m < 4; m++) { int is = all[i](n, m); if (is < low) low = is; if (is > high) high = is; } printf(\"%d %d %d\\n\", low, high, bad); } return 0; }\n")
found = []
for words in (["gcc", "-O0", "-fsanitize=undefined,float-cast-overflow"], ["gcc", "-O2"], ["clang", "-O0"], ["clang", "-O2"]):
    subprocess.run([*words, "-w", "-o", f"{folder}/truth", f"{folder}/truth.c", f"{folder}/b.c"], check=True)
    ran = subprocess.run([f"{folder}/truth"], capture_output=True, text=True, timeout=100)
    found.append([tuple(map(int, one.split())) for one in ran.stdout.splitlines()])
    assert len(found[-1]) == count, words
os.remove(folder + "/truth.c"); os.remove(folder + "/truth")
right, says = [], []
for each in zip(*found):
    low, high, is_bad = min(one[0] for one in each), max(one[1] for one in each), each[0][2]
    is_right = dice.random() < .5
    if not is_right: low, high = (low + 1, high) if low < high and dice.random() < .5 else (low, high - 1) if low < high else (low + 1, high + 1)
    right.append("undefined" if is_bad else "fits" if is_right else "does not fit"); says.append((low, high))
write("a.c", source(lambda i: f"// holds: gives {says[i][0]}..={says[i][1]}\n"))
ran = subprocess.run([holds, "check", "a.c", "b.c"], cwd=folder, capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": folder + "/cache"})
answers = {one["function"]: one for one in map(json.loads, ran.stdout.splitlines()) if one.get("function")}
wrong, seen = 0, {}
for i, one in enumerate(right):
    line = next((each for each in answers.get(f"f{i}", {}).get("types", []) if each["what"].startswith("gives")), {})
    verdict = line.get("verdict")
    seen[f"{one}: {verdict}"] = seen.get(f"{one}: {verdict}", 0) + 1
    if verdict is None or verdict == "ok" and one != "fits" or verdict == "mistake" and one == "fits":
        wrong += 1
        print(f"WRONG f{i}: {line} is {one}: {[each[i] for each in found]} {bodies[i]}")
    elif os.environ.get("SHOW") == verdict and one == "fits": print(f"{verdict} f{i}: {line.get('why')}: {bodies[i]}")
print(f"seed {seed}: {wrong} WRONG. " + ", ".join(f"{name} {number}" for name, number in sorted(seen.items())))
if wrong or ran.returncode not in (0, 1, 2): print("  in " + folder, ran.stdout[-300:] if ran.returncode not in (0, 1, 2) else "")
else: subprocess.run(["rm", "-r", folder])
sys.exit(wrong > 0)
