"""Random C functions about memory and texts. Each runs with every input in a process of its own, with the sanitizers looking on, so the truth is known.
usage: dice_c_memory.py HOLDS [functions, 60] [seed]    Each function comes with a line that's right, and one that's wrong by the smallest bit."""
import collections, glob, json, os, random, re, subprocess, sys, tempfile
holds, count, seed = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 60, int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6)
pick = random.Random(seed)
head = """#include <ctype.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
struct item { char name[4]; int many; struct item *next; };
static int marks[4]; static char word[8] = "ab"; static int calls;
static char *copy(const char *from) { size_t n = strlen(from) + 1; char *to = malloc(n); if (!to) exit(1); memcpy(to, from, n); return to; }
static int sum(const int *p, int n) { int s = 0; while (n-- > 0) s += *p++; return s; }
static int length(const struct item *one) { int n = 0; for (; one; one = one->next) n++; return n; }
static int *place(int *p, int at) { calls++; return p + at; }
static void swap(int *a, int *b) { int c = *a; *a = *b; *b = c; }
"""
def small(): return pick.choice(["a", "b", "a & 1", "b & 3", "a & 3", "0", "1", "2", "3", "4", "a + 1", "b + 1", "r & 3", "i"])
def text(): return pick.choice(['"a"', '"ab"', '""', '"abc"', '"b1"', '"12"', '"a\\\\"', '"abcdefg"', "s", "word", "h"])
def number(): return pick.choice([small(), small(), "s[%s]" % small(), "v[%s]" % small(), "marks[%s]" % small(), "p[%s]" % small(), "h[%s]" % small(), "(int)strlen(%s)" % text(), "v[%s] * 2" % small(), "one.many", "one.name[%s]" % small(), "calls",
    "(strcmp(%s, %s) > 0)" % (text(), text()), "(strchr(%s, %s) != 0)" % (text(), pick.choice(["'a'", "'b'", "'1'", "0"])), "(memcmp(%s, %s, %s) == 0)" % (text(), text(), pick.choice("01")), "(strncmp(%s, %s, %s) == 0)" % (text(), text(), small()),
    "(isdigit((unsigned char)%s[0]) != 0)" % text(), "sum(v, %s)" % small(), "length(&one)", "(int)(p - v)", "(p == &v[(%s) & 3])" % small(), "*place(v, (%s) & 3)" % small(), "atoi(%s)" % text(), "(int)sizeof s", "toupper(s[0])"])
def step(deep):
    how = pick.randrange(24)
    if how < 3: return f"v[{small()}] = {number()};"
    if how == 3: return f"s[{small()}] = {pick.choice(['0', chr(39) + 'a' + chr(39), chr(39) + '1' + chr(39)])};"
    if how == 4: return f"strcpy(s, {text().replace('s', 'word') if pick.random() < .9 else 's'});"
    if how == 5: return f"strncpy(s, {text()}, {pick.choice(['sizeof s', small()])});"
    if how == 6: return f"strcat(s, {text()});"
    if how == 7: return f"memset(s, 0, sizeof s); snprintf(s, sizeof s, {pick.choice(['%s%%d%s' % (chr(34), chr(34)), '%s%%d-%%d%s' % (chr(34), chr(34))])}, {small()}, {small()});"
    if how == 8: return f"memset({pick.choice(['s', 'h'])}, {pick.choice(['0', '1', chr(39) + 'a' + chr(39)])}, {small()});"
    if how == 9: return f"memmove(v + {pick.choice('01')}, v + {pick.choice('01')}, ({small()}) * sizeof *v);"
    if how == 10: return f"p = v + (({small()}) & 3);"
    if how == 11: return pick.choice(["if (p < v + 4) p++;", "if (p > v) p--;"])
    if how == 12: return f"*p = {number()};"
    if how == 13: return f"{{ char *n = realloc(h, ({small()}) + 1); if (!n) exit(1); h = n; }}"
    if how == 14: return f"free(h); h = copy({text()});"
    if how == 15: return f"h[{small()}] = {pick.choice(['0', chr(39) + 'b' + chr(39)])};"
    if how == 16: return f"{{ struct item *n = calloc(1, sizeof *n); if (!n) exit(1); n->many = {small()}; n->next = one.next; one.next = n; }}"
    if how == 17: return f"one.many {pick.choice(['=', '+='])} {number()};"
    if how == 18: return f"swap(&v[{small()}], &marks[{small()}]);"
    if how == 19: return f"r += {number()};"
    if deep <= 0: return f"r += {small()};"
    if how == 20: return f"if ({number()} {pick.choice(['<', '>', '=='])} {small()}) {{ {steps(deep - 1)} }}"
    if how == 21: return f"for (int i = 0; i < ({small().replace('i', '2')}); i++) {{ {steps(deep - 1)} }}"
    if how == 22: return f"switch ({small()}) {{ case 0: {step(deep - 1)} break; case 1: {step(deep - 1)} default: {step(deep - 1)} }}"
    return f"for (char *c = {text()}; *c; c++) r += *c == 'a';"
