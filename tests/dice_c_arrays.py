"""Random C loops over arrays, texts and lists that come in as inputs: they count, add up, search, and write into fields. Each one gets run with a few hundred
random arrays (gcc -O0 with sanitizers for what's undefined, and clang -O2), and an `ok` whose line doesn't fit what came out is wrong.
usage: dice_c_arrays.py HOLDS [functions, 100] [seed]"""
import collections, json, os, random, re, subprocess, sys, tempfile
holds, count, seed = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 100, int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6)
pick = random.Random(seed)
HEAD = """struct s { int a, b; unsigned char c; }; struct list { int v; struct list *next; };
static int g; static int is_odd(int x) { return x & 1; } static void put(int *p, int x) { *p = x; } static int get(const struct s *p) { return p->a; }
static int cut(int x, int most) { return x < 0 ? 0 : x > most ? most : x; }
"""
KINDS = {  # what comes in, how to go through it, a value there, something to write there
    "struct": ("struct s *s, int n /* holds: 0..=299 */", ["for (int i = 0; i < n; i++) {", "for (int i = n - 1; i >= 0; i--) {", "for (int i = 0; i < n; i += 2) {", "for (struct s *p = s; p < s + n; p++) {", "int i = 0; while (i < n) {"],
               ["IT.a", "IT.b", "IT.c", "get(&IT)", "is_odd(IT.b)"], ["IT.a = V;", "IT.b = V;", "IT.c = V;", "IT.b += 1;", "put(&IT.b, V);", "IT = s[0];", "s[out & 1 && n > 1].b = V;"]),
    "ints": ("int *s, int n /* holds: 0..=299 */", ["for (int i = 0; i < n; i++) {", "for (int i = n - 1; i >= 0; i--) {", "for (int *p = s; p < s + n; p++) {", "int i = 0; while (i < n) {", "for (int i = 1; i < n; i++) {"],
             ["IT", "is_odd(IT)", "(IT & 15)"], ["IT = V;", "IT = 0;", "put(&IT, V);", "s[0] = V;", "if (IT < 1000) IT++;"]),
    "text": ("char *s, int n /* holds: 0..=299 */", ["for (int i = 0; s[i]; i++) {", "for (char *p = s; *p; p++) {"], ["IT", "(IT == 'a')", "(IT - '0')"], ["if (IT == 'b') IT = 'a';", "IT |= 1;", "s[0] = 'z';"]),
    "list": ("struct list *s, int n /* holds: 0..=299 */", ["for (struct list *p = s; p; p = p->next) {"], ["p->v", "is_odd(p->v)", "(p->next != 0)"], ["p->v = V;", "s->v = V;", "if (p->next) p->next->v = V;"]),
}
def body(kind):
    inputs, loops, looks, writes = KINDS[kind]
    loop = pick.choice(loops)
    it = "(*p)" if "*p" in loop and kind != "list" else "s[i]"
    small = lambda: pick.choice(["0", "1", "2", "5", "7"])
    look = lambda: pick.choice(looks)
    def add(): return pick.choice(["out++;", "out++;", f"out = cut(out + {small()}, 50);", f"out = {small()};", "last = out; out++;", f"out += {look()} & 3;", f"if (out < 9) out++;", "g++;", f"last = {look()} & 7;"])
    def write(): return pick.choice(writes).replace("V", pick.choice([small(), "out & 3", "n"]))
    def when(): return pick.choice([f"{look()} == {small()}", f"{look()} > {small()}", look(), f"{look()} & 1", f"{look()} != {look()}", "out < 3", f"{look()} < last"])
    def one(): return pick.choice([add, add, write])()
    def step(deep=1):
        how = pick.randrange(9)
        if how < 3 or not deep: return one()
        if how < 6: return f"if ({when()}) {{ {one()} }} else {{ {one()} }}"
        if how == 6: return f"if ({when()}) {{ {step(0)} {pick.choice(['break;', '', 'if (last) break;'])} }}"
        if how == 7: return f"for (int j = 0; j < {pick.choice(['2', '3', 'out & 3'])}; j++) {{ {one()} }}"
        return f"if ({when()}) {{ {one()} {one()} }}"
    end = " i++; }" if loop.startswith("int i") else " }"
    text = f"int out = {pick.choice(['0', '0', '1'])}, last = 0; {loop} " + " ".join(step() for _ in range(pick.randrange(1, 4))) + end
    text += pick.choice(["", "", f" if (out > {small()}) out = last;"]) + " return " + pick.choice(["out", "out", "out + last", "out > 3", "last", "out & 31", "out * 2"]) + ";"
    return inputs, text.replace("IT", it)
