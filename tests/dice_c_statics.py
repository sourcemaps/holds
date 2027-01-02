"""Variables that belong to one file (`static`), and what's done with them. If all that a file does is to load one, it stays as it was, and that has to be decided:
`ok` with the right limits, and `mistake` with one that's too narrow. Each of those that isn't gets counted as LOST: no mistake, but a loss that shows up by itself.
The others get changed in one of many ways, also by a way that hardly anybody thinks of (assembler, another name, a section, another file, an `assert` that's there in
one build only), and then nobody may count on them. The truth: it runs, with random orders of all that changes something before each `f`, in both builds.
usage: dice_c_statics.py HOLDS [projects, 20] [seed]    WRONG or LOST: exit 1"""
import collections, json, os, random, re, subprocess, sys, tempfile

holds, count, seed = os.path.abspath(sys.argv[1]), int((sys.argv[2:] or [20])[0]), int((sys.argv[3:] or [random.randrange(10**6)])[0])
pick = random.Random(seed)
KINDS = {"int": (-50, 50), "unsigned": (0, 90), "short": (-50, 50), "unsigned char": (0, 90), "long": (-50, 50), "signed char": (-50, 50), "_Bool": (0, 1)}
# What `f` does with it. Nobody can get to any of these by an odd way, so each of them has to be decided
LOADS = ["(x & 7) + V", "V", "V > x ? V : x", "x * 2 - V", "V ? x : 9", "(x & 3) + (V & 7)", "-V", "V == 3 ? 100 : x", "V + V", "twice(V) + x", "(int)(unsigned char)V", "x < 3 ? V + 1 : V - 1", "V % 5 + x"]
BODIES = ["return E;", "int y = E; return y;", "if (x > 9) return 0; return E;", "int s = 0; for (int i = 0; i < 3; i++) s += V; return s + x;", "switch (V) { case 0: return x; case 1: return 2; default: return E; }", "int y = V, z = E; return y > z ? y : z;", "const int kept = V; return kept + x;"]
# These load it, too, and nothing else
HARMLESS = ["", "", "", "int look%d(void) { return V; }", "int look%d(int k) { int all[3] = {V, 2, V}; return all[k & 1]; }", "void look%d(void) { sink = V; }", "int look%d(void) { return other(V); }", "int look%d(void) { return (int)sizeof V; }"]
# `set` and a number: they change it, and `C` is what it gets. {n}: its name, {t}: its type, {i}: a number that nobody else has
CHANGES = ["void S(void) { V = C; }", "void S(void) { V++; }", "void S(void) { V += 3; }", "void S(void) { {t} *p = &V; *p = C; }", "static void put_{i}({t} *p) { *p = C; } void S(void) { put_{i}(&V); }", "void S(void) { memset(&V, 1, sizeof V); }", "void S(void) { {t} c = C; memcpy(&V, &c, sizeof c); }",
    "void S(void) { *(char *)&V = 7; }", "{t} *const list_{i}[2] = {0, &V}; void S(void) { *list_{i}[1] = C; }", "static {t} *way_{i} = &V; void S(void) { *way_{i} = C; }", "struct box_{i} { long n; {t} *to; }; struct box_{i} in_{i} = {1, &V}; void S(void) { *in_{i}.to = C; }",
    "{t} *get_{i}(void) { return &V; } void S(void) { *get_{i}() = C; }", "extern void *kept; void S(void) { kept = &V; from_other(sizeof V); }", "void S(void) { other_file(&V, sizeof V); }", "void S(void) { __atomic_store_n(&V, C, 0); }", "void S(void) { __atomic_fetch_xor(&V, 1, 5); }",
    "void S(void) { __asm__ volatile(\"movb $5, %0\" : \"=m\"(*(char *)&V)); }", "void S(void) { __asm__ volatile(\"movb $5, (%0)\" : : \"r\"(&V) : \"memory\"); }", "extern {t} also_{i} __attribute__((alias(\"{n}\"))); void S(void) { also_{i} = C; }",
    "void S(void) { unsigned long u = (unsigned long)&V; *({t} *)u = C; }", "void S(void) { sscanf(\"5\", \"%hhd\", (signed char *)&V); }", "void S(void) { union { {t} *a; char *b; } u = {&V}; *u.b = 4; }", "static inline void in_{i}({t} *p) { if (p) *p = C; } void S(void) { in_{i}(&V); }",
    "void S(void) { assert((V = C) || 1); }", "#ifdef NDEBUG\nvoid S(void) { V = C; }\n#else\nvoid S(void) {}\n#endif", "#define SET_{i}(x) x##{i} = C\nvoid S(void) { SET_{i}({b}); }", "void S(void) { for ({t} *p = &V; p < &V + 1; p++) *p = C; }"]
