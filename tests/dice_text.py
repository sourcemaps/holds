"""The same program, written in another way: other spaces and lines, comments and texts that look like code or like a line of ours, all kinds of quotes. It has to get the same answers, at the right lines.
usage: dice_text.py HOLDS [FILE.rs.., tests/handed/*.rs] [-n how often each, 1] [-s seed]"""
import collections, glob, json, os, random, re, subprocess, sys, moment
args = sys.argv[1:]; take = lambda flag, usual: int(args.pop(args.index(flag) + 1)) if flag in args else usual
often, seed = take("-n", 1), take("-s", random.randrange(10**6)); args = [one for one in args if one not in ("-n", "-s")]; holds = os.path.abspath(args[0])
files = args[1:] or sorted(glob.glob(os.path.join(os.path.dirname(os.path.abspath(__file__)), "handed/*.rs"))); pick = random.Random(seed)
TOKEN = re.compile(r"""(?P<line>//[^\n]*)|(?P<block>/\*)|(?P<raw>\b(?:br|cr|r)(?P<fence>\#*)"(?s:.*?)"(?P=fence))|(?P<text>\b[bc]?"(?:[^"\\]|\\(?s:.))*"|"(?:[^"\\]|\\(?s:.))*")|(?P<letter>\bb?'(?:[^'\\\n]|\\(?:x..|u\{[^}]*\}|.))'|'(?:[^'\\\n]|\\(?:x..|u\{[^}]*\}|.))')
|(?P<life>'\w+)|(?P<word>(?:r\#)?\w+)|(?P<space>\s+)|(?P<other>.)""", re.X)
SMALL = [" ", "  ", "\t", "\n", "\n", "\n    ", " /* ' */ ", " /* \" */ ", "/**/", " /* a /* nested \" */ fn x(a: u8) { */ ", " // it's\n", " // \" { ( /*\n", " /* } */ ", "/***/", "\r\n", " // größe: 1..=3 →\n", " /* holding: 3 */ ", " // r#\"\n"]
ITEMS = ["const _: &str = \"/* holds: 1..=3 */ fn f(a: u8) {\";", "const _: &[u8] = br##\"\"# // holds: nothing\n\"##;", "const _: char = '\"';", "const _: (u8, char) = (b'\\'', '\\\\');", "const _: &str = r\"\\\";", "const _: &str = \"\\\n   // holds: nothing \\\" \\\\\";", "/// ```\n/// fn x(a: u8 /* no */) {}\n/// ```\npub type Odd<'a> = &'a str;",
         "macro_rules! odd { ($a:tt, $($b:lifetime)?) => {}; (holds: $x:expr) => { fn g() {} } }", "#[doc = \"// holds: random\"] pub struct Odd2;", "const _: fn() = { fn inner<'r, 'b>(_: &'r u8, _: &'b u8) {} || {} };", "const _: &std::ffi::CStr = c\"fn f() { \\\" \";", "/** } \" ' */ pub enum Odd3 {}"]


def tokens(text):
    at = 0
    while at < len(text):
        found = TOKEN.match(text, at); end = found.end()
        if found.lastgroup == "block" or found["block"]:
            depth, end = 1, at + 2
            while depth: near = re.compile(r"/\*|\*/").search(text, end); depth += 1 if near[0] == "/*" else -1; end = near.end()
        kind = next(kind for kind in ("line", "block", "raw", "text", "letter", "life", "word", "space", "other") if found[kind] is not None)
        yield kind, text[at:end]; at = end


def changed(text):
    """The other text, and where each old line has gone."""
    all = list(tokens(text)); out, line, new, where, depth = [], 1, 1, collections.defaultdict(set), 0; often = pick.choice([.02, .1, .4])
    def put(one):
        nonlocal new; out.append(one); new += one.count("\n")
    # Lines of ours belong to what stands beside them, so their surroundings stay as they are
    ours = [kind in ("line", "block") and re.match(r"/[/*]+[!\s]*holds", one) is not None for kind, one in all]; odd = False; is_attribute = 0
    for at, (kind, one) in enumerate(all):
        near = any(ours[max(0, at - 4):at + 5]) or any("macro_rules" in each[1] for each in all[max(0, at - 6):at]) or any(kind == "line" for kind, _ in all[max(0, at - 1):at])
        beside = [each[1] for each in all[max(0, at - 1):at + 1]]
        is_joined = len(beside) == 2 and (all[at - 1][0] == all[at][0] == "other" or all[at - 1][0] in ("other", "life") and beside[0] in "#$'!" or beside[1] in "!#'" or re.fullmatch(r"[\d_]\w*", beside[0]) or re.fullmatch(r"[\d_]\w*", beside[1]) and beside[0] == ".")
        before = "".join(out[-3:])
        if not near and not is_joined and pick.random() < often and at: put(pick.choice(SMALL))
        if kind == "space" and not near and pick.random() < often and "\n" not in one: put(pick.choice([one * 2, "\n", " \n "])); continue
        where[line].add(new); put(one)
        for _ in range(one.count("\n")): line += 1; where[line].add(new)
        if kind == "other": depth += {"{": 1, "(": 1, "[": 1, "}": -1, ")": -1, "]": -1}.get(one, 0)
        if depth == 0 and one == "}" and pick.random() < .15 and re.match(r"\s*\n(pub |fn |$)", "".join(each[1] for each in all[at + 1:at + 5])): put("\n" + pick.choice(ITEMS[:6] + ITEMS[7:8] + ITEMS[9:11]) + "\n")
    return "".join(out), where


