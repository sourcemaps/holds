"""Random C functions. The compiler runs each of them with every input and tells what's undefined, so the truth is known, and then the program gets asked.
usage: dice_c.py HOLDS [functions, 150] [seed]    Each function comes with a line that's right, and one that's wrong by the smallest bit."""
import collections, json, os, random, re, subprocess, sys, tempfile
holds, count, seed = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 150, int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6)
pick = random.Random(seed); wide = {"signed char": (-128, 127), "unsigned char": (0, 255), "short": (-2**15, 2**15 - 1), "unsigned short": (0, 2**16 - 1), "int": (-2**31, 2**31 - 1), "unsigned": (0, 2**32 - 1), "long": (-2**63, 2**63 - 1), "unsigned long": (0, 2**64 - 1)}
kinds = list(wide)
head = """#include <string.h>
#include <stdlib.h>
struct small { signed char a; unsigned short b; }; struct wide { int a; long b; unsigned char c[3]; }; struct bits { int a : 5; unsigned b : 7; int c : 20; };
union both { unsigned n; unsigned char c[4]; short s[2]; };
static int total; static const signed char table[6] = {3, -7, 100, 0, 55, -128}; static unsigned char filled[8];
static int add_up(const unsigned char *p, int n) { int s = 0; for (int i = 0; i < n; i++) s += p[i]; return s; }
static struct small swap(struct small z) { struct small y = {(signed char)z.b, (unsigned short)z.a}; return y; }
static long of_wide(struct wide x) { x.a += 1; return x.a + x.b + x.c[1]; }
static int next(int by) { static int last; last = by; total += by & 15; return last * 2; }
static void put(int *to, int what) { if (what > 9) return; *to = what; }
static int twice(int x) { return x * 2; } static int less(int x) { return x - 7; }
static int minus(int a, int b) { return a - b; }
"""
def number(): return str(pick.choice([0, 1, 2, 3, 5, 7, 8, 10, 31, 100, 127, 200, 255, 1000, 65535, -1, -2, -7, -128, 2147483647]))
def index(deep, most): return pick.choice([f"((unsigned)({value(deep)}) % {most}u)", f"(({value(deep)}) & {most - 1 if most & (most - 1) == 0 else most // 2})", f"(({value(0)}) & 7)"])
def value(deep):
    if deep <= 0 or pick.random() < .1: return pick.choice(["a", "b", "x", "a", "b", number()])
    a, b, c = value(deep - 1), value(deep - 1), value(deep - 1); how = pick.randrange(25)
    if how < 4: return f"({a} {pick.choice('+-*')} {b})"
    if how == 4: return f"({a} {pick.choice('/%')} {pick.choice([b, '(' + b + ' | 1)', '3', '7', '-1'])})"
    if how == 5: return f"({a} {pick.choice('&|^')} {b})"
    if how == 6: return f"({a} {pick.choice(['<<', '>>'])} {pick.choice(['1', '3', '(b & 7)', '(a & 31)'])})"
    if how == 7: return f"(({pick.choice(kinds)}){a})"
    if how == 8: return f"({a} {pick.choice(['<', '>', '==', '!=', '<=', '>='])} {b} ? {c} : {value(deep - 1)})"
    if how == 9: return f"({a} {pick.choice(['&&', '||'])} {b})"
    if how == 10: return pick.choice(["!", "-", "~", "+"]) + f"({a})"
    if how == 11: return f"table[{index(deep - 1, 6)}]"
    if how == 12: return f"(({pick.choice(kinds)}[]){{{a}, {b}, {number()}}})[{index(deep - 2, 3)}]"
    if how == 13: return f"swap((struct small){{(signed char){a}, (unsigned short){b}}}).{pick.choice('ab')}"
    if how == 14: return f"of_wide((struct wide){{(short){a}, {b} & 1023, {{1, (unsigned char){c}, 2}}}})"
    if how == 15: return f"((struct bits){{.a = {a} & 15, .b = {b} & 127, .c = (short){c}}}).{pick.choice('abc')}"
    if how == 16: return f"((union both){{.n = (unsigned){a}}}).{pick.choice(['c[0]', 'c[3]', 's[1]', 's[0]'])}"
    if how == 17: return f"(b & 1 ? twice : less)((short){a})"
    if how == 18: return f"({{ int s = 0; for (int i = 0; i < ({a} & {pick.choice([3, 7])}); i++) s {pick.choice(['+=', '^=', '-='])} i {pick.choice('*+')} (short){b}; s; }})"
    if how == 19: return f"({{ int r = 1; switch ({a}) {{ case 0: r = {b}; break; case 1 ... 9: r = 5; case 100: r += 2; break; default: r = (short){c}; }} r; }})"
    if how == 20: return f"({{ unsigned char p[4]; memset(p, {a} & 255, 4); p[{index(0, 4)}] = {b}; add_up(p, 4); }})"
    if how == 21: return f"({{ int y = {number()}; put(&y, (short){a}); y; }})"
    if how == 22: return f"({{ int r; __builtin_{pick.choice(['add', 'sub', 'mul'])}_overflow((int){a}, (int){b}, &r) ? 1 : r; }})"
    if how == 23: return pick.choice([f"({{ total = 0; int y = next((short){a}); y + total; }})", "next(3)", "(total & 1023)", f"minus(total & 1023, next((short){a}))", f"minus(next(3), total & {pick.choice([1023, 0])})"])
    return f"({{ struct wide w = {{(short){a}, 5, {{1, 2, 3}}}}, v = w; unsigned char *p = v.c; p[{index(0, 3)}] = 9; v.a - w.a + v.c[0] + w.c[1]; }})"