# These need another way to make the variable itself
ODD = [('__attribute__((section("part_{i}"))) static {t} {n} = B;', "extern char __start_part_{i}[]; void S(void) { __start_part_{i}[0] = 6; }"), ("__attribute__((used)) static {t} {n} = B;", 'void S(void) { __asm__ volatile("movb $5, \\"{n}\\"(%%rip)" : : : "memory"); }'),
    ("static {t} {n} = B; __attribute__((used)) static {t} *const at_{i} = &{n};", 'void S(void) { __asm__ volatile("mov at_{i}(%%rip), %%rax\\n\\tmovb $5, (%%rax)" : : : "rax", "memory"); }'), ("static {t} {n}[2] = {{B, B}};", "void S(void) { {n}[1] = C; }"),
    ("static struct {{ {t} a, b; }} {n} = {{B, B}};", "void S(void) { {n}.b = C; }"), ("static {t} {n} = B; __asm__(\".text\\n.globl S\\nS: movb $5, \\\"{n}\\\"(%rip)\\n\\tret\\n.data\\n\");", "void S(void);")]
PLACES = {3: "{n}[1]", 4: "{n}.b"}
HEAD = "#include <assert.h>\n#include <stdio.h>\n#include <string.h>\nextern volatile int sink; int other(int); void other_file(void *, int); void from_other(int);\nstatic int twice(int x) { return x * 2; }\n"
OTHER = "volatile int sink; void *kept; int other(int x) { return x; }\nvoid other_file(void *p, int n) { *(char *)p = 5; }\nvoid from_other(int n) { *(char *)kept = 5; }\n"

def variable(at):
    """One variable with all that belongs to it: the code, what `f` does, the names of what changes it, and whether it's sure to stay."""
    ty = pick.choice(list(KINDS))
    low, high = KINDS[ty]
    begin, name = pick.choice([0, 1, 2, 3, pick.randint(low, high)]) if high > 1 else pick.randrange(2), pick.choice([f"state_{at}", f"v{at}", f"most{at}", f"größe{at}"])
    odd = pick.randrange(len(ODD)) if not pick.randrange(12) else None
    place = PLACES.get(odd, "{n}").replace("{n}", name)
    changes = [] if odd is not None or pick.randrange(2) else [pick.choice(CHANGES) for _ in range(pick.choice([1, 1, 2]))]
    # Only one number stands at the end of its name
    if sum("{b}" in one for one in changes) > 1: changes.pop()
    def fill(text, i):
        # `x##7 = 3` makes the name out of two pieces
        ends = name.endswith(str(i))
        text = text.replace("{b}", name[:len(name) - len(str(i))] if ends else "wrong").replace("{t}", ty).replace("{n}", name).replace("{i}", str(i))
        return text.replace("S(", f"set{i}(").replace("globl S", f"globl set{i}").replace("\\nS:", f"\\nset{i}:").replace("V", place).replace("C", str(pick.randint(low, high)))
    inside = odd is None and not changes and not pick.randrange(4)
    unquoted = lambda text: text.replace('\\"', "") if name.isascii() and "globl" not in text else text
    text = "" if inside else (fill(re.sub(r"\bB\b", str(begin), ODD[odd][0]).replace("{{", "{").replace("}}", "}"), at * 100) if odd is not None else f"static {ty} {name}" + (f" = {begin}" if begin or pick.randrange(2) else "") + ";")
    sets, lines = [], [text] if text else []
    for one in changes + ([ODD[odd][1]] if odd is not None else []):
        number = at if "{b}" in one and at not in sets else at * 100 + len(sets)
        lines.append(unquoted(fill(one, number))); sets.append(number)
    if not inside: lines += [one % at if "%d" in one else one for one in [pick.choice(HARMLESS).replace("V", place)] if one]
    body = pick.choice(BODIES).replace("E", pick.choice(LOADS)).replace("V", place)
    if inside: body = f"static {ty} {name} = {begin}; {body}"
    return "\n".join(lines), body, sets, not sets

