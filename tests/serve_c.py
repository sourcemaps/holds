"""Does `serve` still know the truth about a C project after many changes? After each random one, everything that it has said so far has to be what a new process
with nothing saved says, and `check` with its old cache has to say the same.   usage: serve_c.py HOLDS [steps, 40] [seed]
With FLAT=1, all files lie in one folder without `src` and `include`."""
import json, os, random, re, shutil, subprocess, sys, tempfile
holds, steps = os.path.abspath(sys.argv[1]), int(sys.argv[2]) if len(sys.argv) > 2 else 40
seed = int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6); pick = random.Random(seed)
COMMON = """#ifndef COMMON_H
#define COMMON_H
#include "sizes.h"
struct one { int many; char name[NAME]; };
int days(int month /* holds: 1..=12 */);
int logs(int x);
// holds: gives 0..=9
static inline int digit(int x) { return x < 0 || x > 9 ? 0 : x; }
#endif
"""
FIRST = {"include/common.h": COMMON, "include/sizes.h": "#define NAME 8\n#define MOST 12\n",
    "src/a.c": '#include "common.h"\n// holds: gives 1..=31\nint days(int month /* holds: 1..=12 */) { return month == 2 ? 28 : 31; }\n// holds: uses nothing\nint now(int x) { return days(x % MOST + 1); }\nstatic int help(int x) { return x; }\nint first(int x) { return help(x); }\n',
    "src/b.c": '#include <stdio.h>\n#include "common.h"\nint logs(int x) { printf("%d", x); return x; }\nstatic int help(int x) { return logs(x); }\n// holds: uses nothing\nint second(int x) { return help(x); }\n',
    "src/c.c": '#include "common.h"\n#include "more.h"\n#include <assert.h>\n// holds: gives 0..=9\nint third(int x) { assert(x >= 0 && x < 10); return x; }\n// holds: gives 8..=8\nint size(void) { struct one x; return sizeof x.name; }\n// holds: uses nothing\nint fourth(int x) { return MORE(x); }\n',
    "src/more.h": "#define MORE(x) digit(x)\n"}
