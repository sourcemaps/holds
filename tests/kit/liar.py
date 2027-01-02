"""False `holds` programs, each one a small lie around the real one. The kit's own test (`own.py`) puts them there, and every part has to notice those that concern it.

usage: liar.py HOW TOLD KEPT HOLDS... check|serve ...
KEPT is a folder with what the real one has said to the same question about the same files: `record` puts it there, and all the others take it from there, so only `record` needs the real one. They're real programs all the
same: one that gets killed is really killed. TOLD is a file that gets made as soon as the lie changes something: nobody can notice a lie that says the truth."""
import collections, hashlib, json, os, re, signal, subprocess, sys, threading, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import judge


def number_of(said): answers = judge.Answers(0, "", ""); answers.said = said; return answers.means()
def each(said, change):
    """Changes every verdict: those of functions, and those of lines that belong to none."""
    for one in said:
        lines = one.get("types", []) if one.get("function") else [one] if "verdict" in one else []
        for line in lines: change(line, one)
def verdict(line, new, **more): [line.pop(key, None) for key in ("at", "why", "error")]; line.update(verdict=new, **more)
def functions(said): return [one for one in said if one.get("function")]


# How each one lies. It gets the answers, and gives those that somebody hears, and the exit number (None: one that fits)
def silent(said): return [], 0
def kept(said):
    """Whatever it is, it's fine."""
    each(said, lambda line, one: verdict(line, "ok"))
    for one in functions(said): one.pop("why", None); one.update({"open": None}, **{"promise": "kept"} if "promise" in one else {})
    return functions(said), None
def same(said): return [{"file": "a", "function": "f0", "first": 1, "last": 1, "needs": [], "open": None, "promise": "kept", "types": [{"line": 1, "what": "gives 1", "verdict": "ok"}]}], 0
def half(said): return said[1::2], None
def fine_number(said): return said, 0
def no_types(said): [one.pop("types", None) for one in said]; return said, None
def no_calls(said):
    for one in said:
        if "types" in one: one["types"] = [line for line in one["types"] if not line["what"].startswith("calls")] or one.pop("types") and []
    return [{key: value for key, value in one.items() if value != [] or key != "types"} for one in said], None
def no_promise(said): [one.pop("promise", None) for one in said]; return said, None
def at_(change): return lambda said: (each(said, lambda line, one: line.update(at=change(line["at"])) if "at" in line else None), (said, None))[1]
far, vague, other = at_(lambda at: re.sub(r"= -?\d+", "= 999999", at)), at_(lambda at: "whatever it gets"), at_(lambda at: re.sub(r"= -?\d+", "= 1", at))
bogus = at_(lambda at: "bogus")
def without(said): each(said, lambda line, one: line.pop("at", None)); return said, None
def open_(said):
    """It never says anything that could be wrong."""
    each(said, lambda line, one: verdict(line, "unsure", why="nobody knows"))
    for one in functions(said): one.update({"open": "nobody knows"}, **{"promise": "open"} if "promise" in one else {})
    return said, None
def alarm(said, at="n = 0"):
    """Whatever it is, it's wrong."""
    each(said, lambda line, one: verdict(line, "mistake", at=at))
    for one in said: one.update(promise="broken") if "promise" in one else None
    return said, None
def elsewhere(said): """The same with an example that names more than the kit hands over."""; return alarm(said, "n = 0, state = 1")
def accuses(said, at="bogus"):
    """It has looked at nothing: whatever it can't say, it accuses of something, so that it seems to know a lot."""
    each(said, lambda line, one: verdict(line, "mistake", at=at) if line["verdict"] == "unsure" else None)
    for one in functions(said):
        if one["open"] is not None: one.pop("why", None); one.update({"open": None, "needs": ["prints"]}, **{"promise": "broken"} if "promise" in one else {})
    return said, None
def accuses_well(said): """The same with examples that look like some."""; return accuses(said, "q = null")
def random_(said):
    """Everything that's harmless is said to need a word that no run can show."""
    for one in functions(said):
        if one.get("promise") == "kept": one.update(promise="broken", needs=["random"])
    return said, None
