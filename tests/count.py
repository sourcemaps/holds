"""Is every function of a file in the answer, whatever the build does with it? The text is read here in another way than in the program itself, so that both don't miss the same.
usage: count.py COMMAND FOLDER...     Each folder is a package. Every file of it that has a function is asked about, together with all others and by itself.
Ends with 1 if a function is missing that no line gives a reason for."""
import collections, json, os, re, subprocess, sys

TOKENS = re.compile(r"""//[^\n]*|/\*|(?:b|c)?"(?:\\.|[^"\\])*"|(?:br|cr|r)(\#*)".*?"\1|b?'(?:\\(?:x..|u\{[^}]*\}|.)|[^\\'])'|'\w+|(?:r\#)?\w+|->|=>|::|\s+|.""", re.S)
OPENS, CLOSES = "([{", ")]}"

def tokens(text):
    found, at, line = [], 0, 1
    while at < len(text):
        one = TOKENS.match(text, at); end = one.end()
        if one[0] == "/*":
            depth = 1
            while depth and end < len(text):
                step = 2 if text[end:end + 2] in ("/*", "*/") else 1
                depth += {"/*": 1, "*/": -1}.get(text[end:end + 2], 0); end += step
        elif not one[0].isspace() and not one[0].startswith("//"):
            found.append((one[0], line))
        line += text.count("\n", at, end); at = end
    return found

def functions(text):
    """The name and the line of everything with `fn NAME` and a body in `{ }`, except for what a macro would write."""
    all_ = tokens(text); word = lambda at: all_[at][0] if at < len(all_) else ""; at = 0; found = []
    def behind(at):
        depth = 0
        while at < len(all_):
            depth += (word(at) in OPENS) - (word(at) in CLOSES); at += 1
            if depth <= 0: break
        return at
    while at < len(all_):
        if word(at) == "macro_rules" and word(at + 1) == "!":
            at = behind(at + 3); continue
        if word(at) == "fn" and re.fullmatch(r"(r#)?[^\W\d]\w*", word(at + 1)):
            # its body is the first `{` that's in no brackets, also not in those of a type
            to, angles = at + 2, 0
            while to < len(all_) and not (angles <= 0 and word(to) in "{;}"):
                angles += (word(to) == "<") - (word(to) == ">"); to = behind(to) if word(to) in OPENS else to + 1
            if word(to) == "{": found.append((word(at + 1).removeprefix("r#"), all_[at][1]))
        at += 1
    return found

def answers(command, folder, files):
    ran = subprocess.run([command, "check", *files], cwd=folder, capture_output=True, text=True); all_ = [json.loads(one) for one in ran.stdout.splitlines()]
    return ran.returncode, all_

if __name__ == "__main__":
    command, count, missing = os.path.abspath(sys.argv[1]), collections.Counter(), []
    for folder in map(os.path.abspath, sys.argv[2:]):
        files = {}
        for top, folders, names in os.walk(folder):
            folders[:] = sorted(one for one in folders if one != "target" and one[0] != ".")
            for name in sorted(names):
                path = os.path.join(top, name)
                if name.endswith(".rs"): files[os.path.relpath(path, folder)] = functions(open(path, encoding="utf-8", errors="replace").read())
        files = {path: all_ for path, all_ in files.items() if all_}
        for asked in [list(files), *([one] for one in files)] if len(files) > 1 else [list(files)]:
            if not asked: continue
            number, said = answers(command, folder, asked); count["checks"] += 1
            there = collections.defaultdict(list)
            for one in said:
                path = os.path.relpath(os.path.join(folder, one["file"]), folder)
                # a workspace names its files from its own folder
                if path not in asked: path = next((each for each in asked if path.endswith("/" + each) or each.endswith("/" + path)), path)
                if one.get("function"): there[path].append((re.split(r"::|\.", re.sub(r":\d+$", "", one["function"]))[-1], one["first"], one["last"]))
                elif "error" in one and "verdict" not in one: there[path] = None
            for path in asked:
                if path not in there and not said: missing.append(f"{folder}: nothing at all about {path}, exit {number}"); continue
                if any(there.get(each, 0) is None for each in (path, "Cargo.toml")): count["files with an error"] += 1; continue
                left = list(there[path])
                for name, line in files[path]:
                    count["functions"] += 1
                    one = next((one for one in left if one[0] == name and one[1] <= line <= one[2]), None)
                    if one: left.remove(one)
                    else: missing.append(f"{folder}/{path}:{line}: {name}" + ("" if len(asked) > 1 else ", asked alone"))
    print("\n".join(missing)); print(f"{len(missing)} MISSING. " + ", ".join(f"{n} {what}" for what, n in count.items())); sys.exit(bool(missing))
