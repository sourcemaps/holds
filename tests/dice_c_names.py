"""Random projects with several programs, where the same name means something else in each file: two files with a `main`, three others, and in each of them
functions and variables that are `static`, `weak`, `inline`, another name for something, or not there at all. Some are called like one of the C library, some
are only known from somebody else's header, and some files don't compile for `holds`.
What's right: clang links each `main` with each choice of the other files, as long as no two have the same thing, and everybody says in there what he gets.
Somebody who calls what isn't there gets to the address 0, and says nothing: for him, that isn't a program.
usage: dice_c_names.py HOLDS [projects, 40] [seed]"""
import collections, concurrent.futures, itertools, json, os, random, shutil, subprocess, sys, tempfile
holds, count, seed = os.path.abspath(sys.argv[1]), int(sys.argv[2]) if len(sys.argv) > 2 else 40, int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6)
# Clang never calls `labs` and its like, whoever has one. These two, it does
OWN, THEIRS = ["fa", "fb"], {"strnlen": ("unsigned long strnlen(const char *s, unsigned long most)", 'strnlen("abc", 5)', 3, "string"), "atoi": ("int atoi(const char *x)", 'atoi("4")', 4, "stdlib")}
AWAY = 90

def head(name): return THEIRS[name][0] if name in THEIRS else f"int {name}(void)"