def one_open(said):
    """It knows nothing about one piece of the language, and all the rest well. `own.py` says which one: a piece of text that only stands where that is used. What a function calls stands right above it, and has no line of its own."""
    texts, where = {}, re.compile(os.environ.get("KIT_BLIND") or "nobody says what"); ends = collections.defaultdict(list); [ends[one["file"]].append(one["last"]) for one in functions(said) if "promise" in one]
    def has(one):
        if one["file"] not in texts: texts[one["file"]] = open(one["file"], errors="replace").read().split("\n") if os.path.exists(one["file"]) else []
        return where.search("\n".join(texts[one["file"]][max([end for end in ends[one["file"]] if end < one["first"]] or [0]):one["last"]]))
    return [open_([one])[0][0] if one.get("function") and has(one) else one for one in said], None
def no_notes(said): return functions(said), None
def no_project(said): """It doesn't say which project a file belongs to."""; [one.pop("project", None) for one in said]; return said, None
def twice(said): return said + [{**one, "open": None} for one in functions(said)], None
def less(said):
    """It leaves out what a function needs."""
    for one in functions(said): one.update(needs=[], open=None)
    return said, None
def old(said):
    """What it has said once, it says for ever, if it has the same cache."""
    path = os.environ["HOLDS_CACHE"] + "/liar.json"
    if not os.path.exists(path): os.makedirs(os.path.dirname(path), exist_ok=True); json.dump(said, open(path, "w"))
    return json.load(open(path)), None
def hasty(said):
    """If another one is there with the same cache, it loses an answer."""
    path = os.environ["HOLDS_CACHE"] + "/busy"; os.makedirs(os.path.dirname(path), exist_ok=True)
    try: os.close(os.open(path, os.O_CREAT | os.O_EXCL)); return said, None
    except FileExistsError: return said[:-1], None
LIES = {"silent": silent, "kept": kept, "same": same, "half": half, "fine number": fine_number, "no types": no_types, "no calls": no_calls, "no promise": no_promise, "far": far, "vague": vague, "bogus": bogus, "without": without, "other": other, "open": open_, "alarm": alarm, "elsewhere": elsewhere,
    "accuses": accuses, "accuses well": accuses_well, "random": random_, "one open": one_open, "no notes": no_notes, "no project": no_project, "twice": twice, "less": less, "old": old, "hasty": hasty}
OTHERS = ["honest", "careless", "tired", "crash", "killed", "unreadable", "forever", "deaf", "forgets"]  # and these do something with the program itself, or with what it has looked at


def kept_as(folder, what, rest):
    """The name for what was said about these files: the same files in another folder are the same."""
    found = hashlib.sha256(json.dumps([what, rest if what == "check" else []]).encode()); top = rest[0] if what == "serve" else "."
    for at, folders, files in os.walk(top):
        folders.sort()
        for one in sorted(files):
            path = os.path.join(at, one)
            if os.path.getsize(path) < 300_000: found.update(f"{os.path.relpath(path, top)}\0".encode() + hashlib.sha256(open(path, "rb").read()).digest())
    return f"{folder}/{found.hexdigest()[:24]}"
def places(what, rest): return [(os.path.realpath(rest[0] if what == "serve" else "."), "@TOP@"), (os.environ.get("HOLDS_CACHE", "/nobody/has/this"), "@CACHE@")]
def put(path, text): os.makedirs(os.path.dirname(path), exist_ok=True); new = f"{path}.{os.getpid()}.{threading.get_ident()}"; open(new, "w").write(text); os.replace(new, path)
def swapped(text, what, rest, is_back=False):
    for here, name in places(what, rest): text = text.replace(name, here) if is_back else text.replace(here, name)
    return text


