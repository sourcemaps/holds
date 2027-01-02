"""The kit's own report card: of the faults that `holds` can really have, how many would the kit notice? No liar that somebody has thought up, but the real `holds` with one of its checks taken out (`taken.py`).

usage: card.py plant into=FOLDER                          makes the copy in which each check can be taken out. Once for all languages and all kits, about six minutes
       card.py LANGUAGE into=FOLDER [minutes=4] [workers=4]   works on the card, like a long run of the kit: start it again until nothing is left, and several at once if the machine has room
       card.py LANGUAGE into=FOLDER short=1               only what a short run notices, in a third of the time. Say `short=1` with `says=` too
       card.py LANGUAGE says=FOLDER [all=1] [keep=1]      the two numbers, and what the kit misses, by kind. `keep=1` puts the short text into `cards/`, where `kit.py LANGUAGE judge=` shows it
       card.py LANGUAGE into=FOLDER rates=1               when nothing is left: how many chances it takes until such a fault shows, so that the kit's marks can ask for so many. Start it again until nothing is left here either
       card.py LANGUAGE into=FOLDER without=NUMBER        what changes in the language's own tests without this one check
And the sizes: chance=120 repairs=120 rows=50 seed=1. Another seed chooses other checks. Whoever has looked at the list of what's missed and then changed the kit needs one: on the old ones the kit looks better than it is.
`KIT=` names the folder of another kit, such as an older one, and `name=` keeps its marks apart from those of this one. `ROOT=` says where the language's own tests are, if this file lies somewhere else.

How it goes:
1. Each of the language's own tests (`OWN_TESTS`) gets checked once, and the program writes down which checks it got to.
2. Checks get chosen by chance among those: some of the language's part, some of the core, and some lines of the tables about the library. And some of those that came with the repairs after the reviews, because without them
   a fault is back that `holds` really had. Then the same tests run without each one. It counts if an answer claims more than before: `kept` where it was open or broken, `ok` where it was unsure or a mistake, a need that's gone. What makes no difference
   there, or only leaves more open, is no fault that anybody knows a program for. If there's just no answer any more, that's nothing to measure a kit with either: whoever asks anything notices it.
3. The kit runs without each one that counts, with its own programs, which know nothing of those tests. It has noticed if there's something WRONG that isn't wrong otherwise. BLIND doesn't count. Each one is gone alone, because with several gone at once
   one hides the other: with eight at once C's kit seemed to notice an eighth less.
What's in `serve` and `eight` isn't measured here: those compare answers with each other, and these faults are in all of them."""
import collections, concurrent.futures, contextlib, importlib, json, math, os, re, shutil, signal, subprocess, sys, tempfile, time
KIT = os.path.abspath(os.environ.get("KIT", os.path.dirname(os.path.abspath(__file__)))); HERE = os.path.dirname(os.path.abspath(__file__)); ROOT = os.environ.get("ROOT", os.path.dirname(os.path.dirname(HERE)))
sys.path[:0] = [KIT, KIT + "/lang"] + [HERE] * (KIT != HERE)
import base, judge, own, taken

ASKS = ["cases", "everyday", "holes", "hooks", "library", "numbers", "memory", "ways", "dice", "torn"]  # an older kit may not have all of them
# Where a language's own tests lie: `*.c` are files that stand alone, and `folder/` are projects. A new language says it in its own file
OWN_TESTS = {"c": ["src/lang/c/cases/*.c", "src/lang/c/cases/*/", "examples/c/*/"], "rust": ["tests/handed/*.rs", "tests/handed/*/", "tests/programs/*/", "tests/gaps/*/", "examples/rust/*/"], "java": ["src/lang/java/truth/*/", "examples/java/*/"],
    "dotnet": ["src/lang/dotnet/tests/*.fs", "src/lang/dotnet/tests/*/", "examples/dotnet/*/"]}
