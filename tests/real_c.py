"""Runs C functions for real, and compares that with what the program says. The truth comes from gcc and clang with -O0 and -O2, and from gcc's sanitizers.
usage: real_c.py HOLDS FILE.c...    Behind a function that has a line stands with which inputs it gets called: `int f(int a, int b) { .. } //! 1, 2 | 3, 4`.
`//!` alone calls it without any. If the file has `int sink(int x /* holds: LOW..=HIGH */)`, it gets watched, too."""
import collections, concurrent.futures, json, os, re, shutil, subprocess, sys, tempfile
BUILDS = {"clang0": ["clang", "-O0"], "clang2": ["clang", "-O2"], "gcc0": ["gcc", "-O0"], "gcc2": ["gcc", "-O2"], "checked": ["gcc", "-O0", "-g", "-fsanitize=address,undefined,float-cast-overflow", "-fno-sanitize-recover=all"]}
MAIN = r"""
#include <fcntl.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <unistd.h>
static void say_real(int out, int number, long long is, int is_big) { char t[80]; int n = snprintf(t, 80, "%d %lld%s\n", number, is, is_big ? "u" : ""); if (write(out, t, n) < 0) _exit(9); }
#define CALL(number, what) if (!(child = fork())) { begin(); __typeof__(what) is = what; fflush(stdout); say_real(real_out, number, (long long)is, (__typeof__(is))-1 > 0 && sizeof is == 8); _exit(0); } end(number);
#define CALL_VOID(number, what) if (!(child = fork())) { begin(); what; fflush(stdout); say_real(real_out, number, 0, 0); _exit(0); } end(number);
static int real_out, real_print; static pid_t child;
static void begin(void) { struct rlimit no = {0, 0}; setrlimit(RLIMIT_CORE, &no); alarm(5); dup2(real_print, 1); }
static void end(int number) { int how; waitpid(child, &how, 0); char t[80]; long size = lseek(real_print, 0, SEEK_END); int n = snprintf(t, 80, "%d end %d %d %ld\n", number, WIFSIGNALED(how) ? WTERMSIG(how) : 0, WIFEXITED(how) ? WEXITSTATUS(how) : 0, size); if (write(real_out, t, n) < 0 || ftruncate(real_print, 0) < 0) _exit(9); lseek(real_print, 0, SEEK_SET); }
int main(void) { real_out = dup(1); char name[] = "/tmp/real-c-XXXXXX"; real_print = mkstemp(name); unlink(name); setvbuf(stdout, 0, _IONBF, 0);
"""
def ranges(text):
    found = []
    for one in re.sub(r"'(.)'", lambda one: str(ord(one.group(1))), text).split("|"):
        low, sep, high = one.strip().partition("..")
        if not sep: found.append((int(low), int(low)))
        else: found.append((int(low) if low else -2**127, int(high.lstrip("=")) - (not high.startswith("=")) if high else 2**127))
    return found
