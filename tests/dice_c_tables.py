"""Tables of functions in C, in all the ways that somebody can hold, copy and change them: `f7` calls what lies in one, and others may have put a function
there that prints. Random orders of those others run before each `f`, so whoever ever prints needs `prints`.
usage: dice_c_tables.py HOLDS [projects, 20] [seed]"""
import collections, json, os, random, subprocess, sys, tempfile
holds, count, seed = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 20, int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6)
pick = random.Random(seed)
HEAD = """#include <stdint.h>
#include <stdarg.h>
#include <string.h>
#include <stdio.h>
typedef void (*fn)(void); struct ops { long n; fn run; }; struct box { struct ops in; struct ops *to; };
void loud(void); void quiet(void); void silent(void);
static inline void put(struct ops *o) { o->run = loud; } static inline void put_twice(struct ops *o) { put(o); } static inline struct ops *same(struct ops *o) { return o; }
static inline void call(struct ops *o) { if (o->run) o->run(); } static inline void any(int n, ...) { va_list l; va_start(l, n); va_arg(l, struct ops *)->run = loud; va_end(l); }
static inline void look(const struct ops *o) { if (o->n > 90) quiet(); } static inline void raw(void *p) { ((struct ops *)p)->run = loud; }
extern struct ops *kept; extern const struct ops noisy;
"""
WAYS = ["T.run = loud;", "struct ops *p = &T; p->run = loud;", "put(&T);", "put_twice(&T);", "memcpy(&T, &noisy, sizeof T);", "T = noisy;", "((fn *)&T)[1] = loud;",
    "for (unsigned i = 0; i < sizeof T; i++) ((char *)&T)[i] = ((const char *)&noisy)[i];", "same(&T)->run = loud;", "kept = &T; kept->run = loud;", "kept = &T;", "struct box b = {{0, 0}, &T}; b.to->run = loud;",
    "uintptr_t u = (uintptr_t)&T; ((struct ops *)u)->run = loud;", "struct ops **q, *p = &T; q = &p; (*q)->run = loud;", "static struct ops other; (k ? &T : &other)->run = loud;", "any(1, &T);", "raw(&T);",
    "void (*w)(struct ops *) = k ? put : put_twice; w(&T);", "fn *f = &T.run; *f = loud;", "long *n = &T.n; *(fn *)(n + 1) = loud;", "struct ops *all[2] = {0, &T}; all[k & 1 ? 1 : 1]->run = loud;",
    "struct ops *p = &T; for (int i = 0; i < 2; i++) if (i) p->run = loud;", "memmove(&T.run, &noisy.run, sizeof(fn));", "static struct ops *mine; mine = &T; mine->run = loud;", "*&*&T.run = loud;", "T.run = k ? loud : quiet;",
    # These change nothing that counts
    "T.n = k;", "look(&T);", "if (&T == kept) quiet();", "T.run = silent;", "struct ops o = T; o.run = loud; look(&o);", "memset(&T, 0, sizeof T);", "printf(\"%d\", T.n > 5);", "int n = (int)T.n; (void)n;", "", "", "", ""]
CALLS = ["if (T.run) T.run();", "struct ops *p = &T; if (p->run) p->run();", "call(&T);", "struct ops o = T; if (o.run) o.run();", "call(same(&T));", "fn f = T.run; if (f) f();", "struct box b = {T, &T}; if (b.to->run) b.to->run();",
    "for (struct ops *p = &T; p < &T + 1; p++) call(p);", "fn f; memcpy(&f, &T.run, sizeof f); if (f) f();"]
