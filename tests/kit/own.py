"""The kit's own test: false `holds` programs (`liar.py`) stand around the real one, and every part has to notice each of those that concerns it, with the same counting and the same verdict as in a real run. And a part
that has tested nothing may never be fine.

The real `holds` gets asked only once about everything, and what it says gets kept. The lies work on that, so the whole test takes about a minute. Whoever adds a part to the kit adds it to `PARTS` and to `NOTICES`, and whoever
finds a lie that nobody notices adds it to `liar.py`."""
import collections, concurrent.futures, json, os, re, sys, time
import base, cases, dice, hooks, judge, library, parts, rough, serve, sums, words

PARTS = {one.name: one for one in (cases.Part, serve.Part, rough.TornPart, rough.EightPart, rough.EverydayPart, rough.HolesPart, hooks.Part, library.Part, sums.Part, sums.Memory, dice.WaysPart, dice.Part)}; ALL = [*PARTS]
ASKS = [one for one in ALL if one not in ("torn", "eight")]  # these ask about functions, and know what's right about each
# Which parts have to notice which lie
# Where a file can't be read (`holes`), it's fine that everything is open, and that lines in it aren't mentioned. `serve` and `eight` only compare answers with each other, so what's missing from each of them in the same way is for the others to notice. An example that's another one may still be right where many inputs show the same
NOTICES = {
    "silent": ALL, "same": ALL, "crash": ALL, "killed": ALL, "unreadable": ALL, "fine number": ALL,  # whatever somebody asks
    "half": ASKS, "twice": [*ASKS, "eight"], "kept": [*ASKS, "torn"], "less": ["cases", "serve", "everyday", "holes", "hooks", "library", "ways", "dice"], "no types": [one for one in ASKS if one != "holes"], "no calls": ["cases", "serve", "numbers", "memory"], "no promise": ["cases", "everyday", "hooks", "library", "ways", "dice"],
    "far": ["cases", "numbers", "memory"], "vague": ["cases", "numbers", "memory"], "other": ["cases", "numbers", "memory"], "bogus": ["cases", "numbers", "memory", "ways", "dice"], "without": [*ASKS, "eight"], "open": [one for one in ASKS if one != "holes"], "alarm": ASKS, "elsewhere": ["cases", "hooks", "library", "numbers", "memory"],
    "accuses": ["cases", "everyday", "library", "ways", "dice"], "accuses well": ["cases", "everyday", "library", "ways", "dice"], "random": ["cases", "everyday", "hooks", "library", "ways", "dice"], "one open": ["ways", "dice"], "careless": ["cases"],
    "no notes": ["cases"], "old": ["serve"], "deaf": ["serve"], "forgets": ["serve"], "tired": ["serve"], "hasty": ["eight"],
}
LITTLE = {"steps": 0, "stories": 1, "torn": 8, "holes": 4, "hooks": 3, "calls": 1, "rounds": 8, "many": 15, "sums": 1, "numbers": 8, "programs": 0, "pairs": 2, "pieces": 2}  # the sizes of everything here
SEED = 1  # always the same little: among twenty calls of the library, or a few functions, another seed may have hardly anything in it that a lie could be about, and then this test would fail by chance, after a long run of hours


class Little:
    """A little of one part: it's built and has run once, and then anybody can be asked."""
    def __init__(self, language, name, which, seed, top):
        self.language, self.which, self.part = language, which, PARTS[which](language, name, seed, LITTLE); part, self.top = self.part, f"{top}/{which}"
        units = {"cases": lambda: [one for one in part.units() if one in ("common", "not_built", "calls_neighbour")], "serve": lambda: ["edits few"], "everyday": lambda: part.units()[:1], "holes": lambda: part.units()[:1], "hooks": lambda: [f"{one}:{way}" for one in [name for name, way in hooks.programs(language) if way == "set"][:3] for way in ("calm", "set")],
            "ways": lambda: [*part.units()[:2], "plain wait"], "dice": lambda: part.units()[:4]}.get(which, part.units)()
        self.made = [part.make(unit, f"{self.top}/{i}") for i, unit in enumerate(units)]
    def ask(self, holds, cache): return self.part.mark(self.tally(holds, cache), True)
    def tally(self, holds, cache): return base.merged([one.tally(holds, f"{cache}-{i}") for i, one in enumerate(self.made)])
    def piece(self, tally):
        """A piece of the language that this `holds` knows something about, such as one kind of waiting, and the texts that only stand where it's used, however it's written."""
        plain = self.which == "ways"
        for what in ("wait", "room", "holder") if self.which in ("ways", "dice") else ():
            for one in self.made[-1].made if plain else self.made:
                name = one.program[[what for _, what in dice.PARTS].index(what)]; known = tally["plain" if plain else "parts"].get(f"{what} `{name}`", {}).get("decided"); texts = {max(re.split(r"\{\w+\}|\{\{|\}\}|\n", dice.plain(one.blocks, way)), key=len).strip() for way in dice.ways_of(one.blocks, {"room": "new"}.get(what, what))} - {""}; where = "|".join(map(re.escape, sorted(texts)))
                if known and texts and f"{what} `{name}`" not in getattr(one.language, "OPEN", {}) and 0 < sum(bool(re.search(where, one.batch.text(i))) for i in range(len(one.batch.scenes))) < len(one.batch.scenes): return where
        return "nobody knows any"


