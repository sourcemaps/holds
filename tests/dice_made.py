"""The same program, but macros write some of its items: the item stands in the macro, or gets handed to it, whole or in parts. A plain program that needs something, or has a mistake, can't be fine all of a sudden, and nobody may
be silent about a function that had an answer. What a macro writes out of its own text stands in the one line that uses it, so there the answer may come under another name, or for the whole line.   usage: dice_made.py HOLDS [FILE.rs.., tests/handed/*.rs] [-n how often each, 1] [-s seed]"""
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
    """The new text, and the items that a macro writes now: their text, the lines from and to, and the line that uses the macro if all of it has only that one."""
    # Doc comments and attributes of the whole file stay in front
    first = re.match(r"(\s*(//[^\n]*|#!\[[^\n]*\])\n)*", text).end(); out, count, items = [text[:first], HEAD], 0, []
    for one in split(text[first:]):
        code = re.sub(r"^\s*(//[^\n]*\n\s*|#\[[^\n]*\]\s*)*", "", one); is_item = re.match(r"(pub(\([^)]*\))? )?(async |unsafe |const |extern \"C\" )*(fn|impl|struct|enum|trait|static|mod)\b", code) and "macro_rules" not in one
        if not is_item or pick.random() < .4: out.append(one); continue
        count += 1; inner = "$" in one; lead = one[:len(one) - len(one.lstrip())]
        before = "".join(out).count("\n") + 1; way = pick.choice(["pass__", "item__", "twice__", "block__", "own", "own", "own", "name", "name", "body"])
        name = re.search(r"\b(?:fn|struct|enum|trait|mod) (\w+)", code)
        # A line of ours in the macro itself belongs to nothing, and `holds` says so
        if (inner or "holds:" in one) and way in ("own", "name", "body"): way = "pass__"
        if way == "own": out.append(f"{lead}macro_rules! own__{count} {{ () => {{\n{one.strip()}\n}} }}\nown__{count}!();\n")
        elif way == "name" and name and code.count(name[1]) == 1: at = one.index(name[0]) + name[0].index(name[1], 2); out.append(f"{lead}macro_rules! name__{count} {{ ($n:ident) => {{\n{one[:at].strip()} $n{one[at + len(name[1]):].rstrip()}\n}} }}\nname__{count}!({name[1]});\n")
        elif way == "body" and re.match(r"(pub )?(async )?fn \w+\(", code) and code.rstrip().count("\n") == 0 and "{" in code and "/*" not in code[code.index("{"):] and "//" not in code:
            at = one.index("{", one.index("fn ")); out.append(f"{one[:at]}{{ pass__! {{{one[at:].rstrip()}}} }}\n")
        else: way = way if way.endswith("__") else "pass__"; out.append(f"{lead}{way}! {{\n{one.strip()}\n}}\n")
        behind = "".join(out).count("\n"); items.append((one, before, behind, behind if out[-1].lstrip().startswith("macro_rules!") else None))
    return "".join(out), items