def short(name): return re.sub(r"\b(src|include)/", "", name) if os.environ.get("FLAT") else name
FIRST = {short(name): text for name, text in FIRST.items()}
def change(folder, step):
    files = sorted(os.path.relpath(os.path.join(at, one), folder) for at, _, all_ in os.walk(folder) for one in all_)
    def say(name, text): name, text = short(name), text if name.endswith(".c") else short(text); os.makedirs(os.path.dirname(f"{folder}/{name}"), exist_ok=True); open(f"{folder}/{name}", "w").write(text); return [name]
    def read(name): name = short(name); return open(f"{folder}/{name}").read() if os.path.exists(f"{folder}/{name}") else ""
    def more(text): name = pick.choice(files); return say(name, read(name) + text.replace("NEW", f"new{step}") + "\n")
    def swap(name, *all_): text = read(name); has = next((one for one in all_ if one in text), None); return say(name, text.replace(has, pick.choice(all_))) if has else []
    def without(): name = pick.choice(files); lines = read(name).split("\n"); del lines[pick.randrange(len(lines))]; return say(name, "\n".join(lines))
    def back(): name = pick.choice(list(FIRST)); return say(name, FIRST[name])
    def gone(): name = pick.choice(files); os.remove(f"{folder}/{name}"); return [name]
    def both(): return change(folder, step) + change(folder, step + 1000)
    def all_back():
        for one in files: os.remove(f"{folder}/{one}")
        return sorted({*files, *(name for one in FIRST for name in say(one, FIRST[one]))})
    return pick.choice([lambda: swap("include/sizes.h", "NAME 8", "NAME 9"), lambda: swap("include/sizes.h", "MOST 12", "MOST 13"), lambda: swap("src/more.h", "digit(x)", "logs(x)", "digit(x) + 1", "nothing(x)"),
        lambda: more("static int NEW(void) { return 1; }"), lambda: more("// holds: uses nothing\nint NEW(int x) { return logs(x); }"), lambda: more("static int help(int x) { return 3; }"), lambda: more("// holds: gives 1..=9\nstatic int NEW(int x) { return days(x); }"),
        lambda: more("#ifdef NDEBUG\nstatic int NEW(void) { return 1; }\n#endif"), lambda: say(f"src/{pick.choice('de')}.c", '#include "common.h"\n#include "late.h"\nint lately(int x) { return days(x) + LATE; }\n'), lambda: say(f"{pick.choice(['src', 'include'])}/late.h", f"#define LATE {step}\n"),
        lambda: say("compile_commands.json", json.dumps([{"directory": ".", "file": one, "arguments": ["cc", "-Iinclude", *pick.choice([[], ["-DNDEBUG"], ["-Isrc"], ["-funsigned-char"]]), "-c", one]} for one in ("src/a.c", "src/b.c", "src/c.c") if pick.random() < .8])),
        lambda: say("include/more.h", "#define MORE(x) x\n"), lambda: say("tests/t.c", "// holds: gives 0..=1\nint t(int x) { return x; }\n"),
        lambda: say("tests/t.c", "int t(int x) { return x; }\n"), lambda: say("include/lonely.h", "// holds: gives 0..=1\nstatic inline int lonely(int x) { return x; }\n"),
        # What the build files say, also with alternatives, and what other files can have under the same name
        lambda: say("Makefile", "CFLAGS = -Iinclude" + pick.choice(["", " -DFAST", " -DLEVEL=2", " -DNDEBUG", "\nifdef SLOW\nCFLAGS += -DLEVEL=3\nelse\nCFLAGS += -DLEVEL=1\nendif"]) + "\nall:\n\tcc $(CFLAGS) -c src/a.c\n"),
        lambda: say("CMakeLists.txt", "include_directories(include)\n" + pick.choice(["", "add_compile_definitions(FAST)\n", "if(SLOW)\nadd_compile_definitions(LEVEL=3)\nelse()\nadd_compile_definitions(LEVEL=1)\nendif()\n"])),
        lambda: say("build/compile_commands.json", json.dumps([{"directory": "..", "file": one, "arguments": ["cc", "-Iinclude", *pick.choice([[], ["-DFAST"], ["-DLEVEL=4"]]), "-c", one]} for one in ("src/a.c", "src/b.c", "src/c.c")])),
        lambda: more("#ifdef FAST\nint fast(void) { return 1; }\n#else\nint fast(void) { return 2; }\n#endif\n// holds: gives 1..=1\nint NEW(void) { return fast(); }"),
        lambda: more("#ifndef LEVEL\n#define LEVEL 0\n#endif\n// holds: gives 0..=2\nint NEW(void) { return LEVEL; }"),
        lambda: more("// holds: gives 0..=1\nint NEW(void) { return LEVEL; }"),
        lambda: say("include/late.h", f"#define LATE {pick.randrange(3)}\ninline int shared(void) {{ return LEVEL; }}\n"), lambda: more('#include "late.h"\n// holds: gives 1..=1\nint NEW(void) { return shared(); }'),
        lambda: more("int abs(int);\n// holds: gives 3..=3\nint NEW(int x) { return abs(x ? 3 : -3); }"), lambda: more('static int NEW(int x) { return 7; }\nint labs(int) __attribute__((alias("NEW")));'),
        lambda: more("int labs(int);\n// holds: gives 7..=7\nint NEW(int x) { return labs(x); }"), lambda: more("__attribute__((weak)) int labs(int x) { return 7; }"),
        lambda: more('#include <stdio.h>\n__attribute__((constructor)) static void NEW(void) { puts("x"); }'), lambda: more("// holds: uses nothing\nint main(void) { return 0; }"),
        lambda: more(f"#if{pick.choice([' FAST', ' 0', 'def LEVEL', 'ndef NDEBUG'])}\n// holds: gives 1..=1\n#else\n// holds: gives 0..=0\n#endif\nint NEW(void) {{ return 1; }}"),
        # What one file hands to the library changes what another one's calls do
        lambda: more("#include <signal.h>\nstatic void on_NEW(int x) { logs(x); }\nvoid NEW(void) { signal(SIGUSR1, on_NEW); }"), lambda: more("#include <signal.h>\n// holds: uses programs\nint NEW(void) { return kill(1, SIGUSR1); }"),
        lambda: more("#include <stdlib.h>\nstatic void end_NEW(void) { }\nint NEW(void) { return atexit(end_NEW); }"), lambda: more("#include <stdlib.h>\n// holds: uses exit\nvoid NEW(void) { exit(1); }"),
        lambda: more("#include <string.h>\n// holds: uses nothing\nchar *NEW(void) { return strdup(\"a\"); }"), lambda: more("#include <stdlib.h>\nvoid free(void *p) { logs(1); }"),
        # Who starts threads anywhere, who has something that's `weak` for others, and whose files have names of the library
        lambda: more("#include <pthread.h>\nstatic void *run_NEW(void *x) { logs(1); return x; }\nvoid NEW(void) { pthread_t t; pthread_create(&t, 0, run_NEW, 0); }"),
        lambda: more("#include <unistd.h>\nstatic int n_NEW;\nvoid set_NEW(int x) { n_NEW = x; }\n// holds: gives 1..=1\nint NEW(void) { n_NEW = 1; access(\"x\", 0); return n_NEW; }"),
        lambda: more("extern int maybe(void) __attribute__((weak));\n// holds: gives 1..=1\nint NEW(void) { return maybe != 0; }"), lambda: more("int maybe(void) { return 1; }"),
        lambda: more("#include <unistd.h>\n// holds: uses prints\nint NEW(int n, char **v) { return getopt(n, v, \"a\"); }"), lambda: more("int opterr = 0;"), lambda: more("static int opterr;\nint NEW(void) { return opterr++; }"),
        lambda: say("src/own.c", pick.choice(["void *malloc(unsigned long n) { return 0; }\n", "#include <stdio.h>\nint sscanf(const char *a, const char *b, ...) { puts(a); return 3; }\n", "int own(void) { return 1; }\n"])),
        lambda: more("#include <stdlib.h>\n// holds: uses nothing\nvoid *NEW(void) { return malloc(3); }"), lambda: more("#include <stdio.h>\n// holds: uses nothing\nint NEW(const char *s) { int n; return sscanf(s, \"%d\", &n); }"),
        lambda: more("// holds: gives nonsense\nint NEW(void) { return 1; }"), lambda: more("int NEW( {"), without, without, back, back, back, back, gone, both, all_back, all_back])()
