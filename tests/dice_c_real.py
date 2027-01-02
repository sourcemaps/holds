"""Real C code with lines that nobody has written there: each function gets run with a few hundred random inputs (gcc with its sanitizers, and clang -O2), and
gets a line that fits what came out, or one that doesn't. An `ok` for a line that doesn't fit is wrong.
usage: dice_c_real.py HOLDS FOLDER [seed]    The folder has a `compile_commands.json`. It isn't touched: everything happens in a copy."""
import collections, concurrent.futures, json, os, random, re, shutil, subprocess, sys, tempfile
holds, source, seed = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2]), int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6)
top = tempfile.mkdtemp(prefix="dice-real-", dir=os.environ.get("HOLDS_DICE")); folder = f"{top}/project"
shutil.copytree(source, folder, symlinks=True, ignore=shutil.ignore_patterns(".git"))
orders = json.loads(open(f"{folder}/compile_commands.json").read().replace(source, folder))
open(f"{folder}/compile_commands.json", "w").write(json.dumps(orders))
NUMBER = re.compile(r"^(const )?(unsigned |signed )?(char|short|int|long|long long|_Bool)( int)?$|^(const )?(unsigned|signed)$")
WIDE = {"char": 8, "_Bool": 1, "short": 16, "int": 32, "long": 64}
MAIN = r"""
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <linux/filter.h>
#include <linux/seccomp.h>
#include <stddef.h>
#include <sys/mman.h>
#include <sys/prctl.h>
#include <sys/syscall.h>
#include <sys/time.h>
#include <sys/wait.h>
#include <unistd.h>
// What gets called here gets random inputs. So it may only think and take memory: no files, no other processes, no `kill`
static void real_cage(int out) {
#define REAL_YES(name) BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, SYS_##name, 0, 1), BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ALLOW)
    struct sock_filter all[] = {BPF_STMT(BPF_LD | BPF_W | BPF_ABS, offsetof(struct seccomp_data, nr)),
        REAL_YES(mmap), REAL_YES(munmap), REAL_YES(mprotect), REAL_YES(mremap), REAL_YES(madvise), REAL_YES(brk), REAL_YES(exit), REAL_YES(exit_group), REAL_YES(futex), REAL_YES(rt_sigreturn), REAL_YES(rt_sigprocmask),
        REAL_YES(sigaltstack), REAL_YES(clock_gettime), REAL_YES(gettimeofday), REAL_YES(getpid), REAL_YES(gettid), REAL_YES(setitimer),
        BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, SYS_write, 0, 3), BPF_STMT(BPF_LD | BPF_W | BPF_ABS, offsetof(struct seccomp_data, args[0])),
        BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, out, 0, 1), BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ALLOW), BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ERRNO | 1)};
    struct sock_fprog what = {sizeof all / sizeof *all, all};
    prctl(PR_SET_DUMPABLE, 0); // writing a dump takes most of the time
    if (prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) || prctl(PR_SET_SECCOMP, SECCOMP_MODE_FILTER, &what)) _exit(8);
}
static void real_wait(void) { struct itimerval one = {{0, 0}, {0, 300000}}; setitimer(ITIMER_REAL, &one, 0); }
static unsigned long real_seed;
static unsigned long real_next(void) { real_seed = real_seed * 6364136223846793005ul + 1442695040888963407ul; return real_seed >> 20; }
static long real_number(void) { static const long all[] = {0, 1, 2, 3, 5, 9, 10, 32, 47, 48, 57, 65, 97, 127, 128, 255, 256, 1000, 65535, 65536, 2147483647, -1, -2, -128, -2147483648l};
    unsigned long how = real_next(); return how % 3 == 0 ? (long)(real_next() % 40) : how % 3 == 1 ? all[real_next() % (sizeof all / sizeof *all)] : (int)real_next(); }
static void *real_room(int is_text) { unsigned long how = real_next() % 4; unsigned char *at = calloc(1, 65536); if (!is_text && how < 3) return at; size_t many = is_text ? real_next() % 20 : 65535;
    for (size_t i = 0; i < many; i++) at[i] = how == 0 ? "aZ09 -_./:,\n"[real_next() % 12] : how == 1 ? '0' + real_next() % 10 : how == 2 ? 'a' + real_next() % 4 : 1 + real_next() % 255; return at; }
"""
def functions(order):
    words = [one for one in order["arguments"][1:] if one not in ("-c", order["file"])] if "arguments" in order else [one for one in order["command"].split()[1:] if one not in ("-c", order["file"])]
    while "-o" in words: del words[words.index("-o"):words.index("-o") + 2]
    where = os.path.join(folder, order["directory"]); path = os.path.join(where, order["file"])
    if not os.path.exists(path): return None
    made = subprocess.run(["clang", *words, "-w", "-fsyntax-only", "-Xclang", "-ast-dump=json", path], cwd=where, capture_output=True, text=True)
    if made.returncode: return None
    found, file, line = [], None, 0
    for one in json.loads(made.stdout)["inner"]:
        at = one.get("loc", {}); at = at.get("expansionLoc", at) if "spellingLoc" not in at else {}
        file, line = at.get("file", file), at.get("line", line)
        begin = one.get("range", {}).get("begin", {})
        if one["kind"] != "FunctionDecl" or not at or "includedFrom" in at or os.path.realpath(os.path.join(where, file or "")) != os.path.realpath(path) or not any(part["kind"] == "CompoundStmt" for part in one.get("inner", [])): continue
        plain = lambda what: what.get("desugaredQualType", what["qualType"])
        answer = one["type"]["qualType"].split("(")[0].strip()
        inputs = [plain(part["type"]) for part in one["inner"] if part["kind"] == "ParmVarDecl"]
        if one.get("variadic") or one["name"] == "main" or "offset" not in begin: continue
        found.append((one["name"], answer, inputs, begin["offset"]))
    return words, where, path, found