def steps(deep): return " ".join(step(deep) for _ in range(pick.choice([1, 1, 2])))
starts = ["int v[4] = {1, 2, 3, 4};", "int v[4] = {1, 2, 3, 4};", "int v[4]; for (int j = 0; j < 4; j++) v[j] = j;", "int v[4]; v[0] = b;"]
def body(): return f"{{ int i = 0, r = 0; char s[6]{pick.choice([' = {0}', ' = ' + chr(34) + 'ab' + chr(34), ''])}; {pick.choice(starts)} int *p = v; struct item one = {{\"x\", {small()}, 0}}; char *h = copy({text().replace('h', 'word').replace('s', 'word') if pick.random() < .3 else chr(34) + 'abc' + chr(34)}); marks[0] = marks[1] = marks[2] = marks[3] = calls = 0; strcpy(word, \"ab\"); {' '.join(step(2) for _ in range(pick.choice([2, 3, 4, 5])))} r += {number()}; r += {number()}; return r; }}"
functions = [body().replace("wordi", "word") for i in range(count)]
def code(line, runs=False): return head + "\n".join(f"{line(i)}{'static ' if runs else ''}int f{i}(int a /* holds: 0..=5 */, int b /* holds: 0..=5 */) {one}" for i, one in enumerate(functions)) + "\n"
folder = tempfile.mkdtemp(prefix="dice-c-", dir=os.environ.get("HOLDS_DICE"))
def run(name, text, say):
    with open(f"{folder}/{name}", "w") as file: file.write(text)
    return subprocess.run(say, capture_output=True, text=True, cwd=folder)
main = "#include <sys/wait.h>\n#include <unistd.h>\n" + code(lambda i: "", True) + "static int (*const all[])(int, int) = {" + ", ".join(f"f{i}" for i in range(count)) + """};
int main(void) { close(2); for (int f = 0; f < (int)(sizeof all / sizeof *all); f++) for (int a = 0; a < 6; a++) for (int b = 0; b < 6; b++) {
  int to[2]; if (pipe(to)) return 1; pid_t one = fork(); if (!one) { alarm(5); int r = all[f](a, b); if (r == 77777) r++; if (write(to[1], &r, sizeof r) < 0) _exit(1); _exit(0); }
  int how, r = 0; waitpid(one, &how, 0); close(to[1]); int got = read(to[0], &r, sizeof r); close(to[0]); printf("%d %d\\n", how == 0 && got == sizeof r, r); } }
"""
all_seen = []
# clang's own runtime for `-fsanitize=memory` isn't always there, but rustc brings one along
rust = subprocess.run(["rustc", "--print", "sysroot"], capture_output=True, text=True).stdout.strip()
msan = next(iter(sorted(glob.glob(f"{rust}/lib/rustlib/x86_64-unknown-linux-gnu/lib/librustc*rt.msan.a"))))
for name, says in (("gcc", ["gcc", "-O0", "-fsanitize=address,undefined", "-fno-sanitize-recover=all"]), ("clang", ["clang", "-O0", "-fsanitize=memory", "-c"])):
    done = run(f"{name}.c", main, [*says, "-fno-builtin", "-w", f"{name}.c", "-o", name if name == "gcc" else "clang.o"])
    if name == "clang" and not done.returncode:
        done = subprocess.run(["clang", "clang.o", "-Wl,--whole-archive", msan, "-Wl,--no-whole-archive", "-Wl,--export-dynamic", "-lpthread", "-ldl", "-lm", "-lrt", "-lresolv", "-o", "clang"], capture_output=True, text=True, cwd=folder)
    if done.returncode: sys.exit(done.stderr[:3000])
    lines = subprocess.run([f"{folder}/{name}"], capture_output=True, text=True, env={**os.environ, "ASAN_OPTIONS": "detect_leaks=0:detect_stack_use_after_return=1:strict_string_checks=0"}).stdout.splitlines()
    assert len(lines) == count * 36, (name, len(lines), folder)
    all_seen.append([[int(one) for one in line.split()] for line in lines])
def result(i):
    gcc, clang = (one[i * 36:i * 36 + 36] for one in all_seen)
    bad = [at for at in range(36) if not (gcc[at][0] and clang[at][0])]
    # The compilers differ, so it can't be known
    open_ = [at for at in range(36) if at not in bad and gcc[at][1] != clang[at][1]]
    good = [one[1] for one in clang if one[0]]
    return bad, open_, min(good, default=0), max(good, default=0)
truth = [result(i) for i in range(count)]
def limits(i, wrong):
    bad, _, lo, hi = truth[i]
    if bad: return -2**31, 2**31 - 1
    return (lo, hi) if not wrong else (lo + 1, hi) if lo < hi and i % 2 else (lo, hi - 1) if lo < hi else (lo + 1, hi + 1)
seen, wrong = collections.Counter(), 0
for is_wrong in (False, True):
    said = run("ask.c", code(lambda i: "// holds: gives %d..=%d\n" % limits(i, is_wrong)), [holds, "check", f"{folder}/ask.c"])
    answers = {one["function"]: one["types"][0] for one in map(json.loads, said.stdout.splitlines()) if one.get("function") and one.get("types")}
    for i in range(count):
        one, (bad, open_, _, _) = answers.get(f"f{i}"), truth[i]
        verdict = one["verdict"] if one else "nothing"
        should = "mistake" if bad or is_wrong else "unsure" if open_ else "ok"
        seen[f"{should}: {verdict}"] += 1
        if verdict == "nothing" or verdict != "unsure" and verdict != should:
            wrong += 1
            print(f"WRONG seed {seed} f{i}: {one}, right is {should}, bad for {[divmod(at, 6) for at in bad[:5]]}, open for {[divmod(at, 6) for at in open_[:5]]}\n  gives {limits(i, is_wrong)}\n  int f{i}(int a, int b) {functions[i]}")
print(f"seed {seed}: {wrong} WRONG.", ", ".join(f"{key} {many}" for key, many in sorted(seen.items())), folder if wrong else "")
if not wrong: __import__("shutil").rmtree(folder)
