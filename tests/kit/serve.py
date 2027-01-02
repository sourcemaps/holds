"""One comparison of `serve` with a fresh `check` for all languages. A language gives a small project and its edits; the kit owns the order, the undoing, the spoiling and the comparing.
After every step, what `serve` has told so far, a `check` with its old cache, and a `check` and a `serve` that know nothing yet have to say the same. An edit that changes no answer tests nothing, so it has to change one:
the answer of a function that was there before. That a new function comes with the edit shows nothing."""
import collections, concurrent.futures, json, os, select, subprocess, time
import base, judge

# Every language has to have these, or say why it can't
EDITS = {
    "body": "a function does something else now", "called": "something that a function calls needs something new", "broken": "a file that doesn't compile", "wrong type": "a file with a wrong type in it", "same size": "a file with the same length and the same time as before",
    "new file": "a file more, and somebody uses it", "file gone": "a file less", "build file": "the build says something else", "library": "a library that the project uses does something else", "not built": "a file with lines that no build takes along", "wild": "another file writes to any address it likes",
    "inlined": "something that gets compiled into whoever uses it says something else: a header, a constant, a generic or inline function", "start": "what runs at the beginning or the end without being called does something else",
    "line": "a line says something else", "wrong line": "a line that nobody can read", "remark": "a line that's only meant for people", "limit": "an input may be less than before",
}


NEW = {"not built"}  # here it's about something new


class Serve:
    def __init__(self, top, cache, holds=None):
        self.known = collections.Counter(); self.rest = b""
        self.ran = subprocess.Popen([*(holds or base.HOLDS), "serve", top], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, env={**os.environ, "HOLDS_CACHE": cache})
        try: self.listen()
        except EOFError: self.ran.kill(); self.ran.wait(); raise
    def listen(self):
        """Takes in what's new, as somebody would who only knows what `serve` has told."""
        end = time.monotonic() + 120; now = {}
        while True:
            while b"\n" not in self.rest:
                if not select.select([self.ran.stdout], [], [], max(0, end - time.monotonic()))[0]: raise EOFError("`serve` has said nothing for two minutes")
                more = os.read(self.ran.stdout.fileno(), 1 << 20); self.rest += more
                if not more: raise EOFError(f"`serve` has ended with {self.ran.wait()}")
            line, self.rest = self.rest.split(b"\n", 1)
            try: one = json.loads(line)
            except ValueError: raise EOFError(f"`serve` says a line that nobody can read: {line[:300]!r}") from None
            if isinstance(one, dict) and one.get("done"): return
            if not isinstance(one, dict) or not one.get("gone") and (why := judge.strange(one)): raise EOFError(f"`serve` says something strange: {line[:300]!r}")
            gone = one.pop("gone", False); name = about(one); place = (name, one.get("first"))
            if one.get("function") and not gone:
                if name in now: raise EOFError(f"`serve` gives two answers for one {'function' if place in now.values() else 'name, and nobody can tell them apart'} at once: {line[:300]!r}")
                now[name] = place
            for old in [old for old in self.known if about(json.loads(old)) == name] if gone or one.get("function") else []: del self.known[old]
            if not gone: self.known[json.dumps(one, sort_keys=True)] = 1
    def tell(self, path):
        try: self.ran.stdin.write(path.encode() + b"\n"); self.ran.stdin.flush()
        except OSError: raise EOFError(f"`serve` has ended with {self.ran.wait()}") from None
        self.listen()
    def end(self):
        """It has to end when nobody listens any more."""
        try: self.ran.stdin.close()
        except OSError: pass
        try: number = self.ran.wait(60)
        except subprocess.TimeoutExpired: self.ran.kill(); number = self.ran.wait()
        self.ran.stdout.close()
        if number: raise EOFError(f"`serve` ends with {number} when nobody listens any more")


def about(one): return (one.get("project"), one.get("file"), one["function"]) if one.get("function") else (one.get("project"), one.get("file"), None, one.get("line"), one.get("name"), one.get("error"), one.get("note"))
def told(lines, *caches):
    """The answers without the names of the caches in them."""
    found = []
    for one in lines:
        text = one if isinstance(one, str) else json.dumps(one, sort_keys=True)
        for cache in caches: text = text.replace(cache, "CACHE")
        found.append(text)
    return sorted(found)
def differ(here, there):
    a, b = collections.Counter(here), collections.Counter(there); return [f"only here: {one[:400]}" for one in (a - b)] + [f"only in a new one: {one[:400]}" for one in (b - a)]


def bytes_of(text): return text.encode() if isinstance(text, str) else text
def kept(files):
    """Which of these have a `holds:` line? `check` may stay quiet about the others."""
    return {path for path, text in files.items() if text and b"holds:" in bytes_of(text)}
def placed(one, project):
    """An answer from another project below this one, with its name as seen from here."""
    if "project" in one: one = {**one, "file": os.path.relpath(f"{one['project']}/{one['file']}", os.path.realpath(project))}; del one["project"]
    return one