def asked(path, cache):
    ran = subprocess.run([holds, "check", "--json", path], capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": cache}); found, count = [], collections.Counter()
    for one in map(json.loads, ran.stdout.splitlines()):
        name = re.sub(r":\d+$", "", one.get("function") or "value " + str(one.get("name"))); count[name] += 1
        calls = [(each["line"], each["what"], each["verdict"]) for each in one.get("types", []) + ([one] if one.get("what") else [])]
        found.append(((name, count[name]), (one["needs"] if "needs" in one else None, one.get("open"), one.get("promise"), one.get("error") if one.get("function") is None and not one.get("what") else None), calls))
    return found


plain = lambda one: re.sub(r"\s", "", str(one))
WORST = ["mistake", "unsure", "ok"]
with moment.folder("text") as top:
    wrong = same = skipped = careful = 0
    for file in files:
        text = open(file).read()
        for turn in range(often):
            other, where = changed(text); one, two = f"{top}/a.rs", f"{top}/b.rs"; open(one, "w", newline="").write(text); open(two, "w", newline="").write(other)
            made = subprocess.run(["rustc", "--edition", "2021", "--crate-type=lib", "--emit=metadata", "-Awarnings", "-o", top + "/x.rmeta", two], capture_output=True, text=True)
            if made.returncode:
                skipped += 1
                if skipped < 3: print(f"{file} doesn't compile any more: {made.stderr[:500]}")
                continue
            old, new = asked(one, top + "/cache"), asked(two, top + "/cache"); theirs = {name: (what, calls) for name, what, calls in new}; bad = []
            # A value in another one answers under its own name as soon as it has its own line
            is_blank = any("has an empty line below it" in str(what[3]) for _, what, _ in new)
            values = [each for name, _, calls in new for each in calls]
            for name, what, calls in old:
                is_value = name[0].startswith("value ")
                if is_value: theirs[name] = (what, values)
                if name not in theirs and "::" in name[0]: continue  # two in one line had to be told apart
                if name not in theirs: bad.append(f"{name}: no answer"); continue
                # `pub \n static` hides from `LazyLock` that nobody changes it, and a blank line can come between a line of ours and its function
                is_careful = [plain(one) for one in what[:2]] == [plain(one) for one in theirs[name][0][:2]] and is_blank or str(theirs[name][0][1]).startswith("calls a function from a place")
                # Which of several reasons is said for being open may hang on the lines
                if plain(theirs[name][0]) != plain(what) and not is_careful and not (theirs[name][0][1] and what[1] and [plain(one) for one in theirs[name][0][::2]] == [plain(one) for one in what[::2]]): bad.append(f"{name}: {what} -> {theirs[name][0]}")
                left = list(theirs[name][1])
                for line, about, verdict in calls:
                    mine = [each for each in left if each[0] in where[line] and each[1] == about]
                    mine = mine or [each for each in values if each[0] in where[line] and each[1] == about]
                    if verdict == "unsure" and any(each[2] == "mistake" for each in mine): continue  # in lines of their own, more gets decided
                    if mine and verdict != "unsure" and min(WORST.index(each[2]) for each in mine) == 1: careful += 1; continue
                    # Two constants in one line give whoever uses them an `ok`, too. In lines of their own they only answer for themselves, and there it's still said
                    if not mine and verdict == "ok" and any(each[1] == about and each[2] != "ok" for name, _, its in new if name[0].startswith("value ") for each in its): careful += 1; continue
                    if not mine and is_blank and about.startswith("gives") or is_value and any(each[2] == verdict for each in mine): continue
                    if not mine or min(WORST.index(each[2]) for each in mine) != WORST.index(verdict): bad.append(f"{name} line {line} {about}: {verdict} -> {mine}, at {sorted(where[line])}")
            new, old = ([one for one in all if one[0][0] != "_::inner" and not one[0][0].startswith("value ")] for all in (new, old))
            if len(new) != len(old): bad.append(f"{len(old)} -> {len(new)} answers: {[one[0] for one in new if one[0] not in {each[0] for each in old}][:4]}")
            wrong += len(bad); same += len(old)
            if bad: print(f"{file} turn {turn}:", *bad[:5], sep="\n   "); keep = os.environ.get("KEEP"); keep and open(f"{keep}/{os.path.basename(file)}", "w", newline="").write(other)
print(f"seed {seed}: {same} answers, {wrong} WRONG, {careful} more careful, {skipped} didn't compile"); sys.exit(bool(wrong))