def answers(lines, folder):
    found = {}
    for one in map(json.loads, lines):
        if one.get("done"): continue
        gone = one.pop("gone", False)
        key = (one["file"], one["function"]) if one.get("function") else json.dumps(one, sort_keys=True)
        found[key] = None if gone else one
    return found
bad, broken = 0, 0
with tempfile.TemporaryDirectory(prefix="serve-c-", dir=os.environ.get("HOLDS_DICE")) as top:
    folder = f"{top}/project"
    for name, text in FIRST.items(): os.makedirs(os.path.dirname(f"{folder}/{name}"), exist_ok=True); open(f"{folder}/{name}", "w").write(text)
    p = subprocess.Popen([holds, "serve", folder], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, env={**os.environ, "HOLDS_CACHE": f"{top}/cache"})
    def said():
        got = []
        for line in p.stdout:
            if '"done"' in line: return answers(got, folder)
            got.append(line)
        sys.exit(f"seed {seed}: serve ended with {p.wait()}")
    known = said()
    for step in range(steps):
        changed = change(folder, step)
        for one in changed: p.stdin.write(f"{folder}/{one}\n"); p.stdin.flush(); [known.pop(key, None) if new is None else known.update({key: new}) for key, new in said().items()]
        if not changed: continue
        def new(cache):
            q = subprocess.run([holds, "serve", folder], stdin=subprocess.DEVNULL, capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": f"{top}/{cache}"})
            if q.returncode: sys.exit(f"seed {seed}, step {step}: a new process ends with {q.returncode}: {q.stderr[-500:]}")
            return answers(q.stdout.splitlines(), folder)
        shutil.rmtree(f"{top}/fresh", ignore_errors=True); truth = new("fresh"); broken += any(isinstance(one, str) and '"error"' in one for one in truth)
        for who, has in (("serve", known), ("the old cache", new("old"))):
            off = [key for key in {*has, *truth} if has.get(key) != truth.get(key)]
            if off:
                bad += 1; print(f"seed {seed}, step {step}, {changed}: {who} has {len(off)} answers that are off"); [print("   has  ", json.dumps(has.get(key)), "\n   truth", json.dumps(truth.get(key))) for key in off[:3]]
        known = truth
        if bad > 2: shutil.copytree(folder, f"{top}-bad", dirs_exist_ok=True); break
    p.stdin.close(); p.wait(20)
print(f"seed {seed}: {step + 1} changes, {broken} times something doesn't compile, {bad} WRONG"); sys.exit(bad > 0)