def look(number):
    order = orders[number]; pick = random.Random(f"{seed} {number}"); got = functions(order)
    if not got: return None
    words, where, path, found = got; calls, ids = [], []
    text = open(path, "rb").read()
    for name, answer, inputs, offset in found:
        if answer in ("void", "static void") or "*" in answer: continue
        given = []
        for one in inputs:
            if NUMBER.match(one) or one.startswith("enum "): given.append("real_number()")
            elif re.match(r"^(const )?((un)?signed )?char \*(restrict|const)?$", one): given.append("real_room(1)")
            elif one.endswith("*") and "(" not in one and "**" not in one: given.append("real_room(0)")
            else: break
        else:
            calls.append(f'case {len(ids)}: {{ __typeof__({name}({", ".join(given)})) is = {name}({", ".join(given)}); enum {{ KIND = __builtin_classify_type(is) }}; ok = KIND == 1 || KIND == 3 || KIND == 4; say = (long long)__builtin_choose_expr(KIND == 1 || KIND == 3 || KIND == 4, is, 0); is_big = say < 0 && __builtin_choose_expr(KIND == 1 || KIND == 3 || KIND == 4, is, 0) > 0; break; }}')
            ids.append((name, offset))
    if not ids: return [], path
    code = f'#include "{path}"\n' + MAIN + "static void real_run(int which, int out) { long long say = 0; int is_big = 0, ok = 0; switch (which) { " + "\n".join(calls) + '\n} char t[90]; int n = snprintf(t, 90, "%d %lld%s\\n", which, say, is_big ? "u" : ""); if (ok && write(out, t, n) < 0) _exit(9); }\n' + \
        'int main(int argc, char **argv) { int out = dup2(1, 777), *real_at = mmap(0, 4096, PROT_READ | PROT_WRITE, MAP_SHARED | MAP_ANONYMOUS, -1, 0), no = open("/dev/null", 2); dup2(no, 1); dup2(no, 2); dup2(no, 0); for (int i = 3; i < 1024; i++) if (i != out) close(i); for (int i = 0; i < ' + str(len(ids)) + '; i++) for (int bad = 0, how; (*real_at = bad ? *real_at + 1 : 0) < 150 && bad < 40;) { if (!fork()) { real_cage(out); for (; *real_at < 150; ++*real_at) { real_seed = i * 1000003ul + *real_at * 7919ul + atoi(argv[1]); real_next(); real_wait(); real_run(i, out); } _exit(0); } wait(&how); if (!how) break; bad += WIFSIGNALED(how) && WTERMSIG(how) == SIGALRM ? 10 : 1; } }\n'
    code = code.replace("#include <signal.h>", "#include <signal.h>\n#include <fcntl.h>", 1)
    home = f"{top}/run{number}"; os.mkdir(home); open(f"{home}/run.c", "w").write(re.sub(r"\bmain\b(?=.*\bREALMAIN)", "x", code))
    out = {}
    for how in (["gcc", "-O0", "-fsanitize=address,undefined", "-fno-sanitize-recover=all"], ["clang", "-O2"]):
        made = subprocess.run([*how, *words, "-w", "-Dmain=main_of_theirs", "-c", "-o", f"{home}/run.o", f"{home}/run.c"], cwd=where, capture_output=True, text=True)
        if not made.returncode: subprocess.run(["objcopy", "--redefine-sym", "main_of_theirs=main", f"{home}/run.o"], capture_output=True)
        if not made.returncode: made = subprocess.run([*how, "-o", f"{home}/run", f"{home}/run.o", "-lm", "-Wl,--unresolved-symbols=ignore-all", "-no-pie"], cwd=where, capture_output=True, text=True)
        if made.returncode:
            if os.environ.get("SHOW"): print(path, made.stderr[:300])
            return None
        try: ran = subprocess.run([f"{home}/run", str(seed)], cwd=home, capture_output=True, text=True, timeout=600, env={**os.environ, "ASAN_OPTIONS": "detect_leaks=0:symbolize=0:print_legend=0:print_summary=0"}).stdout
        except subprocess.TimeoutExpired: return None
        for line in ran.splitlines():
            which, is_ = line.split(); out.setdefault(int(which), {}).setdefault(how[0], []).append(int(is_[:-1]) + 2**64 if is_.endswith("u") else int(is_))
    lines = []
    for which, (name, offset) in enumerate(ids):
        # clang only counts if nothing was undefined with these inputs. So it's gcc that says whether a line fits
        seen = out.get(which, {}).get("gcc", [])
        if len(seen) < 5: continue
        low, high = min(seen), max(seen)
        fits = pick.random() < 0.5 or low == high and pick.random() < 0.5
        claim = (low, high) if fits else (low, high - 1) if high > low and pick.random() < 0.5 else (low + 1, max(high, low + 1))
        if fits and pick.random() < 0.3: claim = (low - pick.choice([0, 1, 100]), high + pick.choice([0, 1, 1000]))
        lines.append((offset, name, claim, seen))
    for offset, name, claim, _ in sorted(lines, reverse=True):
        text = text[:offset] + f"/* holds: gives {claim[0]}..={claim[1]} */ ".encode() + text[offset:]
    open(path, "wb").write(text)
    return [(os.path.relpath(path, folder), *one[1:]) for one in lines], path
