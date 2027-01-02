"""Random C loops whose branches change the same few rooms in different ways: in other widths, through other addresses, at a place that's only known as a number.
Each runs with some thousand inputs. Its line leaves out the smallest or the largest number that came out, or says what comes out without the loop, so `ok` is wrong.
For a mistake, the inputs that it names get run, and what comes out has to lie outside.
usage: dice_c_rounds.py HOLDS [functions, 100] [seed]"""
import collections, json, os, random, re, subprocess, sys, tempfile
holds, count, seed = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 100, int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6)
pick = random.Random(seed)
HEAD = """#include <string.h>
union u { unsigned char b[8]; unsigned short h[4]; unsigned w[2]; unsigned long l; }; struct s { int a, b; short c, d; };
static unsigned mix(unsigned x, int i) { return x >> (i * 7 & 31) & 3; }
static void put(int *p, int v) { *p = v; } static void swap(int *a, int *b) { int c = *a; *a = *b; *b = c; }
"""
INPUTS = "unsigned x, int n /* holds: 0..=200 */, int k /* holds: 0..=599 */"
def c(): return pick.choice("0123579")
def part(): return pick.choice([f"u.b[{pick.randrange(8)}]", f"u.b[{pick.randrange(8)}]", f"u.h[{pick.randrange(4)}]", f"u.w[{pick.randrange(2)}]"])
def field(): return pick.choice(["s.a", "s.b", "s.c", "s.d", "t.a", "t.b", "t.c"])
def look(): return pick.choice([f"({part()} & 15)", field(), "*p", "*q", "h[k]", "h[k]", "h[7]", "out", "(int)mix(x, i)"])
def change():
    return pick.choice([lambda: f"{part()} = {c()};", lambda: f"{part()} = {c()};", lambda: f"u.l = {pick.choice(['0', '0x0101010101010101', '0x0000000500000005'])};", lambda: f"memcpy(&u, &w, {pick.choice('123456788')});",
        lambda: f"memcpy(u.b + {pick.randrange(4)}, w.b + {pick.randrange(4)}, {pick.randrange(1, 5)});", lambda: f"{field()} = {c()};", lambda: f"{field()} = {c()};", lambda: "s = t;", lambda: "t = s;", lambda: f"memcpy(&s, &w, {pick.choice(['4', '6', '8'])});",
        lambda: f"p = {pick.choice(['v', 'z', 'q', '&s.a', '&s.b', '&h[7]', '&v[%s]' % c()])};", lambda: f"q = {pick.choice(['v', 'z', 'p', '&s.b', '&h[k]'])};", lambda: "if (p >= v && p < v + 250) p++;", lambda: f"*p = {c()};", lambda: f"*q = {c()};",
        lambda: f"h[k] = {c()};", lambda: f"h[k] = {c()};", lambda: f"h[(k + {c()}) % 600] = {c()};", lambda: f"h[7] = {c()};", lambda: f"put({pick.choice(['p', '&h[k]', '&s.a'])}, {c()});", lambda: "swap(&s.a, &h[k]);", lambda: "swap(p, q);",
        lambda: f"out = {look()};", lambda: f"out = {look()};", lambda: f"if (out < {c()}) out++;"])()
def step(how):
    if how == 0: return change()
    if how < 5: return f"if (mix(x, i) {pick.choice(['== 0', '> 1', '& 1'])}) {{ {change()} }} else {{ {change()} }}"
    if how == 5: return f"if ({look()} {pick.choice(['==', '<', '!='])} {c()}) {{ {change()} }}"
    if how == 6: return f"switch (mix(x, i)) {{ case 0: {change()} break; case 1: {change()} break; case 2: {change()} }}"
    return f"for (int j = 0; j < {pick.choice(['2', '3', 'mix(x, i)'])}; j++) {{ {change()} }}"
