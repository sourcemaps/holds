"""The same program, but macros write some of its items: the item stands in the macro, or gets handed to it, whole or in parts. A plain program that needs something, or has a mistake, can't be fine all of a sudden, and nobody may
be silent about a function that had an answer.   usage: dice_made.py HOLDS [FILE.rs.., tests/handed/*.rs] [-n how often each, 1] [-s seed]"""
import collections, glob, json, os, random, re, subprocess, sys, moment
args = sys.argv[1:]; take = lambda flag, usual: int(args.pop(args.index(flag) + 1)) if flag in args else usual
often, seed = take("-n", 1), take("-s", random.randrange(10**6)); args = [one for one in args if one not in ("-n", "-s")]; holds = os.path.abspath(args[0])
files = args[1:] or sorted(glob.glob(os.path.join(os.path.dirname(os.path.abspath(__file__)), "handed/*.rs"))); pick = random.Random(seed)
HEAD = """#[allow(unused_macros)] macro_rules! pass__ { ($($t:tt)*) => { $($t)* } }
#[allow(unused_macros)] macro_rules! item__ { ($i:item) => { $i } }
#[allow(unused_macros)] macro_rules! twice__ { ($($t:tt)*) => { pass__! { $($t)* } } }
#[allow(unused_macros)] macro_rules! block__ { ($(#[$a:meta])* $v:vis fn $n:ident($($i:tt)*) $(-> $t:ty)? $b:block) => { $(#[$a])* $v fn $n($($i)*) $(-> $t)? $b }; ($(#[$a:meta])* $v:vis async fn $n:ident($($i:tt)*) $(-> $t:ty)? $b:block) => { $(#[$a])* $v async fn $n($($i)*) $(-> $t)? $b }; ($($t:tt)*) => { $($t)* } }
"""


def split(text):
    out, start, depth = [], 0, 0
    # An item ends with a line that begins at the edge and closes everything
    for found in re.finditer(r"[^\n]*\n", text):
        line = found[0]; bare = re.sub(r"""//.*|/\*.*?\*/|"(?:[^"\\]|\\.)*"|b?'(?:[^'\\]|\\.)'""", "", line); depth += sum(bare.count(one) for one in "([{") - sum(bare.count(one) for one in ")]}")
        if depth == 0 and re.search(r"[;}]\s*$", bare): out.append(text[start:found.end()]); start = found.end()
    return out + [text[start:]]


def changed(text):
    # Doc comments and attributes of the whole file stay in front
    first = re.match(r"(\s*(//[^\n]*|#!\[[^\n]*\])\n)*", text).end(); out, count = [text[:first], HEAD], 0
    for one in split(text[first:]):
        code = re.sub(r"^\s*(//[^\n]*\n\s*|#\[[^\n]*\]\s*)*", "", one); is_item = re.match(r"(pub(\([^)]*\))? )?(async |unsafe |const |extern \"C\" )*(fn|impl|struct|enum|trait|static|mod)\b", code) and "macro_rules" not in one
        if not is_item or pick.random() < .4: out.append(one); continue
        count += 1; inner = "$" in one; lead = one[:len(one) - len(one.lstrip())]
        way = pick.choice(["pass__", "item__", "twice__", "block__", "own", "own", "own", "name", "name", "body"])
        name = re.search(r"\b(?:fn|struct|enum|trait|mod) (\w+)", code)
        # A line of ours in the macro itself belongs to nothing, and `holds` says so
        if (inner or "holds:" in one) and way in ("own", "name", "body"): way = "pass__"
        if way == "own": out.append(f"{lead}macro_rules! own__{count} {{ () => {{\n{one.strip()}\n}} }}\nown__{count}!();\n")
        elif way == "name" and name and code.count(name[1]) == 1: at = one.index(name[0]) + name[0].index(name[1], 2); out.append(f"{lead}macro_rules! name__{count} {{ ($n:ident) => {{\n{one[:at].strip()} $n{one[at + len(name[1]):].rstrip()}\n}} }}\nname__{count}!({name[1]});\n")
        elif way == "body" and re.match(r"(pub )?(async )?fn \w+\(", code) and code.rstrip().count("\n") == 0 and "{" in code and "/*" not in code[code.index("{"):] and "//" not in code:
            at = one.index("{", one.index("fn ")); out.append(f"{one[:at]}{{ pass__! {{{one[at:].rstrip()}}} }}\n")
        else: way = way if way.endswith("__") else "pass__"; out.append(f"{lead}{way}! {{\n{one.strip()}\n}}\n")
    return "".join(out)


