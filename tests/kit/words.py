"""What may a language part forget without anybody noticing?

Whoever writes one hands the core a description of each program. If a word is missing there, a broken promise can come out as `kept`. So this part leaves out one word after the other, in the cases that the kit has anyway, and looks
whether a case turns red. The switches sit at the border between the languages and the core (`src/lang/trial.rs`), so they're the same for every language, and only a build of its own has them: `tests/sdk/build.sh` puts it into
`dist/trial/`. What comes out is the share of words that a case holds, and the names of all others. It stands beside the kit's verdict, because "nothing wrong" only means as much as somebody would have noticed.

- **held**: a case turns red. It was built and has run, so nobody has to believe what's right about it.
- **only less known**: no case turns red, but some answer says less than before. That's the careful side, in these programs.
- **nobody notices**: nothing changes at all.
- **never said**: this language doesn't say that word in any of the programs, so nobody has tried anything.

Of each word that isn't held it says whether anybody has ever seen a wrong promise believed without it (`tests/sdk/results.tsv`, made by `tests/sdk/trials.py`). If so, a case is missing, and the part is BLIND, unless `UNHELD` in the language's file
says why there can't be one. The same goes for a word that nobody has looked at yet, such as all of them in a new language.

It also lets the core's own checks run (`src/lang/border.rs`) on everything that the kit has, and each find is red. And it looks whether the program that people get has no switches in it."""
import collections, concurrent.futures, csv, json, os, shutil, time
import base, cases, judge

SDK = f"{base.ROOT}/tests/sdk"; TRIAL = os.path.abspath(os.environ.get("TRIAL", f"{base.ROOT}/dist/trial/holds"))
LONGEST = 900  # seconds for one question, since it may be about ninety words
HINTS = f"{SDK}/held.json"  # which project noticed it the last time. It only says where to look first


def seen(name):
    """{word: how many wrong promises were believed without it, in `tests/rebuild/open` and in the small programs}. None: nobody has looked"""
    number = lambda text: int(text) if text.isdigit() else None
    return {row["word"]: None if number(row["open"]) is None else number(row["open"]) + (number(row["probes"]) or 0) for row in csv.DictReader(open(f"{SDK}/results.tsv"), delimiter="\t") if row["language"] == name}


def small(name):
    """sdk-2's small programs, in which every promise is wrong: {name: its folder}. Nobody runs them, so a word that only they notice isn't held, but it's said."""
    return {one: f"{SDK}/probes/{one}" for one in sorted(os.listdir(f"{SDK}/probes")) if one.split("_")[0] == name}