# What came after these tags was a repair of something that a review had found. A new language has both in its own file
REPAIRED = {"c": "c-ready-9", "rust": "rust-ready-7", "java": "java-ready-5", "dotnet": "dotnet-ready-7", "core": "core-ready-6"}
SIZES = {"chance": 120, "repairs": 120, "rows": 50, "seed": 1}
RATED, MOST_RATED = {"dice": 16, "numbers": 6, "memory": 6, "ways": 5}, 24  # `rates`: so many units of these parts, and at most so many checks
DRIVES = re.compile(r"Command::new|keep_text|kept_text")  # a file that makes what's kept: without one of its checks, nothing that's kept may be used by others
MOST_TESTS = 6  # a check that runs in many tests gets tried in so many of them


ORDER = "ways", "library", "numbers", "memory", "dice", "hooks"  # in a long run, the parts that notice the most per unit go first, so that a card that isn't done yet says nearly all
def items(language, name):
    """The language's own tests: [(the folder, what gets asked about in there)]."""
    import glob
    found = []
    for one in getattr(language, "OWN_TESTS", OWN_TESTS.get(name, [])):
        for path in sorted(glob.glob(f"{ROOT}/{one}")): path = os.path.relpath(path, ROOT); found.append((os.path.dirname(path), os.path.basename(path)) if not one.endswith("/") else (path.rstrip("/"), "."))
    return found


def answers_of(out):
    """{(the file, the function): what's said about it}. What's said twice, for two projects, counts as the more careful one."""
    found = {}
    for line in out.splitlines():
        with contextlib.suppress(ValueError, KeyError, TypeError):
            one = json.loads(line)
            if "project" in one: one["project"] = one["project"].split("/tests/", 1)[-1]  # the folder above is another one each time
            if one.get("function"): found.setdefault((one.get("project") or "", one["file"], one["function"], one["first"]), []).append({"needs": one["needs"], "open": bool(one["open"]), "promise": one.get("promise"), "lines": [(each["line"], each["what"], each["verdict"]) for each in one.get("types", [])]})
            elif "verdict" in one: found.setdefault((one.get("project") or "", one["file"], f"line {one['line']}", one["line"]), []).append({"needs": [], "open": False, "promise": None, "lines": [(one["line"], one.get("what", ""), one["verdict"])]})
            elif "error" in one: found.setdefault(("", one["file"], None, 0), []).append({})
    return found


SILENT = "silent: "
def says_more(before, now):
    """Where does it claim something now that it didn't claim before, or say nothing any more? [(where, what)]. A file that has an error now says at least that."""
    found = []
    for where, old in before.items():
        if where[2] is None or ("", where[1], None, 0) in now and ("", where[1], None, 0) not in before: continue
        new = now.get(where)
        if new is None: found.append((where, SILENT + "no answer any more")); continue
        for a, b in zip(old, new):
            if a["open"] and not b["open"]: found.append((where, "open, and now it needs " + (" ".join(b["needs"]) or "nothing")))
            elif not b["open"] and (gone := [one for one in a["needs"] if one not in b["needs"]]): found.append((where, f"needs {' '.join(gone)} no more"))
            if a["promise"] in ("open", "broken") and b["promise"] == "kept": found.append((where, f"{a['promise']}, and now kept"))
            elif a["promise"] and not b["promise"]: found.append((where, SILENT + "no promise any more"))
            there = collections.Counter((line, what, verdict) for line, what, verdict in b["lines"])
            for line, what, verdict in a["lines"]:
                if verdict != "ok" and there[line, what, "ok"]: found.append((where, f"{what}: {verdict}, and now ok"))
                elif not any(one[:2] == (line, what) for one in there): found.append((where, f"{SILENT}nothing about {what} any more"))
    return found


FAMILIES = {}
def families(rows):
    """{a row of a table: its family}. Rust and .NET have a function for each type that uses it, and then each has a row of its own, often with a name out of the program that gets checked. Nobody else's program could ever get to that one,
    so all of a family go in and out together."""
    left = [one for one in rows if one not in FAMILIES]; names = sorted({name for one in left for name in re.findall(r"_R\w+", one)}) if shutil.which("c++filt") else []
    said = dict(zip(names, subprocess.run(["c++filt", "--format=rust"], input="\n".join(names), capture_output=True, text=True).stdout.splitlines())) if names else {}
    for one in left: FAMILIES[one] = bare(re.sub(r"_R\w+", lambda name: said.get(name[0], name[0]), one)) if ":" in one else one
    return {one: FAMILIES[one] for one in rows}