def asked(path, cache):
    ran = subprocess.run([holds, "check", "--json", path], capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": cache}); found, loose, errors = collections.defaultdict(lambda: [set(), None, None, set()]), set(), []
    for one in map(json.loads, ran.stdout.splitlines()):
        verdicts = {(each["what"], each["verdict"]) for each in one.get("types", []) + ([one] if one.get("what") else [])}
        if name := (one.get("function") or one.get("name")):
            here = found[re.sub(r":\d+$", "", name)]; here[0] |= set(one.get("needs", [])); here[1] = here[1] or one.get("open"); here[2] = one.get("promise") or here[2]; here[3] |= verdicts
        else: loose |= verdicts
        if "error" in one and not one.get("what") and not one.get("promise") and not one.get("function"): errors.append(one)
    return found, loose, errors


with moment.folder("made") as top:
    wrong = same = less = skipped = 0
    for file in files:
        text = open(file).read()
        for number in range(often):
            folder = os.path.join(top, f"{os.path.basename(file)}-{number}"); os.makedirs(folder); a, b = folder + "/a.rs", folder + "/b.rs"
            open(a, "w").write(text); other = changed(text); open(b, "w").write(other)
            built = subprocess.run(["rustc", "--edition", "2021", "--crate-type", "lib", "--emit", "metadata", "-Awarnings", "-o", folder + "/x", b], capture_output=True, text=True)
            if built.returncode: skipped += 1; os.environ.get("KEEP") and print(file, built.stderr[:700]); continue
            plain, made = asked(a, folder + "/cache"), asked(b, folder + "/cache"); faults = []
            says = lambda one, verdict: {each[0] for each in one[3] if each[1] == verdict}
            for name, one in plain[0].items():
                if name.endswith("__"): continue
                here = made[0].get(name)
                if here is None:
                    if one[3] and not made[1] and not made[2]: faults.append(f"{name}: silent, was {one[3]}")
                    elif one[0]: faults.append(f"{name}: no answer, was {one[0]}")
                    continue
                if one[0] - here[0] and not here[1]: faults.append(f"{name}: needs {here[0]}, was {one[0]}")
                if one[1] and not here[1] and not here[0] and "generic" not in one[1] and "trait" not in one[1]: faults.append(f"{name}: closed, was {one[1]}")
                if one[1] and not here[1] and ("generic" in one[1] or "trait" in one[1]): faults.append(f"{name}: closed, was {one[1]}")
                if one[2] in ("broken", "open") and here[2] == "kept" or one[2] == "kept" and here[2] == "broken" or one[2] and not here[2] and not made[2]: faults.append(f"{name}: {here[2]}, was {one[2]}")
                for what in says(one, "mistake") - says(here, "mistake") - says(here, "unsure"):
                    if what not in {each[0] for each in made[1]}: faults.append(f"{name}: {what} isn't a mistake any more, {here[3]}")
                for what in says(here, "mistake") - says(one, "mistake") - says(one, "unsure"): faults.append(f"{name}: {what} is a mistake now")
                same += here == one; less += here != one
            wrong += len(faults)
            if faults:
                print(f"-- {os.path.basename(file)} {number}: " + "\n   ".join(faults[:6]))
                if os.environ.get("KEEP"): open(os.path.join(os.environ["KEEP"], f"made-{os.path.basename(file)[:-3]}-{seed}-{number}.rs"), "w").write(other)
    print(f"seed {seed}: {same + less} answers, {wrong} WRONG, {less} other ones, {skipped} didn't compile"); sys.exit(bool(wrong))