class Asked:
    """One project. The first question says which words make a difference here. Then a few processes go through those, each of which reads the project once (`each_of`). Only where that's not what the usual way says, each word gets a process of its own. Each
    process has a copy of the cache without any proof, so nothing is left over from another word."""
    def __init__(self, top, one): self.cache, self.name, self.seen, self.each, self.more = f"{top}/asked-{one}", one, {}, {}, []; self.says = self.cache + ".says"
    def command(self, word, says=None, *more): return ["env", f"HOLDS_TRIAL={word}", *([f"HOLDS_TRIAL_SAYS={says}"] if says else []), *more, TRIAL]
    def copy(self, cache): shutil.copytree(self.cache, cache, ignore=shutil.ignore_patterns("proofs-*", "passing"), symlinks=True)
    def first(self, ask):
        """Nothing is forgotten: what comes out, which words make a difference here, and what the core's own checks find. `ask` gets a command and a cache and gives (what it makes of the answers, the answers)."""
        made, self.answers = ask(self.command("", self.says), self.cache); lines = [json.loads(one) for one in open(self.says)] if os.path.exists(self.says) else []
        if not any("forgets" in one for one in lines): raise base.Wrong(f"{TRIAL} says nothing about its switches in {self.name}. It has to be a build with them: tests/sdk/build.sh")
        self.words = {"forgets": {word for one in lines for word in one.get("forgets", [])}, "says": {word for one in lines for word in one.get("says", [])}}; self.changes = {one["changes"] for one in lines if "changes" in one}
        self.finds = sorted({(one["border"], one["file"], one["line"], one["note"]) for one in lines if "border" in one}); return made
    def each_of(self, some, ask):
        """All of these words in one process. What comes after the core, such as a note about a file that nobody builds, isn't about any word, so it stays. A folder with several projects, or one that's read twice, goes the other way."""
        cache = f"{self.cache}-each-{some[0]}"; says = cache + ".says"; self.copy(cache)
        try: ask(self.command("", says, f"HOLDS_TRIAL_EACH={','.join(some)}"), cache); lines = [json.loads(one) for one in open(says)]
        finally: shutil.rmtree(cache, ignore_errors=True); os.path.exists(says) and os.remove(says)
        plain = [one for one in lines if one.get("word") == ""]; usual = collections.Counter(json.dumps(one, sort_keys=True) for one in self.answers.said)
        if len(plain) != 1 or len(where := {one.get("project") for one in self.answers.said}) != 1: return
        whole = lambda all_: [json.dumps(json.loads(line) | ({"project": one} if (one := next(iter(where))) else {}), sort_keys=True) for line in all_]; core = collections.Counter(whole(plain[0]["lines"]))
        if not core - usual: self.more = [*(usual - core).elements()]; self.each |= {one["word"]: one | {"lines": whole(one["lines"])} for one in lines if one.get("word")}
    def notices(self, word, finds):
        if new := {tuple(one) for one in finds} - {*self.finds}: self.seen[word] = f"{min(new)[0]} ({min(new)[1]}:{min(new)[2]})"
    def without(self, word, ask, of):
        """`ask` as above. `of`: what it makes of answers that are there already."""
        if one := self.each.get(word): self.notices(word, one["finds"]); said = judge.Answers(0, "\n".join([*one["lines"], *self.more]), ""); said.faults = [each for each in said.faults if not each.startswith("it ends with")]; return of(said)
        cache = f"{self.cache}-{word}"; self.copy(cache)
        try: made = ask(self.command(word, cache + ".says"), cache)[0]; self.notices(word, [(each["border"], each["file"], each["line"], False) for each in map(json.loads, open(cache + ".says")) if "border" in each and not each["note"]]); return made
        finally: shutil.rmtree(cache, ignore_errors=True); os.path.exists(cache + ".says") and os.remove(cache + ".says")


def believed(answers):
    """All promises in a small program that `holds` takes for true."""
    return {f"{one['function']}: {what}" for one in answers.said if one.get("function") for what, verdict in [("uses", one.get("promise")), *((each["what"], each["verdict"]) for each in one.get("types", []))] if verdict in ("kept", "ok")}