with concurrent.futures.ThreadPoolExecutor(int(os.environ.get("JOBS", 4))) as all_: looked = [one for one in all_.map(look, range(len(orders)))]
ran = subprocess.run([holds, "check", "--json", folder], capture_output=True, text=True)
answers = {}
for one in map(json.loads, ran.stdout.splitlines()):
    for ask in one.get("types", []):
        if ask["what"].startswith("gives"): answers.setdefault((one["file"], one["function"].split(":")[0], ask["what"]), ask)
seen, wrong, count = collections.Counter(), 0, 0
for file, name, claim, got in (line for one in looked if one for line in one[0]):
    count += 1; ask = answers.get((file, name, f"gives {claim[0]}..={claim[1]}"), {"verdict": "silent"}); off = [one for one in got if not claim[0] <= one <= claim[1]]
    seen[f"{'does not fit' if off else 'fits'}: {ask['verdict']}"] += 1
    if os.environ.get("SHOW") == ask["verdict"] and not off: print(f"{ask['verdict']} {file} {name} {claim} {ask.get('at') or ask.get('why')}")
    if off and ask["verdict"] in ("ok", "silent"): wrong += ask["verdict"] == "ok"; print(f"{'WRONG' if ask['verdict'] == 'ok' else 'silent'} {file} {name}: gives {claim[0]}..={claim[1]}, and it gave {off[:3]}")
print(f"seed {seed}: {wrong} WRONG of {count}, {sum(one is None for one in looked)} of {len(orders)} files can't be run. " + ", ".join(f"{one} {many}" for one, many in sorted(seen.items())), folder if wrong else "")
if not wrong: shutil.rmtree(top, ignore_errors=True)