def emptied(tally): return {key: {} if isinstance(one, dict) and not any(isinstance(each, (int, dict)) for each in one.values()) else emptied(one) if isinstance(one, dict) else type(one)() for key, one in tally.items()}
def rules(top):
    """The marks by themselves: what's wrong counts more than what's blind, that more than what's too few, and nobody is fine for free."""
    def mark(wrong=(), blind=(), few=0, of=10): one = judge.Mark("a"); one.wrong, one.blind = list(wrong), {each: each for each in blind}; one.least("things", of - few, 10); return one
    def share(got, of): one = judge.Mark("a"); one.share("things", got, of, 50, 10); return one.result()
    def most(got, of): one = mark(); one.most("things", got, of, 5); return one.result()
    bad = [f"a mark says {got} and not {wants}" for got, wants in ((mark().result(), "fine"), (mark(["a"], ["b"], 1).result(), "WRONG"), (mark([], ["b"], 1).result(), "BLIND"), (mark([], [], 1).result(), "FEW"), (share(5, 10), "fine"), (share(4, 10), "BLIND"), (share(9, 9), "FEW"), (share(0, 0), "FEW"), (most(5, 100), "fine"), (most(6, 100), "BLIND")) if got != wants]
    try: judge.Mark("a").result(); bad.append("a mark that counts nothing is fine")
    except base.Wrong: pass
    bad += [f"a value of {value} in `{line}`: {not wants}" for line, value, wants in (("1..=12", 12, True), ("1..12", 12, False), ("5", 5, True), ("5", 6, False), ("..=3 | 7..", 7, True), ("..=3 | 7..", 5, False), ("-2147483647.. (debug)", 1, True), ("3..", judge.NOTHING, False)) if judge.fits(line, value) != wants]
    bad += [f"the function in `{name}` is `{judge.last(name)}`" for name in ("foo::<i32>", "A.foo<T>", "A.foo`1", "pkg.foo[int]", "A.foo ()", "A.foo(int)", "(*T).foo", "<A as B<C>>::foo", "foo") if judge.last(name) != "foo"]
    one = judge.judge(judge.Answers(1, json.dumps({"file": "a", "function": "f", "first": 1, "last": 1, "needs": ["prints"], "open": None, "promise": "broken", "types": [{"line": 1, "what": "gives 1", "verdict": "mistake", "at": "q = a function"}]}), ""), "f", ["uses", ("gives", "1")], [(1, False)], {}, unsure_if=True)
    if one.wrong or one.is_decided(True) or one.is_decided() or one.is_known(): bad.append("an accusation that nobody could run counts as decided, or as wrong")
    late = judge.ask("/", ["."], "/none", [sys.executable, base.HERE + "/liar.py", "forever", "/dev/null", "/none", base.HOLDS[0]], 1)
    return bad + ["a `holds` that never ends isn't noticed"] * (not late.faults) + parts.own_rules(top)