class Words:
    """All of it for one language. `make` in here builds and runs the cases, and `tally` asks."""
    def __init__(self, language, name, top, say):
        self.name, self.top, self.say, self.begun = name, top, say, time.monotonic(); self.many = int(os.environ.get("JOBS", 8))
        if not os.path.exists(TRIAL): raise base.Wrong(f"there's no {TRIAL}, and without the switches nobody knows what may be forgotten. tests/sdk/build.sh makes it, or TRIAL= names it")
        with self.pool() as pool: self.pairs = dict(pool.map(lambda one: (one[0], cases.Pair(language, *one, top)), cases.projects(language, name)))
        self.small = {}
        for kind, folder in [*(("probe", one) for one in small(name).values()), *(("alarm", f"{SDK}/alarms/{name}/{one}") for one in sorted(os.listdir(f"{SDK}/alarms/{name}"))), *(("everyday", f"{base.ROOT}/{one}") for one in language.EVERYDAY)]:
            one = f"{kind}-{os.path.basename(folder)}"; shutil.copytree(folder, f"{top}/{one}", ignore=shutil.ignore_patterns("target", "obj", "bin", "expected.jsonl"), dirs_exist_ok=True); self.small[one] = f"{top}/{one}"
        self.took("everything is built and has run")
    def pool(self): return concurrent.futures.ThreadPoolExecutor(self.many)
    def took(self, what): self.say(f"    {what}: {time.monotonic() - self.begun:.0f} s")

    def ways(self, one):
        """How to ask about a project, and what to make of answers that are there already: for a case what's wrong, as the kit judges it, and for a small program what's believed"""
        if one in self.small: return lambda command, cache: (believed(said := judge.ask(self.small[one], ["."], cache, command, LONGEST)), said), believed
        of = lambda answers, cache=None: self.pairs[one].loud.judge(None, cache, False, answers)
        def ask(command, cache): said, _ = self.pairs[one].loud.ask(command, cache, LONGEST); return of(said, cache), said
        return ask, of

    def first(self):
        """What everybody says with nothing forgotten."""
        self.asked, self.usual, self.finds = {}, {}, []
        def case(one): made = self.asked[one] = Asked(self.top, one); self.usual[one] = made.first(self.ways(one)[0])
        def calm(one): made = self.asked[one + "-calm"] = Asked(self.top, one + "-calm"); made.first(lambda command, cache: (None, self.pairs[one].quiet.ask(command, cache)[0]))
        jobs = [(case, one) for one in self.pairs] + [(case, one) for one in self.small] + [(calm, one) for one in self.pairs if self.pairs[one].quiet]
        with self.pool() as pool: [*pool.map(lambda job: job[0](job[1]), jobs)]
        self.took("each program is asked once")
        return {f"{one}: {what} ({file}:{line})": 1 for one, made in self.asked.items() for what, file, line, is_note in made.finds if not is_note}

    def once(self, every, hints):
        """Asks about all words. A word that some case noticed the last time is only asked about there; if it doesn't any more, all others come after it."""
        jobs = []
        for one, made in self.asked.items():
            if one not in self.pairs and not one.startswith("probe-"): continue
            some = sorted(word for word in made.changes & every if hints.get(word, one) == one or hints[word] not in self.pairs or word not in self.asked[hints[word]].changes); jobs += [(one, some[at:at + 16]) for at in range(0, len(some), 16)]
        # The ones that take longest come first
        with self.pool() as pool: [*pool.map(lambda job: self.asked[job[0]].each_of(job[1], self.ways(job[0])[0]), sorted(jobs, key=lambda job: (job[0] != "common", -len(job[1]))))]
        self.took(f"{sum(len(some) for _, some in jobs)} questions about words, in {len(jobs)} processes")

    def alone(self):
        """The program that people get: without any switch, and otherwise the same one."""
        wrong = {}; one = next(iter(self.pairs)); made = self.pairs[one].loud; says = f"{self.top}/nobody.says"
        plain, _ = made.ask(None, f"{self.top}/plain"); told, _ = made.ask(["env", "HOLDS_TRIAL=look.functions,listed.uses", f"HOLDS_TRIAL_SAYS={says}", *base.HOLDS], f"{self.top}/plain-told"); with_, _ = made.ask(["env", "HOLDS_TRIAL=", TRIAL], f"{self.top}/plain-trial")
        lines = lambda answers: sorted(json.dumps(each, sort_keys=True) for each in answers.said)
        if lines(plain) != lines(told) or os.path.exists(says) or any(b"HOLDS_TRIAL" in open(each, "rb").read() for each in base.HOLDS if os.path.isfile(each)): wrong[f"{base.HOLDS[0]} has the switches in it, and nobody may ever get that"] = 1
        if lines(plain) != lines(with_): raise base.Wrong(f"{TRIAL} says something else than {base.HOLDS[0]} although nothing is forgotten, so they aren't from the same source: {[*{*lines(plain)} ^ {*lines(with_)}][:2]}")
        return wrong

    def word(self, word, hints):
        """One word, in all programs where it makes a difference, until a case turns red."""
        there = sorted((one for one in self.pairs if word in self.asked[one].changes), key=lambda one: (one != hints.get(word), one != "common", one)); less = 0
        for one in there:
            (was, vague), (now, unsure) = self.usual[one], self.asked[one].without(word, *self.ways(one))
            if new := [(part, why) for part, why in now.items() if why and not was.get(part)]: part, why = new[0]; return word, {"held": {word: f"{one}/{part or 'as a whole'}: {why[0][1][:300]}"}, "by": {word: one}}
            less += len({*unsure} - {*vague})
        tried = [one for one in self.small if one.startswith("probe-") and word in self.asked[one].changes]
        for one in tried:
            if new := self.asked[one].without(word, *self.ways(one)) - self.usual[one]: return word, {"small": {word: f"{one}: {sorted(new)[0]}"}}
        return word, {"less": {word: less}} if less else {"nobody": {word: len(there) + len(tried)}} if there or tried else {"never": {word: 1}}

    def tally(self, holds=None, cache=None):
        finds = self.first(); wrong = self.alone(); hints = json.load(open(HINTS)).get(self.name, {}) if os.path.exists(HINTS) else {}
        every = set().union(*(made.words["forgets"] | made.words["says"] for made in self.asked.values())); tally = {"held": {}, "small": {}, "less": {}, "nobody": {}, "never": {}, "by": {}, "finds": finds, "wrong": wrong, "words": len(every), "programs": len(self.asked), "checks": {}}
        alive = self.asked["common"]; says = f"{self.top}/alive.says"; self.pairs["common"].loud.ask(alive.command("listed.uses", says), alive.cache + "-alive")
        if not any("border" in json.loads(line) and not json.loads(line)["note"] for line in open(says)): raise base.Wrong("the core's own checks find nothing, not even if every `uses` is forgotten")
        self.once(every, hints)
        with self.pool() as pool:
            for word, found in pool.map(lambda word: self.word(word, hints), sorted(every)): [tally[what].update(one) for what, one in found.items()]
        tally["checks"] = {word: what for made in self.asked.values() for word, what in made.seen.items()}; self.took(f"{len(every)} words are left out"); return tally


