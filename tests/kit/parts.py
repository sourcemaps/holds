"""A long run in parts. Many of them work on one folder, at the same time or one after the other, on this machine or wherever that folder is. Each one takes a unit that nobody has taken yet, does it, writes down its tally, and
takes the next one until its time is up. In the end somebody judges them together, and only that may say PASSED.

What's in the folder only counts if it's about the very same thing: the same kit, the same `holds`, the same seed, the same sizes. And each unit has to be there that this kit would do now: what's missing is never fine."""
import contextlib, json, os, time
import base, words

BESIDE = {"cards", "card.py", "taken.py", "enough.py"}  # what only measures the kit changes nothing about a run, and neither do its texts or the numbers that only the marks at the end read
GONE = 900  # a unit that somebody has taken so many seconds ago without a result is up for grabs: whoever had it was killed


OWN = {"lang": ".py", "cases": "", "everyday": ""}  # each language has its own in these, and what belongs to another one changes nothing about a run
def about(language, name, seed, sizes):
    """What all of this is about."""
    whole = [os.path.realpath(one) for one in base.HOLDS if os.path.isfile(one)]; beside = [os.path.join(os.path.dirname(one), "libz3.so") for one in whole] + [os.path.realpath(words.TRIAL)]
    return {"language": name, "seed": seed, "sizes": sizes, "kit": base.mark_of([*[f"{base.HERE}/{one}" for one in sorted(os.listdir(base.HERE)) if one not in base.LEFT | BESIDE | {*OWN} and not one.endswith(".md")], *[own for one, ending in OWN.items() if os.path.exists(own := f"{base.HERE}/{one}/{name}{ending}")], *[f"{base.ROOT}/{one}" for one in language.EVERYDAY]]), "holds": base.mark_of([one for one in [*whole, *beside] if os.path.exists(one)])}


def seed_of(path, usual=None):
    """The seed that a long run has begun with. If it begins now, all that begin at once have to agree on one."""
    if usual is not None:
        os.makedirs(path, exist_ok=True); mine = f"{path}/seed.{os.getpid()}"; open(mine, "w").write(str(usual))
        with contextlib.suppress(FileExistsError): os.link(mine, path + "/seed")
        os.remove(mine)
    if os.path.exists(path + "/about.json"): return json.load(open(path + "/about.json"))["seed"]
    if os.path.exists(path + "/seed"): return int(open(path + "/seed").read())
    raise base.Wrong(f"there's no long run in {path}")


class Folder:
    def __init__(self, path, what, all_, only=()):
        """`all_`: each part with its units. `only`: the parts that matter now, if it isn't all of them."""
        self.path, self.what, self.all, self.only = path, what, [(part, unit) for part, units in all_ for unit in units], only; self.taken = None
    def now(self): return [(part, unit) for part, unit in self.all if not self.only or part in self.only]
    def file(self, part, unit, ending): return f"{self.path}/{part}-{''.join(one if one.isalnum() else '_' for one in unit)}{ending}"
    def begin(self):
        """The first one writes down what it's about, and the others have to mean the same."""
        os.makedirs(self.path, exist_ok=True); mine = f"{self.path}/about.{os.getpid()}"; open(mine, "w").write(json.dumps(self.what))
        try: os.link(mine, self.path + "/about.json")
        except FileExistsError: pass
        os.remove(mine); self.same(json.load(open(self.path + "/about.json")), "this folder")
    def same(self, other, where):
        if bad := [one for one in self.what if other.get(one) != self.what[one]]: raise base.Wrong(f"{where} is about another {' and another '.join(bad)}: {[other.get(one) for one in bad]} and not {[self.what[one] for one in bad]}")
    def take(self):
        """The next unit that nobody has, or None."""
        for part, unit in self.now():
            mine = self.file(part, unit, ".taken")
            if os.path.exists(self.file(part, unit, ".json")): continue
            try:
                if time.time() - os.stat(mine).st_mtime > GONE: os.rename(mine, f"{mine}.{os.getpid()}"); os.remove(f"{mine}.{os.getpid()}")
            except FileNotFoundError: pass
            try: os.close(os.open(mine, os.O_CREAT | os.O_EXCL))
            except FileExistsError: continue
            self.taken = mine; return part, unit
    def give_back(self):
        """Whoever has to stop leaves its unit to the others."""
        if self.taken and os.path.exists(self.taken): os.remove(self.taken)
        self.taken = None
    def put(self, part, unit, tally, took): path = self.file(part, unit, ".json"); open(path + ".new", "w").write(json.dumps({"about": self.what, "part": part, "unit": unit, "took": took, "tally": tally}, ensure_ascii=False)); os.replace(path + ".new", path); self.give_back()
    def left(self): return [f"{part} {unit}" for part, unit in self.now() if not os.path.exists(self.file(part, unit, ".json"))]
    def tallies(self):
        """{part: all its tallies together}. Only if they're all there, and all about the same."""
        if not os.path.exists(self.path + "/about.json"): raise base.Wrong(f"there's no long run in {self.path}")
        self.same(json.load(open(self.path + "/about.json")), "this folder")
        if left := self.left(): raise base.Wrong(f"{len(left)} of {len(self.now())} units aren't done yet, such as {', '.join(left[:5])}")
        found, took = {}, {}
        for part, unit in self.now():
            one = json.load(open(self.file(part, unit, ".json"))); self.same(one["about"], f"what's written down for {part} {unit}")
            if (one["part"], one["unit"]) != (part, unit): raise base.Wrong(f"what's written down for {part} {unit} is about {one['part']} {one['unit']}")
            if "bad" in one["tally"]: raise base.Wrong(f"{part} {unit}: {one['tally']['bad']}")
            found.setdefault(part, []).append(one["tally"]); took[part] = took.get(part, 0) + one["took"]
        return {part: base.merged(all_) for part, all_ in found.items()}, took


def own_rules(top):
    """The same for this file: whoever judges has to notice what's missing, and what's about something else."""
    def bad(change, what):
        here = f"{top}/{len(os.listdir(top)) if os.path.exists(top) else 0}"; one = Folder(here, {"language": "a", "seed": 1}, [("a", ["1", "2"])]); one.begin()
        while got := one.take(): one.put(*got, {"n": 1}, 1)
        change(one, here)
        try: tallies, _ = one.tallies(); return [] if what is None and tallies == {"a": {"n": 2}} else [f"a long run is judged as if nothing were wrong: {what}"]
        except base.Wrong as why: return [f"a long run that's whole can't be judged: {why}"] if what is None else []
    def moved(one, here): os.replace(one.file("a", "2", ".json"), one.file("a", "1", ".json")); one.put("a", "2", {"n": 1}, 1)
    def other(one, here): one.what = {"language": "a", "seed": 2}
    def foreign(one, here): one.what = {"language": "a", "seed": 2}; one.put("a", "2", {"n": 1}, 1); one.what = {"language": "a", "seed": 1}
    return bad(lambda one, here: None, None) + bad(lambda one, here: os.remove(one.file("a", "2", ".json")), "a unit is missing") + bad(moved, "one unit twice") + bad(other, "another seed") + bad(foreign, "one unit has another seed") + bad(lambda one, here: one.all.append(("b", "1")), "a part is missing") + bad(lambda one, here: (one.all.append(("b", "1")), setattr(one, "only", ("a",))), None)