class Self:
    def __init__(self, language, name, seed, top, say): self.language, self.name, self.seed, self.top, self.say = language, name, seed, top, say
    def tally(self, holds=None, cache=None):
        """Only the first step needs the real `holds`."""
        top, begun = self.top, time.monotonic(); wrong = rules(top + "/rules"); count, told, untold, kept, took = collections.Counter(), collections.defaultdict(list), [], top + "/kept", lambda what: self.say(f"    {what}: {time.monotonic() - begun:.0f} s"); liar = [sys.executable, base.HERE + "/liar.py"]
        if nobody := [part for part in ALL if not any(part in all_ for all_ in NOTICES.values())]: wrong.append(f"nothing tests {nobody}")
        with concurrent.futures.ThreadPoolExecutor(5) as pool:
            little = dict(zip(ALL, pool.map(lambda which: Little(self.language, self.name, which, self.seed, top + "/little"), ALL))); took("everything is built and has run")
            tallies = dict(zip(ALL, pool.map(lambda which: little[which].tally([*liar, "record", "/dev/null", kept, *base.HOLDS], f"{top}/honest/{which}"), ALL))); honest = {which: little[which].part.mark(one, True) for which, one in tallies.items()}; took("`holds` has said what it says")
        for which, one in tallies.items():
            if little[which].part.mark(emptied(one)).result() == "fine": wrong.append(f"`{which}` has tested nothing, and says that it's fine")
        for which, mark in honest.items(): self.say(f"    a little of it: {mark.text()[:300]}" + "".join(f"\n        WRONG {one[:1500]}" for one in mark.wrong[:2]))
        jobs = [(how, which) for how, all_ in NOTICES.items() for which in all_]; os.makedirs(top + "/told", exist_ok=True); blind = {which: ["env", f"KIT_BLIND={one.piece(tallies[which])}"] for which, one in little.items()}
        def mark_of(how, which): return f"{top}/told/{how.replace(' ', '-')}-{which}"
        def lied(job): how, which = job; cache = f"{top}/lies/{how.replace(' ', '-')}-{which}"; return little[which].ask([*(blind[which] if how == "one open" else []), *liar, how, mark_of(how, which), kept, *base.HOLDS], cache)
        with concurrent.futures.ThreadPoolExecutor(10) as pool:
            # The same way without a lie has to end just like the real one, or else somebody "notices" only that the kept answers don't fit
            for which, mark in zip(ALL, pool.map(lambda which: lied(("honest", which)), ALL)):
                seen = honest[which]
                if (mark.result(), {*mark.wrong}, {*mark.blind}, {*mark.few}) != (seen.result(), {*seen.wrong}, {*seen.blind}, {*seen.few}): wrong.append(f"`{which}` says something else about the kept answers than about the real ones: {mark.text()[:600]}{''.join(mark.wrong[:1])[:600]}\nand not {seen.text()[:600]}")
                if os.path.exists(mark_of("honest", which)): wrong.append(f"the kept answers for `{which}` aren't what was said")
            for (how, which), mark in zip(jobs, pool.map(lied, jobs)):
                if not os.path.exists(mark_of(how, which)): untold.append(f"{how} in `{which}`"); continue  # there was nothing to lie about, such as an example where nothing is a mistake
                told[how].append(which); count[which] += 1; seen = honest[which]
                gone = [what for what in mark.blind if what in seen.blind and not mark.counted.get(what) and seen.counted.get(what)]  # the real one knows too little of it as well, and the liar nothing at all
                if not ({*mark.wrong} - {*seen.wrong} or {*mark.blind} - {*seen.blind} or {*mark.few} - {*seen.few} or gone): wrong.append(f"`{which}` doesn't notice a `holds` that lies like this: {how}")
        took("all lies are told"); wrong += [f"nobody ever told this lie, so nobody knows whether it's noticed: {how}" for how in NOTICES if not told[how]] + [f"`{which}` heard only {count[which]} lies" for which in ALL if count[which] < 6]
        if wrong: raise base.Wrong("\n".join([*wrong, "It can't see what it has to see, so whatever it says about `holds` means nothing"]))
        return {"noticed": sum(count.values()), "jobs": len(jobs), "told": len(told), "untold": untold}


class Part(base.Part):
    name = "self"
    def units(self): return ["once"]
    def make(self, unit, top, say=lambda text: None): return Self(self.language, self.whose, SEED, top, say)
    def mark(self, tally, is_small=False):
        mark = judge.Mark("the kit itself", is_small); mark.least("lies noticed", tally["noticed"], len([one for all_ in NOTICES.values() for one in all_]) * 3 // 4); mark.least("kinds of lies", tally["told"], len(NOTICES)); mark.lines = [f"nothing to lie about: {', '.join(tally['untold'])}"] * bool(tally["untold"]); return mark


EVERY = {"self": Part, "words": words.Part, **PARTS}