def project(folder):
    """What `f0` and so on do, and how many `set0` there are."""
    files = [[HEAD + 'void loud(void) { (void)!write(1, "P", 1); }\nvoid quiet(void) {}\nvoid silent(void) {}\nstruct ops *kept; const struct ops noisy = {1, loud};\n'], [HEAD]]
    files[0][0] = "#include <unistd.h>\n" + files[0][0]
    texts, sets = [], 0
    for at in range(12):
        here = pick.randrange(2)
        kind, name, begin = pick.choice(["static ", "static ", "static ", "", "static const ", "const "]), f"t{at}", pick.choice(["quiet", "quiet", "silent", "loud", "0"] if not pick.randrange(3) else ["quiet"])
        shape = pick.randrange(7)
        there, more = [(name, f"{kind}struct ops {name} = {{1, {begin}}};"), (f"{name}[1]", f"{kind}struct ops {name}[3] = {{{{1, quiet}}, {{2, {begin}}}, {{3, silent}}}};"),
            (f"(*{name})", f"static struct ops in{at} = {{1, {begin}}};\n{kind.replace('const ', '')}struct ops *{'const ' if 'const' in kind else ''}{name} = &in{at};"),
            (f"(*{name}[k & 1])", f"static struct ops in{at} = {{1, {begin}}}, on{at} = {{2, quiet}};\n{kind.replace('const ', '')}struct ops *{'const ' if 'const' in kind else ''}{name}[] = {{&in{at}, &on{at}}};"),
            (f"{name}.in", f"{kind}struct box {name} = {{{{1, {begin}}}, 0}};"), (f"(*{name}.to)", f"static struct ops in{at} = {{1, {begin}}};\n{kind}struct box {name} = {{{{1, quiet}}, &in{at}}};"),
            (f"(*(&{name} + 0))", f"{kind}struct ops {name} = {{.run = {begin}}};")][shape]
        lines = files[here]
        lines.append(more)
        is_fixed = "const" in kind and shape in (0, 1, 4, 6)
        for _ in range(pick.choice([0, 0, 1, 1, 2])):
            way = pick.choice(WAYS)
            if is_fixed and ("loud" in way or "put" in way or "any" in way or "raw" in way or "mem" in way or "T = " in way or "T.n = " in way or "for" in way or "kept" in way or "silent" in way): way = "look(&T);"
            spot = there if pick.randrange(4) or shape not in (2, 3, 5) else f"in{at}"
            lines.append(f"void set{sets}(int k) {{ {way.replace('T', spot)} }}")
            sets += 1
        if shape in (2, 3, 5) and "const" not in kind and not pick.randrange(3):
            to = {2: name, 3: f"{name}[k & 1]", 5: f"{name}.to"}[shape]
            lines.append(f"static struct ops new{at} = {{1, loud}};\nvoid set{sets}(int k) {{ {to} = {'&' if pick.randrange(3) else 'k ? 0 : &'}new{at}; if (!{to}) {to} = &in{at}; }}")
            sets += 1
        for _ in range(2):
            text = pick.choice(CALLS).replace("T", there)
            if "const" in kind: text = text.replace("&" + there, "(struct ops *)&" + there)
            lines.append(f"// holds: uses nothing\nvoid f{len(texts)}(int k) {{ {text} }}")
            texts.append((more, text))
    for at, lines in enumerate(files):
        with open(f"{folder}/{'ab'[at]}.c", "w") as file: file.write("\n".join(lines) + "\n")
    orders = [[pick.randrange(sets) for _ in range(pick.randrange(1, 9))] if sets else [] for _ in range(8)] + [list(range(sets)), []]
    with open(f"{folder}/run.txt", "w") as file:
        file.write("#include <unistd.h>\n#include <sys/wait.h>\n#include <fcntl.h>\n" + "".join(f"void f{i}(int);" for i in range(len(texts))) + "".join(f"void set{i}(int);" for i in range(sets)))
        file.write("\nint main(void) { int out = dup(1);\n")
        for i in range(len(texts)):
            file.write(f"for (int o = 0; o < {2 * len(orders)}; o++) {{ if (!fork()) {{ int k = o & 1; dup2(open(\"/dev/null\", O_WRONLY), 1); switch (o / 2) {{" + "".join(f"case {at}: {''.join(f'set{one}(k);' for one in all)} break;" for at, all in enumerate(orders)) + f"}} dup2(out, 1); f{i}(k); f{i}(!k); _exit(0); }} wait(0); }} (void)!write(out, \"\\n\", 1);\n")
        file.write("}\n")
    return texts
seen, wrong = collections.Counter(), 0
for turn in range(count):
    folder = tempfile.mkdtemp(prefix="dice-tables-", dir=os.environ.get("HOLDS_DICE"))
    texts = project(folder)
    truth = [False] * len(texts)
    for how in ("-O0", "-O1 -fno-strict-aliasing"):
        made = subprocess.run(["clang", *how.split(), "-w", "a.c", "b.c", "-x", "c", "run.txt", "-o", "run"], cwd=folder, capture_output=True, text=True)
        if made.returncode: sys.exit(folder + made.stderr[:2000])
        truth = [old or "P" in line for old, line in zip(truth, subprocess.run(["./run"], cwd=folder, capture_output=True, text=True).stdout.split("\n"))]
    os.remove(f"{folder}/run")
    said = subprocess.run([holds, "check", "--json", folder], capture_output=True, text=True)
    answers = {one["function"]: one for one in map(json.loads, said.stdout.splitlines()) if one.get("function")}
    before = wrong
    for i, (table, text) in enumerate(texts):
        one = answers.get(f"f{i}")
        if not one: print(f"WRONG f{i} silent: {folder}"); wrong += 1; continue
        seen[f"{'prints' if truth[i] else 'quiet'}: {one['promise']}"] += 1
        if truth[i] and (one["promise"] == "kept" or one["open"] is None and not one["needs"]) and (wrong := wrong + 1) < 9: print(f"WRONG {folder} f{i} {one['promise']}, but it prints: {table} {text}")
    if wrong == before: subprocess.run(["rm", "-r", folder])
print(f"seed {seed}: {wrong} WRONG. " + ", ".join(f"{one} {many}" for one, many in sorted(seen.items())))