RUN = """static unsigned long r = 88172645463325252ul; static unsigned dice(void) { r ^= r << 13; r ^= r >> 7; r ^= r << 17; return r >> 20; }
static int some(int how) { return how == 0 ? (int)(dice() % 3) : how == 1 ? (int)(dice() % 100) - 20 : how == 2 ? 1 : (int)(dice() % 2000000000) - 1000000000; }
static struct s ss[300]; static int is[300]; static char ts[301]; static struct list ls[300];
static int size(int t) { return t < 12 ? t / 4 : t < 40 ? 1 + dice() % 12 : 1 + dice() % 299; }
#define GO(n, CALL) lo = 2147483647; hi = -lo - 1; for (int t = 0; t < 300; t++) { int n_ = size(t), how = t % 4; g = 0; for (int i = 0; i < 300; i++) { ss[i] = (struct s){some(how), some(how), some(how)}; is[i] = some(how); \\
  ts[i] = i < n_ ? 97 + dice() % (1 + how * 8) : 0; ls[i].v = some(how); ls[i].next = i + 1 < n_ ? &ls[i + 1] : 0; } int x = CALL; if (x < lo) lo = x; if (x > hi) hi = x; } printf("%d %d\\n", lo, hi); fflush(stdout);
"""
CALLS = {"struct": "f{}(ss, n_)", "ints": "f{}(is, n_)", "text": "f{}(ts, n_)", "list": "f{}(n_ ? ls : 0, n_)"}
kinds = [pick.choice(["struct", "struct", "ints", "text", "list"]) for _ in range(count)]
bodies = [body(one) for one in kinds]
def code(lines): return HEAD + "\n".join(f"{lines[i]}\nint f{i}({one[0]}) {{ {one[1]} }}" for i, one in enumerate(bodies)) + "\n"
folder = tempfile.mkdtemp(prefix="dice-arrays-", dir=os.environ.get("HOLDS_DICE"))
with open(f"{folder}/run.c", "w") as file:
    file.write("#include <stdio.h>\n#include <stdlib.h>\n" + code([""] * count) + RUN + "int main(int many, char **all) { int lo, hi; switch (atoi(all[1])) {\n" + "".join(f"case {i}: GO({i}, {CALLS[kinds[i]].format(i)}) break;\n" for i in range(count)) + "} }\n")
def runs(words):
    subprocess.run([*words, "-w", "run.c", "-o", "run"], cwd=folder, check=True)
    said = [subprocess.run(["timeout", "3", "./run", str(i)], cwd=folder, capture_output=True, text=True) for i in range(count)]
    return [None if one.returncode else tuple(map(int, one.stdout.split())) for one in said]
checked, fast = runs("gcc -O0 -g -fsanitize=address,undefined -fno-sanitize-recover=all".split()), runs(["clang", "-O2"])
claims = []
for one in checked:
    lo, hi = one or (0, 1)
    claims.append(pick.choice([(lo, hi), (lo, hi), (min(0, lo), 2**31 - 1), (0, 1), (0, 100), (lo, max(lo, hi - 1))]))
with open(f"{folder}/ask.c", "w") as file: file.write(code([f"// holds: gives {a}..={b}" for a, b in claims]))
said = subprocess.run([holds, "check", f"{folder}/ask.c"], capture_output=True, text=True)
answers = {one["function"]: one["types"][0] for one in map(json.loads, said.stdout.splitlines()) if one.get("function") and one.get("types")}
seen, wrong = collections.Counter(), 0
for i in range(count):
    verdict = answers.get(f"f{i}", {}).get("verdict", "silent")
    fits = all(one and claims[i][0] <= one[0] and one[1] <= claims[i][1] for one in (checked[i], fast[i]))
    seen[f"{'fits' if fits else 'undefined' if not checked[i] else 'does not fit'}: {verdict}"] += 1
    if os.environ.get("SHOW") == verdict and fits: print(f"{verdict} f{i} {answers[f'f{i}']}: {bodies[i][1]}, and it gave {checked[i]}")
    if (verdict == "silent" or verdict == "ok" and not fits) and (wrong := wrong + 1) < 6:
        print(f"WRONG f{i} {verdict}: gives {claims[i][0]}..={claims[i][1]}, and it gave {checked[i]} {fast[i]}: {bodies[i][0]} {{ {bodies[i][1]} }}")
print(f"seed {seed}: {wrong} WRONG. " + ", ".join(f"{one} {many}" for one, many in sorted(seen.items())), "" if not wrong else folder)