def one_project(number):
    pick = random.Random(f"{seed}/{number}")
    mains, others = ["m0", "m1"], ["a", "b", "c"]
    files, asks, puts = {}, [], collections.defaultdict(dict)
    is_common, broken = pick.random() < .3, pick.choice(mains + others) if pick.random() < .35 else None
    functions = [*OWN, *pick.sample(sorted(THEIRS), 1)]
    for at, file in enumerate(mains + others):
        lines, makes = [], {}
        for which, name in enumerate(functions):
            value, top = 10 * (which + 1) + at, head(name)
            # An odd one needs something
            body = "{ " + ("getenv(\"X\"); " if value % 2 else "") + f"return {value}; }}"
            how = pick.choices(["none", "plain", "weak", "inline", "both", "static", "alias", "weak alias"], [12, 5, 2, 2, 1, 1, 1, 1])[0]
            own = f"own_{name}_{file}"
            lines += {"none": [], "plain": [f"{top} {body}"], "weak": [f"__attribute__((weak)) {top} {body}"], "inline": [f"inline {top} {body}"], "static": [f"static {top} {body}"],
                "both": [f"inline {top} {body}", f"extern inline {top};"], "alias": [f"static {top.replace(name, own)} {body}", f"{top} __attribute__((alias(\"{own}\")));"],
                "weak alias": [f"static {top.replace(name, own)} {body}", f"{top} __attribute__((weak, alias(\"{own}\")));"]}[how]
            makes[name] = how
        for which, name in enumerate(["va", "vb", "optind"]):
            how = pick.choices(["none", "plain", "open", "weak", "static", "alias"], [12, 4, 2, 1, 1, 2 if name == "va" else 0])[0]
            if how == "alias" and makes.get("vb") is None: how = "both"
            lines += {"none": [], "plain": [f"int {name} = {at + 1};"], "open": [f"int {name};"], "weak": [f"__attribute__((weak)) int {name} = {at + 1};"], "static": [f"static int {name} = {at + 1};"],
                "alias": [], "both": [f"int vb = {at + 1};", "extern int va __attribute__((alias(\"vb\")));"]}[how]
            if how == "both": makes["vb"] = "plain"
            makes[name] = how
            if name == "va" and how == "both": break
        makes.setdefault("optind", "none")
        # How does it know those that it doesn't have itself?
        says = {}
        for name in [*functions, "va", "vb", "optind"]:
            if makes.get(name, "none") != "none": says[name] = "own"; continue
            is_theirs = name in THEIRS or name == "optind"
            says[name] = pick.choices(["own", "weak", "header"], [5, 1, 4 if is_theirs else 2 if name in OWN else 0])[0]
            if name == "optind" and says[name] == "weak" or name in OWN and "static" in [makes[one] for one in OWN]: says[name] = "own"
            what = f"extern int {name}" if name not in functions else head(name)
            if says[name] != "header": lines.append(f"{what}{' __attribute__((weak))' if says[name] == 'weak' else ''};")
        if "header" in says.values(): lines[:0] = ["#include <away.h>"] * any(says[one] == "header" for one in OWN) + [f"#include <{THEIRS[one][3]}.h>" for one in THEIRS if says.get(one) == "header"] + ["#include <unistd.h>"] * (says["optind"] == "header")
        if "#include <stdlib.h>" not in lines: lines.insert(0, "char *getenv(const char *);")
        for name in functions:
            values = [10 * (functions.index(name) + 1) + one for one in range(5)] + [THEIRS[name][2] if name in THEIRS else AWAY + functions.index(name)]
            call = THEIRS[name][1] if name in THEIRS else f"{name}()"
            asks.append(dict(name=f"ask_{file}_{name}", file=file, about=name, says=says[name], value=pick.choice(values[:5] * 2 + values[5:]), code=f"return {f'{name} ? {call} : 77' if says[name] == 'weak' else call};", lines=None))
        for name in ["va", "vb", "optind"]:
            puts[file][name] = f"void put_{file}_{name}(void) {{ {f'if (&{name}) ' if says[name] == 'weak' else ''}{name} = 7; }}"
            other, which = pick.choice([one for one in mains + others if one != file]), pick.choice([name, name, "va", "vb"])
            lines.append(f"void put_{other}_{which}(void);")
            code = f"{name} = 5; put_{other}_{which}(); return {name};"
            asks.append(dict(name=f"ask_{file}_{name}", file=file, about=name, says=says[name], value=pick.choice([5, 7]), code=f"if (!&{name}) return 77; {code}" if says[name] == "weak" else code))
        files[file] = lines + list(puts[file].values())
    folder = tempfile.mkdtemp(prefix="dice-names-", dir=os.environ.get("HOLDS_DICE"))
    for sub in ("p", "away", "run"): os.mkdir(f"{folder}/{sub}")
    flag = "-fcommon" if is_common else "-fno-common"
    with open(f"{folder}/p/Makefile", "w") as file: file.write(f"CFLAGS = -I../away {flag}\nall:\n\tcc *.c\n")
    with open(f"{folder}/away/away.h", "w") as file: file.write("".join(f"{head(one)};\n" for one in OWN))
    for name, lines in files.items():
        mine = [one for one in asks if one["file"] == name]
        text = "\n".join(lines + [f"// holds: uses nothing\n// holds: gives {one['value']}\nint {one['name']}(void) {{ {one['code']} }}" for one in mine]) + "\n"
        with open(f"{folder}/p/{name}.c", "w") as file: file.write(text + ("int main(void) { return 0; }\n" if name in mains else "") + ("int broken( {\n" if name == broken else ""))
        with open(f"{folder}/run/{name}.c", "w") as file: file.write(text + ("int drive(void);\nint main(void) { return drive(); }\n" if name in mains else ""))
    with open(f"{folder}/run/drive.c", "w") as file:
        file.write("#include <stdio.h>\n#include <signal.h>\n#include <unistd.h>\n#include <sys/wait.h>\nstatic void gone(int s) { _exit(1); }\n" + "".join(f"extern int {one['name']}(void) __attribute__((weak));\n" for one in asks) + "int drive(void) {\n" + "".join(f"if ({one['name']}) {{ if (!fork()) {{ signal(SIGSEGV, gone); printf(\"{one['name']} %d\\n\", {one['name']}()); fflush(stdout); _exit(0); }} wait(0); }}\n" for one in asks) + "return 0; }\n")
    for at, name in enumerate(OWN):
        with open(f"{folder}/run/away_{name}.c", "w") as file: file.write(f"{head(name)} {{ return {AWAY + at}; }}\n")
    def run(*words): return subprocess.run(words, cwd=f"{folder}/run", capture_output=True, text=True)
    found = collections.defaultdict(set)
    for how in ("-O0", "-O2"):
        made = run("clang", "-w", how, "-fno-builtin", "-I../away", flag, "-c", *[f"{one}.c" for one in [*files, "drive", *(f"away_{one}" for one in OWN)]])
        if made.returncode: return f"project {number}: {made.stderr[:1500]}", 1, {}, folder
        run("rm", "-f", "libaway.a"); run("ar", "rc", "libaway.a", *[f"away_{one}.o" for one in OWN])
        for main, many in itertools.product(mains, range(len(others) + 1)):
            for some in itertools.combinations(others, many):
                if run("clang", "-static", "-Wl,--unresolved-symbols=ignore-all", "-o", "it", "drive.o", f"{main}.o", *[f"{one}.o" for one in some], "libaway.a").returncode: continue
                for line in run("./it").stdout.splitlines():
                    name, value = line.split()
                    found[name].add(int(value))
    said = subprocess.run([holds, "check", "--json", f"{folder}/p"], capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": f"{folder}/cache"})
    answers = {one["function"]: one for one in map(json.loads, said.stdout.splitlines()) if one.get("function")}
    seen, wrong, text = collections.Counter(), 0, ""
    for one in asks:
        if one["file"] == broken: continue
        answer, values = answers.get(one["name"]), set(found[one["name"]])
        if not answer: wrong += 1; text += f"WRONG project {number}: {one['name']} silent\n"; continue
        # Whoever declares a name by himself means the one of the project, if there's one
        if one["says"] != "header" and one["about"] in functions: values -= {AWAY + OWN.index(one["about"])} if one["about"] in OWN else {THEIRS[one["about"]][2]}
        if not values: seen["in no program"] += 1; continue
        verdict, kept = answer["types"][0]["verdict"], answer["promise"]
        needs = one["about"] in functions and any(value % 2 and 10 <= value < 77 for value in values)
        # The one of the library belongs to `getopt`, and nobody here sees which one it is
        may_need = needs or one["about"] == "optind"
        is_wrong = verdict == "ok" and values != {one["value"]} or verdict == "mistake" and values == {one["value"]} or kept == "kept" and needs or kept == "broken" and not may_need
        seen[f"{'always' if values == {one['value']} else 'never' if one['value'] not in values else 'sometimes'}: {verdict}"] += 1
        seen[f"{'needs it' if needs else 'needs nothing'}: {kept}"] += 1
        if is_wrong: wrong += 1; text += f"WRONG project {number}: {one['name']} gives {one['value']}: {verdict}, {kept}, and it gives {sorted(values)}: {one['code']}\n"
    if not wrong: shutil.rmtree(folder)
    return text, wrong, seen, folder

total, wrong = collections.Counter(), 0
with concurrent.futures.ThreadPoolExecutor(max_workers=6) as pool:
    for text, many, seen, folder in pool.map(one_project, range(count)):
        if many and wrong < 12: print(text + folder)
        wrong += many; total.update(seen)
print(f"seed {seed}: {wrong} WRONG. " + ", ".join(f"{one} {many}" for one, many in sorted(total.items())))
sys.exit(wrong > 0)