def asked(path, cache):
    ran = subprocess.run([holds, "check", "--json", path], capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": cache}); found, loose, errors, lines = collections.defaultdict(lambda: [set(), None, None, set()]), set(), [], collections.defaultdict(lambda: [set(), None, None, set()])
    for one in map(json.loads, ran.stdout.splitlines()):
        verdicts = {(each["what"], each["verdict"]) for each in one.get("types", []) + ([one] if one.get("what") else [])}
        if name := (one.get("function") or one.get("name")):
            for here in found[re.sub(r":\d+$", "", name)], lines[one.get("line") or one["first"]]: here[0] |= set(one.get("needs", [])); here[1] = here[1] or one.get("open"); here[2] = one.get("promise") or here[2]; here[3] |= verdicts
        else: loose |= {(*each, one["line"]) for each in verdicts}; lines[one.get("line")][3] |= verdicts
        if "error" in one and not one.get("what") and not one.get("promise") and not one.get("function"): errors.append(one)
    return found, loose, errors, lines


with moment.folder("made") as top:
    wrong = same = less = skipped = 0
    for file in files:
        text = open(file).read()
        for number in range(often):
            folder = os.path.join(top, f"{os.path.basename(file)}-{number}"); os.makedirs(folder); a, b = folder + "/a.rs", folder + "/b.rs"
            open(a, "w").write(text); other, items = changed(text); open(b, "w").write(other)
            built = subprocess.run(["rustc", "--edition", "2021", "--crate-type", "lib", "--emit", "metadata", "-Awarnings", "-o", folder + "/x", b], capture_output=True, text=True)
            if built.returncode: skipped += 1; os.environ.get("KEEP") and print(file, built.stderr[:700]); continue
            plain, made = asked(a, folder + "/cache"), asked(b, folder + "/cache"); faults = []
            says = lambda one, verdict: {each[0] for each in one[3] if each[1] == verdict}
            whole = [(one, None) for one in split(text)] + [(item[0], item) for item in items]
            defines = lambda short, item: re.search(rf"\b(fn|static|const|mut) (r#)?{re.escape(short)}\b", item)
            def item_of(name):
                *around, short = name.split("::"); all = [item for item in items if defines(short, item[0])]
                return max(all, key=lambda item: sum(one in item[0] for one in around), default=None)
            def is_open(what, name):
                """Is it said about a line of the function, or of one that it names, or so on, but for nobody by name, or for the one that it names? Of a type's own name in the text of a macro nobody knows what it belongs to."""
                if any(said == what and re.search(rf"\b{re.escape(name.split('::')[-1])}\b", other.split("\n")[line - 1]) for said, _, line in made[1]): return True
                seen, todo = set(), [name.split("::")[-1]] + ([what.split()[1].split("::")[-1]] if what.startswith("calls ") else [])
                while todo:
                    short = todo.pop()
                    if short in seen: continue
                    seen.add(short)
                    for item, place in whole:
                        if not defines(short, item): continue
                        if place and any(what in says(made[3][line], "unsure") | says(made[3][line], "mistake") for line in [*made[3]] if line and place[1] <= line <= place[2]): return True
                        if place and any(place[1] <= line <= place[2] and said.startswith("has `") for said, _, line in made[1]): return True
                        todo += re.findall(r"\w+", item) if len(item) < 2000 else []
                return False
            for name, one in plain[0].items():
                if name.endswith("__"): continue
                here = made[0].get(name); item = item_of(name); at = item and item[3]
                if here is None and at in made[3]:
                    here = [*made[3][at]]
                    if any(line == at for _, _, line in made[1]) or one[3] and {each[0] for each in one[3]} <= says(here, "unsure") | says(here, "mistake"): here[1] = here[1] or "said for the whole line"
                if here is None:
                    if not made[2] and any(not is_open(what, name) for what, _ in one[3]): faults.append(f"{name}: silent, was {one[3]}")
                    elif one[0]: faults.append(f"{name}: no answer, was {one[0]}")
                    continue
                if one[0] - here[0] and not here[1]: faults.append(f"{name}: needs {here[0]}, was {one[0]}")
                if one[1] and not here[1] and not here[0] and "generic" not in one[1] and "trait" not in one[1]: faults.append(f"{name}: closed, was {one[1]}")
                if one[1] and not here[1] and ("generic" in one[1] or "trait" in one[1]): faults.append(f"{name}: closed, was {one[1]}")
                if one[2] in ("broken", "open") and here[2] == "kept" or one[2] == "kept" and here[2] == "broken" or one[2] and not here[2] and not made[2]: faults.append(f"{name}: {here[2]}, was {one[2]}")
                for what in says(one, "mistake") - says(here, "mistake") - says(here, "unsure"):
                    if not is_open(what, name): faults.append(f"{name}: {what} isn't a mistake any more, {here[3]}")
                for what in says(here, "mistake") - says(one, "mistake") - says(one, "unsure"): faults.append(f"{name}: {what} is a mistake now")
                same += here == one; less += here != one
            wrong += len(faults)
            for name in {one.split(":")[0] for one in faults} if "SHOW" in os.environ else ():
                print(f"---- {file} {name}: {plain[0][name]}\n     now {made[0].get(name)}, loose {made[1]}, errors {made[2]}"); at = [one for one in re.finditer(rf"\b{re.escape(name.split('::')[-1])}\b", other)]
                for one in at[:2]: print(other[max(0, other.rfind("macro_rules", 0, one.start())) if other.count("\n", max(0, other.rfind("macro_rules", 0, one.start())), one.start()) < 9 else other.rfind("\n", 0, max(0, other.rfind("\n", 0, one.start()) - 1)):other.find("\n", one.end() + 60)])
            if faults:
                print(f"-- {os.path.basename(file)} {number}: " + "\n   ".join(faults[:6]))
                if os.environ.get("KEEP"): open(os.path.join(os.environ["KEEP"], f"made-{os.path.basename(file)[:-3]}-{seed}-{number}.rs"), "w").write(other)
    print(f"seed {seed}: {same + less} answers, {wrong} WRONG, {less} other ones, {skipped} didn't compile"); sys.exit(bool(wrong))