def body():
    hows = [pick.randrange(1, 5)] if pick.random() < .6 else [pick.randrange(8) for _ in range(pick.choice([1, 2, 2, 3]))]
    begin = f"union u u = {{{{0}}}}, w = {{{{1, 0, 2, 0, 1, 0, 0, 3}}}}; struct s s = {{0}}, t = {{1, 2, 3, 4}}; int v[260] = {{0}}, z[2] = {{1, 1}}, h[600]; memset(h, 0, sizeof h); int *p = v, *q = z; int out = {c()}; {pick.choice(['', '', f'h[k] = {c()};', f's.b = {c()};'])}"
    return f"{begin} for (int i = 0; i < n; i++) {{ {' '.join(map(step, hows))} }} {pick.choice(['', '', '', change()]).replace('i)', '0)')} return {look().replace('i)', '0)')};"
bodies = [body() for _ in range(count)]
folder = tempfile.mkdtemp(prefix="dice-rounds-", dir=os.environ.get("HOLDS_DICE"))
def code(lines): return HEAD + "\n".join(f"{line}\nint f{i}({INPUTS}) {{ {one} }}" for i, (line, one) in enumerate(zip(lines, bodies))) + "\n"
with open(f"{folder}/run.c", "w") as file:
    file.write("#include <stdio.h>\n#include <stdlib.h>\n" + code([""] * count) + f"static int (*const all[])(unsigned, int, int) = {{{', '.join(f'f{i}' for i in range(count))}}};" + """
int main(int many, char **say) { int f = atoi(say[1]); if (many > 2) { printf("%d\\n", all[f](strtoul(say[2], 0, 10), atoi(say[3]), atoi(say[4]))); return 0; }
  static const int ks[] = {0, 1, 7, 8, 300, 599}, ns[] = {0, 1, 2, 3, 4, 5, 9, 33, 199, 200}; int lo = 2147483647, hi = -lo - 1; unsigned r = 2463534242u;
  for (int t = 0; t < 4000; t++) { r ^= r << 13; r ^= r >> 17; r ^= r << 5; int one = all[f](t < 64 ? t : r, ns[t % 10], ks[t / 10 % 6]); if (one < lo) lo = one; if (one > hi) hi = one; } printf("%d %d %d\\n", lo, hi, all[f](0, 0, 0)); }
""")
subprocess.run(["gcc", "-O0", "-w", "-fsanitize=address,undefined", "-fno-sanitize-recover=all", "run.c", "-o", "run"], cwd=folder, check=True)
def run(*say): return subprocess.run(["./run", *map(str, say)], cwd=folder, capture_output=True, text=True, env={**os.environ, "ASAN_OPTIONS": "detect_leaks=0"})
seen, wrong, ranges = collections.Counter(), 0, []
for i in range(count):
    done = run(i)
    assert not done.returncode, (i, done.stderr[:600], bodies[i])
    ranges.append(tuple(map(int, done.stdout.split())))
for side in (0, 1, 2):
    lines = [(first, first) if side == 2 and lo < hi else (lo + 1, max(hi, lo + 1)) if side else (min(lo, hi - 1), hi - 1) for lo, hi, first in ranges]
    with open(f"{folder}/ask{side}.c", "w") as file: file.write(code([f"// holds: gives {lo}..={hi}" for lo, hi in lines]))
    said = subprocess.run([holds, "check", f"{folder}/ask{side}.c"], capture_output=True, text=True).stdout
    answers = {one["function"]: one["types"][0] for one in map(json.loads, said.splitlines()) if one.get("types") and one.get("function")}
    for i, (lo, hi) in enumerate(lines):
        one = answers.get(f"f{i}", {"verdict": "nothing"})
        seen[one["verdict"]] += 1
        is_wrong = one["verdict"] in ("ok", "nothing")
        if one["verdict"] == "mistake":
            named = dict(re.findall(r"(\w) = (-?\d+)", str(one)))
            given = run(i, *(named.get(name, 0) for name in "xnk")).stdout.strip()
            is_wrong = lo <= int(given) <= hi
        if is_wrong:
            wrong += 1
            print(f"WRONG seed {seed} f{i}, really {ranges[i]}: {lo}..={hi} is {one}\n  {bodies[i]}")
print(f"seed {seed}: {wrong} WRONG.", ", ".join(f"{key} {many}" for key, many in sorted(seen.items())), folder if wrong else "")
if not wrong: __import__("shutil").rmtree(folder)