def bare(name):
    """A name without the types it was made for: `std::sync::mpsc::Sender<u8>::send` is `std::sync::mpsc::Sender::send`. And without the place in one program that stands behind some names."""
    out, deep = "", 0
    for at, letter in enumerate(name):
        if letter == "<" and (deep or at and (name[at - 1].isalnum() or name[at - 1] in "_:}]") and not re.search(r"(^|[^:]):$", name[:at])): out = out.removesuffix("::") if not deep else out; deep += 1
        elif letter == ">" and deep and name[at - 1] != "-": deep -= 1
        elif not deep: out += letter
    out = re.sub(r" \d+\.\d+$", "", re.sub(r"\[[0-9a-f]{8,}\]", "", out)); return re.sub(r"\(.*\)\S*", "", out) if "!" in out and "::" in out else out  # what a function of .NET takes and gives names the types again


class Card:
    """A folder with everything that's known so far. Many work on it at once: each one takes what nobody has taken, and writes down what it has found."""
    def __init__(self, into, name, kit, sizes):
        self.into, self.name, self.kit, self.sizes = os.path.abspath(into), name, kit, sizes; self.language = importlib.import_module(name); self.top = f"{self.into}/card-{name}"; self.own = self.top + f"/seed-{sizes['seed']}" * (sizes["seed"] != 1); self.marks = f"{self.own}/{kit}"; os.makedirs(self.marks, exist_ok=True)  # another seed chooses other checks, and what each test gets to stays
        if not os.path.exists(self.into + "/sites.json"): raise base.Wrong(f"there's no copy in {into}. `card.py plant into={into}` makes one")
        self.sites = {str(one["number"]): one for one in json.load(open(self.into + "/sites.json"))}; self.program = self.into + "/dist/holds"; self.taken = None; self.drives = {}
    def path(self, *what): return "/".join([self.top if what[0] in ("look", "repaired") else self.own, *[re.sub(r"[^\w.-]", "_", str(one)) for one in what]])
    def read(self, *what): return json.load(open(self.path(*what) + ".json")) if os.path.exists(self.path(*what) + ".json") else None
    def write(self, value, *what): path = self.path(*what) + ".json"; os.makedirs(os.path.dirname(path), exist_ok=True); open(f"{path}.{os.getpid()}", "w").write(json.dumps(value, ensure_ascii=False)); os.replace(f"{path}.{os.getpid()}", path)
    def take(self, *what):
        """Mine now, unless somebody has it, or had it and is done. Whoever was killed in the middle loses it after ten minutes."""
        path = self.path(*what) + ".taken"; os.makedirs(os.path.dirname(path), exist_ok=True)
        if os.path.exists(path[:-6] + ".json"): return False
        with contextlib.suppress(FileNotFoundError):
            if time.time() - os.stat(path).st_mtime > 600: os.remove(path)
        try: os.close(os.open(path, os.O_CREAT | os.O_EXCL)); self.taken = path; return True
        except FileExistsError: return False
    def give_back(self):
        if self.taken and os.path.exists(self.taken): os.remove(self.taken)
        self.taken = None
    def command(self, without=None, seen=None, seconds=100): return ["env", *["HOLDS_TAKEN=" + "\n".join(without or [])] * (without is not None), *[f"HOLDS_SEEN={seen}"] * (seen is not None), "timeout", "-k", "5", str(seconds), self.program]
    def seen(self, known): return {*families(known["seen"]).values()}
    def members(self, numbers, known): return [one for one, family in families(known["seen"]).items() if family in numbers] or [*numbers]
    def is_driver(self, number):
        file = self.sites[number]["file"] if number in self.sites else ""
        if file not in self.drives: self.drives[file] = bool(file and DRIVES.search(open(f"{self.into}/{file}").read()))
        return self.drives[file]

    # 1. What each test gets to
    def look(self, top, item):
        folder, what = item; seen = f"{top}/seen"
        if os.path.exists(seen): os.remove(seen)
        here = self.at(top, folder); ask = lambda command: base.call([*command, "check", "--json", what], 200, cwd=here, env={"HOLDS_CACHE": self.cache(top)})
        number, out, err = ask(self.command(seen=seen)); again = ask(self.command(without=["nothing"]))[1]; one, two = answers_of(out), answers_of(again)
        self.write({"item": item, "number": number, "answers": [[*where, one[where]] for where in one if one[where] == two.get(where)], "seen": sorted({*open(seen).read().split("\n")} - {""}) if os.path.exists(seen) else []}, "look", *item)
    def at(self, top, folder):
        """The tests in a folder of their own: `holds` must not find anything else around them."""
        here = f"{top}/tests/{folder.replace('/', '_')}"
        if not os.path.exists(here): shutil.copytree(f"{ROOT}/{folder}", here, symlinks=True)
        return here
    def cache(self, top): return f"{top}/cache"

    # 2. Which of them count
    def chosen(self):
        """{the check: why it's in}. By chance, but the same each time: `repair`: it came after a review, `chance`: any of the language's part, `core`: any of the core, `row`: what the tables say about one function of the library."""
        if (found := self.read("chosen")) is not None: return found
        seen = {number for item in items(self.language, self.name) for number in self.seen(self.read("look", *item))}; pick = base.dice(self.sizes["seed"], "card", self.name); found = {}
        def some(what, all_, many): found.update({one: found.get(one, what) for one in pick.sample(all_, min(many, len(all_)))})
        here = sorted((one for one in seen if one in self.sites), key=int); of = lambda area: [one for one in here if self.sites[one]["area"] == area]
        some("chance", of(self.name), self.sizes["chance"]); some("core", of("core"), self.sizes["chance"]); some("row", sorted(one for one in seen if ":" in one), self.sizes["rows"])
        late = self.repaired(); some("repair", [one for one in of(self.name) if one in late and one not in found], self.sizes["repairs"]); some("repair in the core", [one for one in of("core") if one in late and one not in found], self.sizes["repairs"])
        self.write(found, "chosen"); self.write({"reached": len(here), "in the language": len(of(self.name)), "in the core": len(of("core")), "rows": len([one for one in seen if ":" in one]), "came with repairs": len([one for one in here if one in late]), "all in the language": sum(one["area"] == self.name for one in self.sites.values()), "all in the core": sum(one["area"] == "core" for one in self.sites.values())}, "counts"); return found
    def repaired(self):
        """The checks in lines that came after the first review that found many faults: {the check: the first line of what was written about that change}."""
        if (found := self.read("repaired")) is not None: return found
        found, tags = {}, {**REPAIRED, **{self.name: one for one in [getattr(self.language, "REPAIRED", None)] if one}}
        for area in (self.name, "core"):
            files = collections.defaultdict(list); [files[one["file"]].append((number, one["line"])) for number, one in self.sites.items() if one["area"] == area]
            if subprocess.run(["git", "rev-parse", "-q", "--verify", tags.get(area, "-")], cwd=ROOT, capture_output=True).returncode: continue
            for file, all_ in files.items():
                ran = subprocess.run(["git", "blame", "-s", "--porcelain", f"{tags[area]}..HEAD", "--", file], cwd=ROOT, capture_output=True, text=True, errors="replace").stdout; lines, words, edge, now = {}, {}, set(), None
                for line in ran.splitlines():
                    if one := re.match(r"([0-9a-f]{40}) \d+ (\d+)", line): now = one[1]; lines[int(one[2])] = now
                    elif line.startswith("summary "): words[now] = line[8:]
                    elif line == "boundary": edge.add(now)
                found.update({number: words[lines[line]] for number, line in all_ if lines.get(line) and lines[line] not in edge})
        self.write(found, "repaired"); return found
    def matters(self, top, number, tests=None):
        """Runs the tests without this check, those first that get to the fewest others."""
        where = tests or sorted((one for one in map(lambda item: self.read("look", *item), items(self.language, self.name)) if number in self.seen(one)), key=lambda one: (len(one["seen"]), one["item"])); pick = base.dice(self.sizes["seed"], "tests", number); rest = where[MOST_TESTS // 2:]
        found, begun = [], time.monotonic()
        for one in where[:MOST_TESTS // 2] + pick.sample(rest, min(len(rest), MOST_TESTS - MOST_TESTS // 2)):
            folder, what = one["item"]; cache = self.cache(top)
            if self.is_driver(number): cache = f"{top}/own"; shutil.rmtree(cache, ignore_errors=True)
            ended, out, err = base.call([*self.command(self.members([number], one), seconds=60), "check", "--json", what], 120, cwd=self.at(top, folder), env={"HOLDS_CACHE": cache}); before = {tuple(each[:4]): each[4] for each in one["answers"]}
            if ended in (124, 137, None): found.append([f"{folder}/{what}", "", SILENT + "it never ends"]); break
            found += [[f"{folder}/{what}", f"{where[1]} {where[2]}", how] for where, how in says_more(before, answers_of(out))]
            if time.monotonic() > begun + 20 and any(not each[2].startswith(SILENT) for each in found): break  # some get very slow without a check, and it's known already that it counts
        return found

    # 3. What the kit makes of it
    def units(self, is_long):
        sizes = {one: getattr(self.language, "LONG" if is_long else "SHORT", {}).get(one, both[is_long]) for one, both in importlib.import_module("kit").SIZES.items()}; seed = self.sizes["seed"]
        return [(part, unit, made) for part in ASKS if part in own.EVERY for made in [own.EVERY[part](self.language, self.name, seed, sizes)] for unit in made.units()]
    def noticed(self): return {one[:-5]: json.load(open(f"{self.marks}/noticed/{one}")) for one in os.listdir(self.marks + "/noticed") if one.endswith(".json")} if os.path.isdir(self.marks + "/noticed") else {}
    def try_out(self, top, part, unit, made, wanted, end):
        """One unit of the kit: built once, and then asked about with some of these checks gone. What was wrong anyway doesn't count."""
        place = [self.kit, "units", f"{part} {unit}"]; known = self.read(*place) or {}; here = f"{top}/unit"; cache = here + "-cache"; seen = f"{top}/unit-seen"
        try:
            whole = made.make(unit, here)
            if not known: begun = time.monotonic(); first = whole.tally(self.command(seen=seen), cache); known = {"wrong": sorted(first["wrong"]), "seen": sorted({*open(seen).read().split("\n")} - {""}), "tried": {}, "seconds": time.monotonic() - begun}; os.remove(seen)
            seconds = min(60, 10 + int(3 * known["seconds"])); there = self.seen(known); left = [one for one in wanted if one in there and one not in known["tried"]]
            def asked(some):
                own_ = f"{here}-own" if any(map(self.is_driver, some)) else cache
                try: return [one for one in whole.tally(self.command(self.members(some, known), seconds=seconds), own_)["wrong"] if one not in known["wrong"]]
                except base.Wrong as why: known.setdefault("bad", {})[" ".join(some)] = str(why)[:300]; return None
                finally:
                    if own_ != cache: shutil.rmtree(own_, ignore_errors=True)
                    with contextlib.suppress(FileNotFoundError, TypeError): os.utime(self.taken)
            for one in left:  # each alone: with two gone at once the second one often hides what the first one would have shown
                if time.monotonic() > end: break
                if os.path.exists(f"{self.marks}/noticed/{self.file(one)}.json"): continue
                new = asked([one]); new = new and [each for each in asked([one]) or [] if each in new]  # twice, because what depends on the time of day is no proof
                known["tried"][one] = len(new or []); self.write(known, *place)  # whoever gets stopped has done that much
                if new: self.write({"number": one, "by": f"{part} {unit}", "what": new[0][:600]}, self.kit, "noticed", self.file(one))
            self.write(known, *place)
        finally: [shutil.rmtree(one, ignore_errors=True) for one in (here, cache)]
        return known
    def file(self, number): return re.sub(r"[^\w.-]", "_", number)

    def stage(self):
        """What's still to do: (which step, [(a name, how)])."""
        if left := [item for item in items(self.language, self.name) if self.read("look", *item) is None]: return 1, left
        if left := [number for number in self.chosen() if self.read("matters", number) is None]: return 2, left
        counts = self.counts(False); noticed = self.noticed(); left = []
        for is_long in False, True:
            for part, unit, made in self.units(is_long):
                known = self.read(self.kit, "units", f"{part} {unit}"); wanted = [one for one in counts if self.file(one) not in noticed]
                if known is None or any(one in there and one not in known["tried"] for there in [self.seen(known)] for one in wanted): left.append((part, unit, made))
            if left: return (4, sorted(left, key=lambda one: ORDER.index(one[0]) if one[0] in ORDER else len(ORDER))) if is_long else (3, left)
        return 5, []
    def counts(self, is_silent=None):
        """Those without which an answer in the language's own tests claims more, or is gone. `is_silent`: only the ones where it's just gone, or only the others."""
        return [number for number in self.chosen() if (found := self.read("matters", number)) and is_silent in (None, all(one[2].startswith(SILENT) for one in found))]
    def rate(self, top, part, unit, made, end):
        """One unit without each check alone that the kit notices anywhere: how many wrong answers, and how many chances."""
        place = [self.kit, "rates", f"{part} {unit}"]; known = self.read(*place) or {"tried": {}}; here = f"{top}/rate"; cache = here + "-cache"; seen = f"{top}/rate-seen"
        try:
            whole = made.make(unit, here)
            if "seen" not in known: known["usual"] = whole.rated(self.command(seen=seen), cache); known["seen"] = sorted({*open(seen).read().split("\n")} - {""}); os.remove(seen)
            there = self.seen(known)
            for one in self.rated():
                if one in known["tried"] or time.monotonic() > end: continue
                known["tried"][one] = {piece: n for piece, n in whole.rated(self.command(self.members([one], known)), cache).items() if n[0]} if one in there and not self.is_driver(one) else {}; self.write(known, *place)
                with contextlib.suppress(FileNotFoundError, TypeError): os.utime(self.taken)
            self.write(known, *place)
        finally: [shutil.rmtree(one, ignore_errors=True) for one in (here, cache)]
    def rated(self): all_ = sorted(one["number"] for one in self.noticed().values()); return sorted(base.dice(self.sizes["seed"], "rates").sample(all_, min(MOST_RATED, len(all_))))
    def unrated(self): wanted = {*self.rated()}; return [(part, unit, made) for part, unit, made in self.units(True) if part in RATED and unit.isdigit() and int(unit) < RATED[part] and not wanted <= {*(self.read(self.kit, "rates", f"{part} {unit}") or {"tried": {}})["tried"]}]
    def work_on_rates(self, end, say):
        with base.folder() as top:
            while time.monotonic() < end and (left := self.unrated()):
                did = 0
                for part, unit, made in left:
                    if time.monotonic() > end: return
                    if not self.take(self.kit, "at", f"rates {part} {unit}"): continue
                    begun = time.monotonic(); did += 1
                    try: self.rate(top, part, unit, made, end); say(f"rates, {part} {unit}: {time.monotonic() - begun:.0f} s")
                    finally: self.give_back()
                if not did: time.sleep(3)
    def says_rates(self):
        """For each part: how many chances it takes until 95 of 100 such faults have shown, for the middle one and for nine of ten of those that show there at all. For the whole, and for the piece of the language where it shows best."""
        out = []
        for part, many in RATED.items():
            sums = collections.defaultdict(lambda: collections.defaultdict(lambda: [0, 0])); units = [known for unit in range(many) if (known := self.read(self.kit, "rates", f"{part} {unit}"))]
            for known in units:
                for one, pieces in known["tried"].items():
                    for piece, (wrong, n) in known["usual"].items(): got = pieces.get(piece, (wrong, n)); add = sums[one][piece]; add[0] += max(0, got[0] - wrong); add[1] += n
            needs = lambda wrong, n: math.log(.05) / math.log(1 - min(.95, wrong / max(n, wrong, 1)))
            whole = sorted(needs(*all_["all"]) for all_ in sums.values() if all_["all"][0]); best = sorted(min(needs(*n) for piece, n in all_.items() if n[0] > 1 or len(all_) == 1) for all_ in sums.values() if all_["all"][0] > 1)
            said = lambda all_: f"{all_[len(all_) // 2]:.0f} for the middle one, {all_[min(len(all_) - 1, len(all_) * 9 // 10)]:.0f} for nine of ten" if all_ else "nobody knows"
            if units: out.append(f"     {part}: {len(whole)} of {len(sums)} show there. Chances that it takes: {said(whole)}" + f"; in the piece of the language where it shows best: {said(best)}" * (part == "dice"))
        return ["  How many chances it takes until 95 of 100 such faults have shown, among those that the kit notices anywhere:", *out] * bool(out)
    def work(self, end, say):
        with base.folder() as top:
            while time.monotonic() < end:
                step, left = self.stage(); did = 0
                if step == 5 or step == 4 and self.is_short: return
                for one in left:
                    if time.monotonic() > end: return
                    what = ["look", *one] if step == 1 else ["matters", one] if step == 2 else [self.kit, "at", f"{one[0]} {one[1]}"]
                    if not self.take(*what): continue
                    begun = time.monotonic(); did += 1
                    try:
                        if step == 1: self.look(top, one); say(f"looked at {'/'.join(one)}: {time.monotonic() - begun:.1f} s")
                        elif step == 2: found = self.matters(top, one); self.write(found, *what); say(f"without {one}: {len(found)} answers say more, {time.monotonic() - begun:.1f} s")
                        else: known = self.try_out(top, *one, self.counts(False), end); say(f"{one[0]} {one[1]}: {len(known['tried'])} tried, {sum(map(bool, known['tried'].values()))} noticed, {time.monotonic() - begun:.0f} s")
                    finally: self.give_back()
                if not did: time.sleep(3)  # the others have all that's left of this step

    def says(self, is_all):
        chosen, counts, noticed, late = self.chosen(), self.counts(False), self.noticed(), self.repaired(); short = {f"{part} {unit}" for part, unit, _ in self.units(False)}; step, left = self.stage(); there = self.read("counts"); out = []
        said = lambda all_: (lambda found, quick: f"{len(quick)} of {len(all_)} ({100 * len(quick) // max(1, len(all_))} %) in a short run" if self.is_short else f"{len(found)} of {len(all_)} ({100 * len(found) // max(1, len(all_))} %), and {len(quick)} ({100 * len(quick) // max(1, len(all_))} %) in a short run")([one for one in all_ if self.file(one) in noticed], [one for one in all_ if self.file(one) in noticed and noticed[self.file(one)]["by"] in short])
        out.append(f"{self.name}, the kit `{self.kit}`" + (", only with short runs" if self.is_short and step > 3 else f": NOT DONE YET, step {step}, {len(left)} left" + f" of {len(self.units(True))}, so the long run notices at least this much" * (step == 4) if step != 5 else "")); out.append(f"  what it's chosen from, because the language's own tests get there: {there['in the language']} of {there['all in the language']} checks in the language's part, {there['in the core']} of {there['all in the core']} in the core, and {there['rows']} lines of the tables. {there['came with repairs']} of these checks came with a repair after a review" if there else "  nothing is chosen yet")
        repairs = [one for one in counts if one in late]; chance = [one for one in counts if not chosen[one].startswith("repair")]
        out += [f"  1. faults that `holds` has had: {said(repairs)}", f"  2. checks taken out by chance: {said(chance)}", f"  both together, with those that are in both counted once: {said(counts)}"]
        out.append(f"     ({len(self.counts(True))} more only give no answer any more, and {len(chosen) - len(self.counts())} make no difference that anybody has a program for)")
        for what in "chance", "core", "row": some = [one for one in counts if chosen[one] == what]; out.append(f"     {dict(chance='in the part of the language', core='in the core', row='in the tables about the library')[what]}: {said(some)}, out of {sum(one == what for one in chosen.values())} tried")
        out += self.says_rates(); out.append("  What it misses, by file:"); kinds = collections.defaultdict(list)
        for one in counts:
            if self.file(one) not in noticed: kinds[self.sites[one]["file"] if one in self.sites else "the tables about the library"].append(one)
        reached = {one for name in os.listdir(f"{self.marks}/units") if name.endswith(".json") for one in self.seen(json.load(open(f"{self.marks}/units/{name}")))} if os.path.isdir(self.marks + "/units") else set()
        lines = {one for item in items(self.language, self.name) for one in self.seen(self.read("look", *item) or {"seen": []}) if ":" in one}
        out[-1:-1] = [f"  Lines of the tables about the library that the language's own tests get to: {len(lines)}. The kit has got to {len(lines & reached)} of them so far"] + [f"     not to {one}" for one in sorted(lines - reached)] * is_all
        for file, all_ in sorted(kinds.items(), key=lambda one: -len(one[1])):
            out.append(f"  {len(all_):3} {file}, {sum(one not in reached for one in all_)} of them never reached")
            for one in all_ if is_all else []:
                site = self.sites.get(one); flips = self.read("matters", one); tests = collections.Counter(f"{each[1]}: {each[2]}" for each in flips)
                out.append(f"       {one}{' (never reached)' * (one not in reached)} {site and site['kind'] + ' line ' + str(site['line']) + ': ' + site['about'][:170] or ''}" + f"{chr(10)}           repaired: {late.get(one)}" * (one in late) + "".join(f"\n           {each[:200]}" for each in [*tests][:3]))
        return "\n".join(out)


def main():
    flags = dict(one.split("=", 1) for one in sys.argv[1:] if "=" in one); names = [one for one in sys.argv[1:] if "=" not in one]; into, says, without, is_rates = [flags.pop(one, None) for one in ("into", "says", "without", "rates")]; minutes, workers, is_all, is_kept, kit = float(flags.pop("minutes", 4)), int(flags.pop("workers", 4)), bool(flags.pop("all", None)), flags.pop("keep", None), flags.pop("name", "this"); is_short = bool(flags.pop("short", None))
    if len(names) != 1 or not (into or says) or [one for one in flags if one not in SIZES]: sys.exit(__doc__)
    say = lambda text: print(text, flush=True); begun = time.monotonic()
    try:
        if names[0] == "plant": taken.plant(ROOT, os.path.abspath(into), say); return
        card = Card(into or says, names[0], kit, {**SIZES, **{one: int(value) for one, value in flags.items()}}); card.is_short = is_short
        if says:
            say(card.says(is_all))
            if is_kept: os.makedirs(HERE + "/cards", exist_ok=True); open(f"{HERE}/cards/{names[0]}.txt", "w").write(card.says(False) + "\n")
            return
        if without is not None:
            with base.folder() as top: say("\n".join(" | ".join(one) for one in card.matters(top, without)) or "nothing that says more"); return
        if workers > 1:
            stop = lambda *_: sys.exit(143)
            for one in signal.SIGTERM, signal.SIGINT, signal.SIGHUP: signal.signal(one, stop)
            all_ = [subprocess.Popen([sys.executable, os.path.abspath(__file__), *sys.argv[1:], "workers=1"]) for _ in range(workers)]
            try: [one.wait() for one in all_]
            finally: [one.terminate() for one in all_ if one.poll() is None]; [one.wait() for one in all_]
        else:
            def stop(*_): card.give_back(); sys.exit(143)
            for one in signal.SIGTERM, signal.SIGINT, signal.SIGHUP: signal.signal(one, stop)
            (card.work_on_rates if is_rates else card.work)(begun + 60 * minutes, say)
        if workers > 1 and is_rates: left = card.unrated(); say(f"rates: {len(left)} left" if left else f"nothing is left. Now: card.py {names[0]} says={into}")
        elif workers > 1: step, left = card.stage(); say(f"step {step} of 4: {len(left)} left" if step != 5 and not (step == 4 and is_short) else f"nothing is left. Now: card.py {names[0]} says={into}")
    except base.Wrong as why: say(f"NO CARD: {why}"); sys.exit(2)


if __name__ == "__main__": main()