functions = []
for i in range(count):
    kind, first, second = pick.choice(kinds), pick.choice(kinds[:2]), pick.choice(kinds[:2])
    functions.append((kind, first, second, f"{{ int x = {re.sub(r'\bx\b(?! *=)', 'a', value(1))}; {pick.choice(['', '', f'if ({value(1)} > {value(1)}) x = {value(1)};', f'while (x > 9) x /= 2;'])} return {value(pick.choice([2, 3, 3]))}; }}"))
def code(line, runs=False): return head + "\n".join(f"{line(i)}{'static ' if runs else ''}{one[0]} f{i}({one[1]} a, {one[2]} b) {one[3]}" for i, one in enumerate(functions)) + "\n"
folder = tempfile.mkdtemp(prefix="dice-c-", dir=os.environ.get("HOLDS_DICE"))
def run(name, text, say):
    with open(f"{folder}/{name}", "w") as file: file.write(text)
    return subprocess.run(say, capture_output=True, text=True, cwd=folder)
tries = "".join(f"  {{ __int128 lo = 0, hi = 0; int bad = 0, any = 0, at = 0, au = 0; for (int i = 0; i < 65536; i++) {{ {one[1]} a = ({one[1]})(i & 255); {one[2]} b = ({one[2]})(i >> 8); if (sigsetjmp(back, 0)) {{ if (!bad++) at = a, au = b; continue; }} __int128 r = f{i}(a, b); if (!any || r < lo) lo = r; if (!any || r > hi) hi = r; any = 1; }} say(lo); say(hi); printf(\"%d %d %d %d\\n\", bad, any, at, au); }}\n" for i, one in enumerate(functions))
main = "#include <setjmp.h>\n#include <signal.h>\n#include <stdio.h>\n" + code(lambda i: "", True) + """static sigjmp_buf back; static void caught(int n) { siglongjmp(back, 1); }
static void say(__int128 n) { char t[50], *p = t + 49; *p = 0; int minus = n < 0; do { int d = n % 10; *--p = '0' + (d < 0 ? -d : d); n /= 10; } while (n); if (minus) *--p = '-'; printf("%s ", p); }
int main(void) { struct sigaction how = {0}; how.sa_handler = caught; how.sa_flags = SA_NODEFER; sigaction(SIGILL, &how, 0); sigaction(SIGFPE, &how, 0); sigaction(SIGSEGV, &how, 0);
""" + tries + "}\n"
done = run("run.c", main, ["clang", "-w", "-O1", "-fsanitize=undefined", "-fsanitize-trap=all", "run.c", "-o", "run"])
if done.returncode: sys.exit(done.stderr[:3000])
truth = [[int(one) for one in line.split()] for line in subprocess.run([f"{folder}/run"], capture_output=True, text=True).stdout.splitlines()]
assert len(truth) == count, (len(truth), folder)
# gcc does some things in another order. Where that makes a difference, nobody can know what comes out
done = subprocess.run(["gcc", "-w", "-O0", "-fsanitize=undefined", "-fsanitize-undefined-trap-on-error", "run.c", "-o", "gcc"], capture_output=True, text=True, cwd=folder)
if done.returncode: sys.exit(done.stderr[:3000])
gcc = [[int(one) for one in line.split()] for line in subprocess.run([f"{folder}/gcc"], capture_output=True, text=True).stdout.splitlines()]
is_open = [one[:4] != other[:4] and not one[2] for one, other in zip(truth, gcc)]
def limits(i, wrong):
    lo, hi, bad, any_, _, _ = truth[i]
    if bad or not any_: return wide[functions[i][0]]
    return (lo, hi) if not wrong else (lo + 1, hi) if lo < hi and i % 2 else (lo, hi - 1) if lo < hi else (lo + 1, hi + 1)
seen, wrong = collections.Counter(), 0
for is_wrong in (False, True):
    text = code(lambda i: "// holds: gives %d..=%d\n" % limits(i, is_wrong))
    said = run("ask.c", text, [holds, "check", f"{folder}/ask.c"])
    answers = {one["function"]: one["types"][0] for one in map(json.loads, said.stdout.splitlines()) if one.get("function") and one.get("types")}
    for i in range(count):
        one, bad = answers.get(f"f{i}"), truth[i][2]
        verdict = one["verdict"] if one else "nothing"
        should = "mistake" if bad or is_wrong else "unsure" if is_open[i] else "ok"
        seen[f"{should}: {verdict}"] += 1
        if verdict == "nothing" or verdict != "unsure" and verdict != should:
            wrong += 1
            print(f"WRONG seed {seed} f{i}: {one}, right is {should}, {truth[i]}\n  gives {limits(i, is_wrong)}\n  {functions[i][0]} f{i}({functions[i][1]} a, {functions[i][2]} b) {functions[i][3]}")
print(f"seed {seed}: {wrong} WRONG.", ", ".join(f"{key} {many}" for key, many in sorted(seen.items())), folder if wrong else "")
if not wrong: __import__("shutil").rmtree(folder)
