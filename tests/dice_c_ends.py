"""Random C expressions where one part ends the program: with another compiler, the other part has been first, and has printed or called something with a
number that isn't allowed. gcc and clang both run them, each input in a process of its own.
usage: dice_c_ends.py HOLDS [functions, 150] [seed]"""
import collections, json, os, random, subprocess, sys, tempfile
holds, count, seed = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 150, int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6)
pick = random.Random(seed)
HEAD = """#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>
#include <sys/wait.h>
ABORT
struct two { int a, b; }; static int g;
static void tell(char c) { WRITE }
static int noisy(int x HOLDS) { tell('P'); if (x < 1 || x > 9) tell('L'); return x; }
static int small(int x HOLDS) { SMALL return x; }
static int quit(void) { exit(0); } static int leave(int x) { if (x > 1) return x; abort(); } static int need(int x) { if (!x) _Exit(1); return x; }
static int later(int x) { return need(x) + 1; } static int set(int x) { return g = x; }
static int minus(int a, int b) { return a - b; } static int id(int x) { return x; } static struct two make(int a, int b) { struct two t = {a, b}; return t; }
#define ADD(a, b) ((a) + (b))
#define END(x) (exit(x), 1)
#define NEED(x) ((x) ? (x) : (exit(1), 0))
"""
def number(): return pick.choice(["0", "1", "5", "9", "12", "c", "c", "c + 1", "g"])
def part(deep):
    how = pick.randrange(22 if deep > 0 else 14)
    if how < 14: return [f"noisy({number()})", f"small({number()})", f"small({number()})", f"noisy({number()})", "quit()", f"leave({number()})", f"need({number()})", f"later({number()})", "(exit(0), 1)", f"END({number()})", f"NEED({number()})", f"set({number()})", number(), f"(c ? {number()} : (abort(), 1))"][how]
    a, b = part(deep - 1), part(deep - 1)
    return [f"minus({a}, {b})", f"({a} + {b})", f"ADD({a}, {b})", f"make({a}, {b}).{pick.choice('ab')}", f"((int[]){{{a}, {b}}})[{pick.randrange(2)}]", f"id({a})", f"(c > {pick.randrange(3)} ? {a} : {b})", f"({a}, {b})"][how - 14]
bodies = [f"{{ g = 1; {pick.choice(['', '', f'int x = {part(1)}; g = x & 7; ', f'if (c == {pick.randrange(3)}) return {part(1)}; '])}return {pick.choice(['minus({}, {})', '{} + {}', 'ADD({}, {})', 'make({}, {}).a']).format(part(2), part(1))}; }}" for _ in range(count)]
def code(is_run): return HEAD.replace("WRITE", "write(1, &c, 1);" if is_run else "putchar(c);").replace("HOLDS", "" if is_run else "/* holds: 1..=9 */").replace("ABORT", "#define abort() _exit(3) // without a memory dump each time" if is_run else "").replace("SMALL", "if (x < 1 || x > 9) tell('L');" if is_run else "") + "\n".join(f"{'' if is_run else '// holds: uses exit'}\nint f{i}(int c) {one}" for i, one in enumerate(bodies)) + "\n"
folder = tempfile.mkdtemp(prefix="dice-ends-", dir=os.environ.get("HOLDS_DICE"))
with open(f"{folder}/run.c", "w") as file:
    file.write(code(True) + "#define RUN(n) for (int c = -1; c < 4; c++) { if (!fork()) { f##n(c); _exit(0); } wait(0); } write(1, \"\\n\", 1);\nint main(void) {\n" + "".join(f"RUN({i})\n" for i in range(count)) + "}\n")
truth = {}
for name in ("clang -O0", "clang -O2", "gcc -O0", "gcc -O2"):
    made = subprocess.run([*name.split(), "-w", "run.c", "-o", "run"], cwd=folder, capture_output=True, text=True)
    if made.returncode: sys.exit(made.stderr[:2000])
    truth[name] = subprocess.run(["./run"], cwd=folder, capture_output=True, text=True).stdout.splitlines()
with open(f"{folder}/ask.c", "w") as file: file.write(code(False))
said = subprocess.run([holds, "check", "--json", f"{folder}/ask.c"], capture_output=True, text=True)
answers = {one["function"]: one for one in map(json.loads, said.stdout.splitlines()) if one.get("function")}
seen, wrong = collections.Counter(), 0
for i in range(count):
    one = answers.get(f"f{i}")
    if not one: print(f"WRONG f{i} silent"); wrong += 1; continue
    prints, breaks = ([name for name, lines in truth.items() if sign in lines[i]] for sign in "PL")
    calls = [ask["verdict"] for ask in one.get("types", []) if ask["what"].startswith("calls")] if one.get("types") else []
    is_wrong = one["promise"] == "kept" and prints or breaks and calls.count("ok") == len(calls) or one["open"] is None and prints and "prints" not in one["needs"]
    seen[f"{'prints' if prints else 'quiet'}: {one['promise']}"] += 1
    if calls: seen[f"{'breaks' if breaks else 'right'}: {'ok' if calls.count('ok') == len(calls) else 'mistake' if 'mistake' in calls else 'unsure'}"] += 1
    if is_wrong and (wrong := wrong + 1) < 6: print(f"WRONG f{i} {one['promise']} {calls}, but prints with {prints}, breaks with {breaks}: {bodies[i]}")
print(f"seed {seed}: {wrong} WRONG. " + ", ".join(f"{one} {many}" for one, many in sorted(seen.items())), "" if not wrong else folder)