def meaning(answers):
    """What's said about each function, without the places, and what's said about files."""
    found = {}
    for one in answers:
        if one.get("function"): found.setdefault((one["file"], one["function"]), []).append(json.dumps([one["needs"], one["open"], one.get("promise"), [(each["what"], each["verdict"]) for each in one.get("types", [])]]))
        else: found.setdefault((one["file"], None), []).append(f"{one.get('line')} {one.get('error') or one.get('note')}")
    return {key: sorted(all_) for key, all_ in found.items()}
def has_changed(before, now, is_new=False):
    """Does a function that was there before have another answer now, or is something wrong that wasn't?"""
    return before != now if is_new else any(now.get(key) != all_ for key, all_ in before.items()) or any(key[1] is None and key not in before for key in now)


class Story:
    """A project that changes step by step, with one `serve` that hears of it."""
    def __init__(self, language, top, holds=None):
        self.language, self.top, self.holds, self.project, self.first = language, top, holds, top + "/project", {path: base.text_of(text) for path, text in language.PROJECT.items()}; self.edits = {name: {path: base.text_of(text) for path, text in files.items()} for name, files in language.EDITS.items()}; self.now = dict(self.first); self.wrong, self.seen, self.count, self.at, self.last, self.start, self.blind = {}, set(), collections.Counter(), 0, None, None, []
        base.write(self.project, self.first); self.serve = None
        try: self.serve = Serve(self.project, top + "/serve", holds)
        except EOFError as why: self.wrong["the beginning"] = str(why)
    def goes_on(self): return self.serve is not None
    def end(self):
        if self.serve:
            try: self.serve.end()
            except EOFError as why: self.wrong["the end"] = str(why)
    def note(self, name, bad):
        """The same difference gets reported once, but a new one about the same function is new."""
        new = [one for one in bad if one not in self.seen]; self.seen |= set(bad); self.count["again"] += len(bad) - len(new)
        if new: self.count["different"] += 1; self.wrong[name] = "\n    ".join(([self.wrong[name]] if name in self.wrong else []) + new[:3])
    def look(self, name, changed, is_quiet=False):
        """Tells `serve` what has changed, and compares all four. `is_quiet`: only `serve` and the old cache hear of it, and the next step shows what they make of it."""
        self.at += 1; fresh = f"{self.top}/fresh{self.at}"
        def begin(): new = Serve(self.project, fresh, self.holds); new.end(); return new
        try:
            for one in changed: self.serve.tell(f"{self.project}/{one}")
            if is_quiet: self.note(name, [f"check with its old cache: {one}" for one in judge.ask(self.project, ["."], self.top + "/check", self.holds).faults]); return
            with concurrent.futures.ThreadPoolExecutor(3) as pool:
                jobs = pool.submit(begin), pool.submit(judge.ask, self.project, ["."], self.top + "/check", self.holds), pool.submit(judge.ask, self.project, ["."], fresh + "c", self.holds); new, old, answers = [one.result() for one in jobs]
        except EOFError as why: self.wrong.setdefault(name, str(why)); self.serve.ran.kill(); self.serve = None; return
        self.count["steps"] += 1; here, there = told(self.serve.known, self.top + "/serve"), told(new.known, fresh); bad = [f"serve: {one}" for one in differ(here, there)] + [f"check: {one}" for one in answers.faults] + [f"check with its old cache: {one}" for one in old.faults]
        bad += [f"check with its old cache: {one}" for one in differ(told(old.said, self.top + "/check"), told(answers.said, fresh + "c"))] + [f"check ends with {old.number}, and a new one with {answers.number}"] * (old.number != answers.number)
        # `check` and `serve` have to say the same about each function. `check` may leave out files without a line; and what's wrong with a file they may say in other words, but both have to say something
        said, known, lines = [placed(one, self.project) for one in answers.said], [placed(json.loads(one), self.project) for one in there], kept(self.now); text = lambda one: told([one], fresh, fresh + "c")[0]
        for ours, others, who, whom in (said, known, "check", "serve"), (known, said, "serve", "check"):
            all_ = {text(one) for one in others}; troubled = {one["file"] for one in others if "error" in one and "verdict" not in one}
            for one in ours:
                if who == "serve" and one["file"] not in lines: continue
                # Only an error may be said in other words. A note is no error, so it doesn't make up for one, and it has to be the same
                if text(one) not in all_ and not ("error" in one and "verdict" not in one and one["file"] in troubled): bad.append(f"{who} says this and {whom} doesn't: {text(one)[:400]}")
        self.count["answers"] += len(there); self.note(name, bad); means = meaning(said)
        if self.last is not None and changed: is_other = has_changed(self.last, means, name in NEW); self.count["changed something"] += is_other; self.blind += [f"the edit `{name}` changes no answer"] * (not is_other and name in EDITS)
        self.last = means; self.start = means if name == "the beginning" else self.start; base.gone(fresh); base.gone(fresh + "c")
    def turn(self, name, files, is_same_time=False, is_quiet=False):
        changed = [one for one, text in files.items() if self.now.get(one) != text]
        if not changed or not self.goes_on(): return
        if is_same_time and name in EDITS and (strange := [one for one in changed if len(bytes_of(files[one])) != len(bytes_of(self.now[one]))]): raise base.Wrong(f"the edit `{name}` has to leave the length of {strange[0]} as it is")
        for one in changed:
            if files[one] is None: self.now.pop(one, None)
            else: self.now[one] = files[one]
        base.write(self.project, {one: files[one] for one in changed})
        for one in files if is_same_time else []: os.utime(f"{self.project}/{one}", (10**9, 10**9))
        self.look(name, changed, is_quiet)
    def back(self, files): return {one: self.first.get(one) for one in files}
    def edit(self, name, is_long):
        """One edit, done and undone."""
        todo = self.edits[name]; is_same = name == "same size"
        if is_same: self.turn(name + ", before", {one: self.now[one] + "\n" for one in todo}, True, not is_long); self.turn(name + ", before", self.back(todo), True, not is_long)
        self.turn(name, todo, is_same); self.turn(name + ", undone", self.back(todo), is_same, not is_long)
        if not is_long: self.last = self.start  # nobody has asked about the undone one, and it's what it was at the beginning
    def by_chance(self, pick):
        """An edit among others, or somebody is in the middle of writing."""
        name = pick.choice(sorted(self.edits)); files = self.edits[name]
        if pick.random() < .3 and self.now:
            name = pick.choice(sorted(one for one, text in self.now.items() if isinstance(text, str))); lines = self.now[name].split("\n"); line = pick.randrange(len(lines)); self.turn(f"spoiled {name}", {name: "\n".join(lines[:line] + pick.choice([[], [lines[line]] * 2, [lines[line][:len(lines[line]) // 2]]]) + lines[line + 1:])})
        elif any(self.now.get(one) != self.first.get(one) for one in files): self.turn(name + ", undone among others", self.back(files))
        else: self.turn(name + " among others", files)
        self.count["by chance"] += 1


class Told:
    """One story from its beginning to its end: some edits, each one done and undone, or some steps by chance."""
    def __init__(self, language, seed, unit, sizes, top): self.language, self.seed, self.unit, self.sizes, self.top, self.at = language, seed, unit, sizes, top, 0
    def tally(self, holds=None, cache=None):
        self.at += 1; what, which = self.unit.split(" "); story = Story(self.language, cache or f"{self.top}/{self.at}", holds)
        if story.goes_on(): story.look("the beginning", [])
        if what == "edits":
            for name in edits(self.language)[int(which)::self.sizes["stories"]] if which != "few" else [one for one in ("body", "called", "limit", "not built", "broken") if one in story.edits]:
                if story.goes_on(): story.edit(name, self.sizes["steps"] >= 100)
        else:
            pick = base.dice(self.seed, "serve", which)
            while story.goes_on() and story.count["by chance"] < CHANCE: story.by_chance(pick)
        story.end(); return {"count": dict(story.count), "wrong": {f"{step} ({self.unit})" * (what == "chance") or step: why for step, why in story.wrong.items()}, "blind": story.blind}


CHANCE = 5  # so many steps by chance in one story. Most faults show right after an edit, and a short story can run beside the others
def edits(language): return [one for one in EDITS if one in language.EDITS]


class Part(base.Part):
    name = "serve"
    def units(self):
        if missing := [one for one in EDITS if one not in self.language.EDITS and one not in self.language.CANT]: raise base.Wrong(f"there's no edit for {', '.join(missing)}, and no reason why there can't be one")
        return [f"edits {i}" for i in range(self.sizes["stories"])] + [f"chance {i}" for i in range(-(-self.sizes["steps"] // CHANCE))]
    def make(self, unit, top, say=None): return Told(self.language, self.seed, unit, self.sizes, top)
    def mark(self, tally, is_small=False):
        count = collections.Counter(tally["count"]); wanted = len(edits(self.language)); mark = judge.Mark("serve and a fresh check", is_small); mark.wrong = [f"serve, {step}: {why}" for step, why in tally["wrong"].items()]; mark.blind = {one: one for one in tally["blind"]}
        mark.least("steps by chance", count["by chance"], 100); mark.least("steps in all", count["steps"], 100 + wanted); mark.least("steps that changed an answer", count["changed something"], wanted)
        mark.rests = [f"{count['steps']} changes to a project while `serve` is running, {count['changed something']} of them changed an answer, and each time it was compared with a `check` from nothing. What both say wrong in the same way doesn't show here"]
        mark.got += [f"{count['answers']} answers", f"{count['different']} steps with a difference"] + [f"{count['again']} times the same again"] * (count["again"] > 0)
        return mark