seen, wrong, lost = collections.Counter(), 0, 0
for turn in range(count):
    folder = tempfile.mkdtemp(prefix="dice-statics-", dir=os.environ.get("HOLDS_DICE"))
    write = lambda name, text: open(f"{folder}/{name}", "w").write(text)
    all_ = [variable(at) for at in range(1, 13)]
    # A text for the assembler outside of any function could name all of them, and so could one with something odd in it. Then none in that file is sure to stay
    if any('\\"' in one[0] or "\n__asm__(" in f"\n{one[0]}" or ' __asm__(".text' in one[0] for one in all_): all_ = [(*one[:3], False) for one in all_]
    has_both = pick.randrange(3) == 0
    def code(lines): return HEAD + "".join(f"{text}\n{line}int f{at}(int x /* holds: 0..=6 */) {{ {body} }}\n" for at, ((text, body, _, _), line) in enumerate(zip(all_, lines)))
    write("a.c", code([""] * len(all_))); write("b.c", OTHER)
    sets = sorted({one for _, _, some, _ in all_ for one in some})
    run = "#include <stdio.h>\n#include <unistd.h>\n#include <sys/wait.h>\n" + "".join(f"void set{one}(void); " for one in sets) + "".join(f"int f{at}(int); " for at in range(len(all_))) + "\nint main(void) {\n"
    for at, (_, _, some, _) in enumerate(all_):
        ways = [[]] + [[pick.choice(some) for _ in range(pick.randint(1, 3))] for _ in range(6 if some else 0)]
        for way in ways: run += "  if (!fork()) { " + "".join(f"set{one}(); " for one in way) + f'int lo = f{at}(0), hi = lo; for (int x = 0; x < 7; x++) {{ int r = f{at}(x); if (r < lo) lo = r; if (r > hi) hi = r; }} printf("{at} %d %d\\n", lo, hi); fflush(stdout); _exit(0); }} wait(0);\n'
    write("run.c", run + "}\n")
    truths = []
    for more in [[]] + ([["-DNDEBUG"]] if has_both else []):
        made = subprocess.run(["clang", "-w", "-O0", *more, "a.c", "b.c", "run.c", "-o", "run"], cwd=folder, capture_output=True, text=True)
        if made.returncode: sys.exit(f"seed {seed} doesn't build: {folder}\n{made.stderr[:2000]}")
        truth = {}
        for line in subprocess.run(["./run"], cwd=folder, capture_output=True, text=True, timeout=60).stdout.splitlines():
            at, low, high = map(int, line.split())
            truth[at] = (min(low, truth.get(at, (low,))[0]), max(high, truth.get(at, (0, high))[1]))
        truths.append(truth)
    os.remove(f"{folder}/run"); os.remove(f"{folder}/run.c")
    commands = [{"directory": folder, "file": one, "arguments": ["clang", *more, "-c", one]} for more in [[]] + ([["-DNDEBUG"]] if has_both else []) for one in ("a.c", "b.c")]
    json.dump(commands, open(f"{folder}/compile_commands.json", "w"))
    before = wrong + lost
    for is_wrong in (False, True):
        # The limits come from the first build. In the other one, they may well be wrong
        limits = [truths[0][at] for at in range(len(all_))]
        if is_wrong: limits = [((low + 1, high) if at % 2 else (low, high - 1)) if low < high else (low + 1, high + 1) for at, (low, high) in enumerate(limits)]
        write("a.c", code([f"// holds: gives {low}..={high}\n" for low, high in limits]))
        said = subprocess.run([holds, "check", "--json", folder], capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": folder + "/cache"})
        answers = {one["function"]: [it for it in one.get("types", []) if it["what"].startswith("gives")] for one in map(json.loads, said.stdout.splitlines()) if one.get("function")}
        for at, (text, body, some, is_sure) in enumerate(all_):
            said_here = answers.get(f"f{at}") or []
            for build, truth in enumerate(truths):
                it = said_here[min(build, len(said_here) - 1)] if said_here else {"verdict": "nothing"}
                fits = limits[at][0] <= truth[at][0] and truth[at][1] <= limits[at][1]
                verdict, right = it["verdict"], "ok" if fits else "mistake"
                seen[f"{'stays' if is_sure else 'changes'}, {right}: {verdict}"] += 1
                # `ok` for one that others may change is wrong as soon as one run says so, and nothing else can prove it. `mistake` needs a run
                if verdict not in ("ok", "mistake", "unsure") or verdict == "ok" and not fits or verdict == "mistake" and fits and is_sure:
                    wrong += 1; what = "WRONG"
                elif is_sure and verdict != right: lost += 1; what = "LOST"
                else: continue
                print(f"{what} seed {seed} {folder} f{at} in build {build}: {it}, right is {right}, {truth[at]} of {limits[at]}\n{text}\n  {body}")
    if wrong + lost == before: subprocess.run(["rm", "-r", folder])
print(f"seed {seed}: {wrong} WRONG, {lost} LOST. " + ", ".join(f"{one} {many}" for one, many in sorted(seen.items())))
sys.exit(wrong + lost > 0)