class Part(base.Part):
    name = "words"
    def units(self): return ["once"]
    def make(self, unit, top, say=lambda text: None): return Words(self.language, self.whose, top, say)
    def mark(self, tally, is_small=False):
        mark = judge.Mark("what nobody may forget", is_small); why = getattr(self.language, "UNHELD", {}); held, others = tally["held"], {**tally["small"], **tally["less"], **tally["nobody"]}; known = seen(self.whose)
        mark.wrong = [*tally["wrong"], *(f"the core's own checks: {one}" for one in tally["finds"])]; mark.least("words held by a case", len(held), 15); mark.got = [f"{len(held)} of {len(held) + len(others)} words held by a case ({100 * len(held) // max(1, len(held) + len(others))} %)"]
        mark.blind |= {word: f"no case holds `{word}`, and {'without it ' + str(known[word]) + ' wrong promises are believed' if known.get(word) else 'nobody has looked what comes out without it'}" for word in others if word not in why and (known.get(word) or known.get(word) is None)}
        names = lambda what: ", ".join(sorted(what)); harmless = [word for word in others if known.get(word) == 0]
        mark.lines = [f"held: {names(held)}"] + [f"only {len(tally['small'])} small programs that nobody runs notice: " + "; ".join(f"{word} ({one})" for word, one in sorted(tally["small"].items()))] * bool(tally["small"]) + [f"only less is known without: {names(tally['less'])}"] * bool(tally["less"]) + [f"NOBODY NOTICES: {names(tally['nobody'])}"] * bool(tally["nobody"])
        mark.lines += [f"the core's own checks find something without: {names(tally['checks'])}" + f". Of these, no case holds {names({*tally['checks']} & {*others})}" * bool({*tally["checks"]} & {*others})]
        mark.lines += [f"nobody has ever seen a wrong promise believed without: {names(harmless)}"] * bool(harmless) + [f"never said here, so nobody has tried anything: {names(tally['never'])}"] * bool(tally["never"]) + [f"why not: {word}: {why[word]}" for word in sorted(others) if word in why] + [f"{word} has a reason why no case holds it, and {held[word][:120]} does" for word in sorted(held) if word in why]
        mark.why = sorted(held.items()); mark.beside = f"{len(held)} of {len(held) + len(others)} words are held by a case ({100 * len(held) // max(1, len(held) + len(others))} %), and no case would notice without {names(others) or 'any of them'}"
        if os.environ.get("HINTS") and not is_small: all_ = json.load(open(HINTS)) if os.path.exists(HINTS) else {}; all_[self.whose] = dict(sorted(tally["by"].items())); open(HINTS, "w").write(json.dumps(all_, indent=0, sort_keys=True) + "\n")
        return mark