def fits(value, text): return any(low <= value <= high for low, high in ranges(text.split(" (")[0]))
def look(holds, file):
    text = open(file).read(); lines = text.split("\n"); folder = tempfile.mkdtemp(prefix="real-", dir=os.environ.get("HOLDS_DICE")); found = []
    calls, funs = [], {}
    for at, line in enumerate(lines, 1):
        if "//!" not in line: continue
        code, _, how = line.partition("//!")
        up = at - 1  # The last name with brackets behind it in a line that begins at the left
        while not (head := re.match(r"(?!#|//)\S.*?\b(?!__attribute__)(\w+)\)?\s*\((?!\()", lines[up])) and up: up -= 1
        if named := re.match(r"\s*(\w+):", how): how = how[named.end():]
        name = named.group(1) if named else head.group(1); funs[name] = up + 1
        is_void = re.match(r"(static |inline )*void \w", lines[up]) is not None
        for one in how.split("|"): calls.append((name, one.strip(), is_void))
    sink = re.search(r"int sink\(int x /\* holds: (\S+) \*/\)[^\n]*", text)
    real = text
    if sink: real = text.replace(sink.group(0), "static void say_real(int, int, long long, int); static int real_out; int sink(int x) { say_real(real_out, -1, x, 0); return x; }")
    with open(f"{folder}/real.c", "w") as out:
        out.write(real + MAIN + "".join(f"  CALL{'_VOID' if v else ''}({n}, {name}({args}))\n" for n, (name, args, v) in enumerate(calls)) + "}\n")
    runs = collections.defaultdict(list)
    for build, words in BUILDS.items():
        extra = re.findall(r"^// flags: (.*)$", text, re.M)
        made = subprocess.run([*words, *(extra[0].split() if extra else []), "-w", "-I", os.path.dirname(os.path.abspath(file)), f"{folder}/real.c", "-o", f"{folder}/{build}", "-lm", "-lpthread"], capture_output=True, text=True)
        if made.returncode: found.append(("BUILD", f"{file} {build}: " + next((one for one in made.stderr.splitlines() if "error" in one), "")[-200:])); continue
        ran = subprocess.run([f"{folder}/{build}"], capture_output=True, text=True, errors="replace", timeout=300, env={**os.environ, "ASAN_OPTIONS": "detect_leaks=0:detect_stack_use_after_return=1"})
        value, sunk = {}, []
        for line in ran.stdout.splitlines():
            words_ = line.split()
            try: number = int(words_[0])
            except (ValueError, IndexError): continue
            if number == -1: sunk.append(int(words_[1])); continue
            if words_[1] != "end": value[number] = int(words_[1].rstrip("u")) % (2**64 if words_[1].endswith("u") else 2**200) if words_[1].endswith("u") else int(words_[1]); continue
            runs[calls[number][0]].append((build, calls[number][1], value.get(number), int(words_[2]) or int(words_[3]), int(words_[4]), sunk)); sunk = []
    cache = tempfile.mkdtemp(prefix="cache-", dir=folder)
    ask = shutil.copy(file, f"{folder}/ask.c")
    said = subprocess.run([holds, "check", ask], capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": cache}, timeout=300)
    answers, loose = {}, []
    for one in map(json.loads, filter(None, said.stdout.splitlines())):
        if one.get("function"): answers[one["first"] if False else one["function"]] = one
        else: loose.append(one)
    if loose: found.append(("LOOSE", f"{file}: {json.dumps(loose)[:500]}"))
    if said.stderr.strip(): found.append(("STDERR", f"{file}: {said.stderr[:500]}"))
    for name, line in funs.items():
        one = answers.get(name); where = f"{os.path.basename(file)}:{line} {name}"
        if not one: found.append(("SILENT", where)); continue
        mine = runs[name]; printed = [r for r in mine if r[4]]
        def out(kind, what, r): found.append((kind, f"{where}: {what} | {r[0]}({r[1]}) gives {r[2]}, signal/exit {r[3]}, prints {r[4]}, sinks {r[5]}"))
        died = [r for r in mine if r[0] == "checked" and r[3] and r[3] != 7]
        kinds = [(t["what"], t["verdict"], t.get("why") or t.get("at") or "") for t in one.get("types", [])]
        if printed and not one.get("open") and not set(one["needs"]) & {"prints", "open"}: out("WRONG", f"needs {one['needs']} and prints", printed[0])
        if one.get("promise") == "kept" and printed: out("WRONG", "kept", printed[0])
        if one.get("promise") == "kept" and died: out("suspect", "kept", died[0])
        if one.get("promise") == "broken" and not printed: found.append(("alarm?", f"{where}: broken, and nothing is printed: {json.dumps(one)[:300]}"))
        if one.get("promise") in ("open", None) and one.get("open"): found.append(("open", f"{where}: {one['open']}"))
        for what, verdict, why in kinds:
            if what.startswith("gives "):
                odd = [r for r in mine if r[0] != "checked" and (r[2] is not None and not fits(r[2], what[6:]) )]
            elif what == "calls sink":
                odd = [r for r in mine if any(not fits(s, sink.group(1)) for s in r[5])]
            else: odd = []
            if verdict == "ok" and odd: out("WRONG", f"{what}: ok", odd[0])
            elif verdict == "ok" and died: out("suspect", f"{what}: ok", died[0])
            elif verdict == "ok" and any(r[3] and r[3] != 7 for r in mine): out("suspect", f"{what}: ok", [r for r in mine if r[3]][0])
            elif verdict == "mistake" and not odd and not died: found.append(("alarm?", f"{where}: {what}: mistake at {why}"))
            elif verdict == "unsure": found.append(("unsure" if not odd and not died else "unsure+", f"{where}: {what}: {why}"))
            elif verdict == "ok" and os.environ.get("SHOW"): found.append(("ok", f"{where}: {what}"))
            else: found.append(("right", where))
    shutil.rmtree(folder, ignore_errors=True)
    return found
if __name__ == "__main__":
    with concurrent.futures.ThreadPoolExecutor(6) as pool: all_ = [one for some in pool.map(lambda file: look(os.path.realpath(sys.argv[1]), file), sys.argv[2:]) for one in some]
    order = ["unsure+", "unsure", "open", "alarm?", "BUILD", "LOOSE", "STDERR", "SILENT", "ok", "suspect", "WRONG"]
    for kind in order:
        for one in all_:
            if one[0] == kind: print(f"{kind}: {one[1]}")
    print(dict(collections.Counter(one[0] for one in all_)))