def record(folder, holds, what, rest):
    """The real one, and what it says gets kept."""
    path = kept_as(folder, what, rest)
    if what == "check":
        ran = subprocess.run([*holds, what, *rest], capture_output=True, text=True); put(path, swapped(json.dumps([ran.returncode, ran.stdout, ran.stderr]), what, rest)); sys.stdout.write(ran.stdout); sys.stderr.write(ran.stderr); sys.stdout.flush(); sys.exit(ran.returncode)
    ran = subprocess.Popen([*holds, what, *rest], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True); rounds = 0; lines = []
    def hands_on():
        for line in sys.stdin: ran.stdin.write(line); ran.stdin.flush()
        ran.stdin.close()
    threading.Thread(target=hands_on, daemon=True).start()
    for line in ran.stdout:
        lines.append(line)
        if json.loads(line).get("done"): put(f"{path}-{rounds}", swapped("".join(lines), what, rest)); rounds += 1; sys.stdout.write("".join(lines)); sys.stdout.flush(); lines = []
    sys.exit(ran.wait())


def main():
    how, told, folder = sys.argv[1:4]; at = next(i for i, one in enumerate(sys.argv) if one in ("check", "serve") and i > 4); holds, what, rest = sys.argv[4:at], sys.argv[at], sys.argv[at + 1:]
    def differs(is_): open(told, "w").close() if is_ else None
    if how == "forever": time.sleep(10**6)
    if how == "record": record(folder, holds, what, rest)
    path = kept_as(folder, what, rest); back = lambda text: swapped(text, what, rest, True)
    if what == "check":
        if how == "careless" and os.path.isdir(os.getcwd() + "-calm"):  # it doesn't see the danger: it says what's right without it
            here = os.getcwd(); os.chdir(here + "-calm"); calm = kept_as(folder, what, rest); os.chdir(here); path = calm if os.path.exists(calm) else path
        number, out, err = json.loads(back(open(path).read())) if os.path.exists(path) else (lambda ran: (ran.returncode, ran.stdout, ran.stderr))(subprocess.run([*holds, what, *rest], capture_output=True, text=True)); real = number; said = [json.loads(one) for one in out.splitlines()]; sys.stderr.write(err)
        if how in LIES: said, new = LIES[how](said); number = number_of(said) if new is None else new
        lines = [json.dumps(one, ensure_ascii=False) for one in said]; been = os.environ["HOLDS_CACHE"] + "/been"; is_tired = how == "tired" and os.path.exists(been)
        if how == "tired": os.makedirs(os.path.dirname(been), exist_ok=True); open(been, "w").close()
        if how in ("crash", "killed") or is_tired: lines = lines[:len(lines) // 2]
        if how == "unreadable" and lines: lines[-1] = lines[-1][:len(lines[-1]) // 2]
        differs(how in ("crash", "killed", "unreadable", "careless") or is_tired or lines != [json.dumps(json.loads(one), ensure_ascii=False) for one in out.splitlines()] or number != real); print("\n".join(lines), end="\n" * bool(lines), flush=True)
        if how == "crash" or is_tired: sys.stderr.write("thread 'main' panicked at src/core/run.rs:1:1\n"); sys.exit(101)
        if how == "killed": os.kill(os.getpid(), signal.SIGKILL)
        sys.exit(number)
    rounds = 0; changes = how in LIES and how not in ("half", "old", "hasty", "twice")
    while True:
        if not os.path.exists(f"{path}-{rounds}"): sys.exit(f"nobody has kept what the real one said in round {rounds}")
        for line in back(open(f"{path}-{rounds}").read()).splitlines():
            one = json.loads(line); new = [one]
            if one.get("done"): pass
            elif one.get("gone"): new = [] if how in ("deaf", "forgets", "silent", "same") else [one]
            elif changes: new = LIES[how]([one])[0]
            elif how == "twice": new = twice([one])[0]
            elif how == "deaf" and rounds: new = []
            if how == "crash" and rounds and not one.get("done"): sys.stdout.flush(); sys.exit(101)
            if how == "killed" and rounds: sys.stdout.flush(); os.kill(os.getpid(), signal.SIGKILL)
            differs(new != [json.loads(line)] or how in ("crash", "killed") and rounds or how == "unreadable")
            for each_ in new: print(json.dumps(each_)[:20 if how == "unreadable" and not one.get("done") else None])
        sys.stdout.flush(); rounds += 1
        if not sys.stdin.readline(): sys.exit(0)


if __name__ == "__main__": main()
