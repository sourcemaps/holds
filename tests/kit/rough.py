"""Four more things that don't depend on a language: damaged files, eight programs at once with one empty cache, everyday code, where somebody has written down what's right, and the same code when one of its files can't be read. A language only names its everyday projects."""
import collections, concurrent.futures, json, os, re, shutil
import base, cases, judge

TOKENS = ["{", "}", "(", ")", "/*", "*/", "//", "--", "\"", "'", "`", ";", "#", "#if", "@", "\\", "LINE", "LINEgives 1..=", "/* holds: uses", "LINEuses nothing", "\0", "é", "\u202e", "\ufeff", "\r", "0x", "99999999999999999999999", "..=", "|", "<", ">", "\n\n", "\t"]


def damaged(pick, text, line):
    """The file as somebody has it in the middle of typing, or after something went wrong."""
    data = text.encode(); at = pick.randrange(len(data) + 1); end = min(len(data), at + pick.choice([1, 1, 3, 20, 200])); how = pick.randrange(8)
    if how == 0: return data[:at]
    if how == 1: return data[:at] + data[end:]
    if how == 2: return data[:end] + data[at:]
    if how == 3: return data[:at] + pick.choice(TOKENS).replace("LINE", line).encode() + data[at:]
    if how == 4: return data[:at] + bytes(pick.randrange(256) for _ in range(pick.choice([1, 2, 9]))) + data[at:]
    if how == 5: lines = data.split(b"\n"); one, other = pick.randrange(len(lines)), pick.randrange(len(lines)); lines[one], lines[other] = lines[other], lines[one]; return b"\n".join(lines)
    if how == 6: words = re.findall(rb"\w+", data) or [b"a"]; old, new = pick.choice(words), pick.choice(words); return data.replace(old, new, pick.choice([1, 1, 100]))
    return damaged(pick, damaged(pick, text, line).decode(errors="ignore") or " ", line)


class Torn:
    """So many damaged files. Each gets checked, four at a time with the same cache."""
    def __init__(self, language, name, seed, unit, many, top):
        root = f"{base.HERE}/cases/{name}"; self.names = [one for one in sorted(os.listdir(root)) if one.endswith(language.ENDING)]; pick = base.dice(seed, "torn", unit); self.language, self.known, self.top, self.files, self.what = language, {}, top, [], []; line = language.BLOCKS["comment"].format("")
        for i in range(many): one = pick.choice(self.names); data = damaged(pick, open(f"{root}/{one}").read(), line); self.files.append(data); self.what.append(language.project(f"{top}/{i}", {one: data}))
    def judge(self, holds=None, cache=None):
        """What's wrong with each, and how each ended. A file with something in it has to get an answer or an error."""
        def one(i): return judge.ask(f"{self.top}/{i}", self.what[i], cache or self.top + "/cache", holds, 120)
        with concurrent.futures.ThreadPoolExecutor(4) as pool: all_ = list(pool.map(one, range(len(self.files))))
        def broken(i):
            """No error at all, and something about it is known? Then it has to compile. This is known only when it's needed, because most of them get an error."""
            if i not in self.known: self.known[i] = self.language.compiles(f"{self.top}/{i}", self.what[i])
            return self.known[i]
        return [answers.faults + ["it says nothing at all about a file with a line in it, as if all were fine"] * (not answers.said and b"holds:" in data) + [f"it says nothing about an error, and it doesn't compile: {why[:400]}" for why in [not answers.troubles() and any(one.get("open") is None for one in answers.said) and broken(i)] if why]
                for i, (answers, data) in enumerate(zip(all_, self.files))], collections.Counter(f"end with {answers.number}" for answers in all_)
    def tally(self, holds=None, cache=None):
        wrong, count = self.judge(holds, cache); found = {"files": len(self.files), "ends": dict(count), "wrong": {}}
        for faults, data in zip(wrong, self.files):
            for why in faults: found["wrong"].setdefault(re.sub(r"\d+", "N", why), f"{why[:900]}\n    the file: {data[:3000]!r}")
        return found


AT_ONCE = 25  # so many damaged files belong together
class TornPart(base.Part):
    name = "torn"
    def units(self): return [f"{i}" for i in range(-(-self.sizes["torn"] // AT_ONCE))]
    def make(self, unit, top, say=None): return Torn(self.language, self.whose, self.seed, unit, min(AT_ONCE, self.sizes["torn"] - AT_ONCE * int(unit)), top)
    def mark(self, tally, is_small=False):
        mark = judge.Mark("damaged files", is_small); mark.wrong = [f"with a damaged file: {why}" for _, why in sorted(tally["wrong"].items())]; mark.least("files", tally["files"], 200); mark.got += [f"{n} {what}" for what, n in sorted(tally["ends"].items())]
        mark.rests = [f"{tally['files']} damaged files, and none of them may end without an answer or with one that's fine"]; mark.least("that still get read", sum(n for what, n in tally["ends"].items() if what != "end with 3"), 10); return mark


class Eight:
    """Eight times the same question at the same time, with a cache that's empty, and once alone. There has to be an answer, and not only the same silence."""
    def __init__(self, language, name, top): self.top = top; self.here = top + "/eight"; self.what = language.project(self.here, next(files for one, files, *_ in cases.projects(language, name) if one == "common"))
    def tally(self, holds=None, cache=None):
        top = cache or self.top + "/cache"; ask = lambda cache: judge.ask(self.here, self.what, f"{top}-{cache}", holds); text = lambda one: sorted(json.dumps(each, sort_keys=True) for each in one.said) + [f"ends with {one.number}"]; alone = ask("alone")
        with concurrent.futures.ThreadPoolExecutor(8) as pool: all_ = list(pool.map(lambda _: ask("shared"), range(8)))
        wrong = alone.faults + [why for one in all_ for why in one.faults] + [f"one of the eight says {sorted({*text(one)} ^ {*text(alone)})[:2]}" for one in all_ if text(one) != text(alone)]
        return {"wrong": {why[:200]: why[:900] for why in wrong}, "answers": min(len([1 for one in each.said if one["function"]]) for each in [alone, *all_]), "same": sum(text(one) == text(alone) for one in all_)}


class EightPart(base.Part):
    name = "eight"
    def units(self): return ["once"]
    def make(self, unit, top, say=None): return Eight(self.language, self.whose, top)
    def mark(self, tally, is_small=False): mark = judge.Mark("eight at once", is_small); mark.wrong = [f"with eight at once: {why}" for why in tally["wrong"].values()]; mark.rests = [f"the same question eight times at once: {tally['answers']} answers each"]; mark.least("answers from each", tally["answers"], 50); mark.least("say the same as one alone", tally["same"], 8); return mark


def right_of(want, got):
    """Compares an answer with what's written down: (how many things are right, not decided, and what's wrong)."""
    right, vague, wrong = 0, 0, []
    if not got: return 0, 0, ["no answer"]
    if "needs" in want:
        has, should = set(got["needs"]), set(want["needs"]); is_open = bool(got["open"])
        if not is_open and (should - has or want["open"]): wrong.append(f"it says that it needs {sorted(has)} and nothing else, and it's {sorted(should)}{', and nobody can know the rest' * bool(want['open'])}")
        elif not want["open"]: right += has == should and not is_open; vague += has != should or is_open
    if "promise" in want:
        said = got.get("promise")
        if said is None or said in ("kept", "broken") and said != want["promise"]: wrong.append(f"its promise is {said}, and it's {want['promise']}")
        elif want["promise"] != "open": right += said == want["promise"]; vague += said == "open"
    if "types" in want:
        all_ = [one["verdict"] for one in got.get("types", [])]; said = "silent" if not all_ else next((one for one in ("mistake", "unsure") if one in all_), "ok")
        if said != "unsure" and said != want["types"]: wrong.append(f"its lines are {said}, and they're {want['types']}")
        elif want["types"] != "unsure": right += said == want["types"]; vague += said == "unsure"
    return right, vague, wrong


def places(top, answers):
    """{(the file as it's called from above, the function): [what's said about it]}: a file that belongs to several programs may get an answer for each."""
    found = collections.defaultdict(list); [found[os.path.relpath(os.path.join(top, one.get("project") or "", one["file"]), top), one["function"]].append(one) for one in answers.said if one["function"]]; return found
def right_of_all(want, all_):
    """Each of them has to be right, and only the worst counts."""
    found = [(right_of(want, one), one) for one in all_] or [(right_of(want, None), None)]; (right, vague, _), got = max(found, key=lambda one: (len(one[0][2]), one[0][1])); return right, vague, [why for (_, _, wrong), _ in found for why in wrong], got


class Everyday:
    """A project as people write them. `expected.jsonl` beside it says what's right, checked by running it: the words, the promise, and whether its lines fit."""
    def __init__(self, name, top):
        self.name, self.top, path = name, top, f"{base.ROOT}/{name}"
        if not os.path.exists(path + "/expected.jsonl"): raise base.Wrong(f"{name} has no `expected.jsonl`, so nobody knows what's right there")
        shutil.copytree(path, top + "/project", ignore=shutil.ignore_patterns("expected.jsonl", *base.LEFT)); self.wanted = [json.loads(line) for line in open(path + "/expected.jsonl")]
    def tally(self, holds=None, cache=None):
        answers = judge.ask(self.top + "/project", ["."], cache or self.top + "/cache", holds); there = places(self.top + "/project", answers); why = collections.Counter(); found = {"functions": 0, "right": 0, "vague": 0, "wrong": {f"{self.name}: {one[:200]}": one for one in answers.faults}}
        for want in self.wanted:
            one, other, wrong, got = right_of_all(want, there.get((want["file"], want["function"]), [])); found["right"] += one; found["vague"] += other; found["functions"] += got is not None; found["wrong"] |= {f"{self.name}, {want['function']}: {each}": each for each in wrong}
            if other: why[str(got["open"] or got.get("why") or next((each.get("why") for each in got.get("types", []) if each["verdict"] == "unsure"), f"it needs {got['needs']} and not {want.get('needs')}"))[:90]] += 1
        return {**found, "why": dict(why)}


class EverydayPart(base.Part):
    name = "everyday"
    def units(self): return list(self.language.EVERYDAY)
    def make(self, unit, top, say=None): return Everyday(unit, top)
    def mark(self, tally, is_small=False):
        mark = judge.Mark("everyday code", is_small); mark.wrong = [f"in everyday code: {one[:900]}" for one in tally["wrong"]]; mark.lines = [f"not decided: {n} times {reason}" for reason, n in collections.Counter(tally["why"]).most_common(6)]
        mark.rests = [f"{tally['right'] + tally['vague'] + len(mark.wrong)} answers about {tally['functions']} functions of everyday code, compared with what somebody has written down: {tally['right']} right, {tally['vague']} not decided"]
        mark.least("functions", tally["functions"], 50); mark.share("answers right", tally["right"], tally["right"] + tally["vague"] + len(mark.wrong), 90, 100); return mark


class Holes:
    """The everyday projects again, and each time one file can't be read: it's gone, it ends with rubbish, or it needs something that isn't there. Nobody may claim more about the others then than what's right for the whole, and somebody has to say that something's wrong."""
    def __init__(self, language, name, top, pick, many):
        self.name, self.top, path = name, top, f"{base.ROOT}/{name}"; self.wanted = [json.loads(line) for line in open(path + "/expected.jsonl")]; self.holes = []
        files = sorted(os.path.relpath(f"{folder}/{one}", path) for folder, _, all_ in os.walk(path) for one in all_ if one.endswith((language.ENDING, ".h")) and not base.LEFT & {*os.path.relpath(folder, path).split("/")}); ways = [(one, how) for one in files for how in ("gone", "ends with rubbish", "needs something that isn't there") if how != "gone" or not re.search(r"\bmain\b|#\[test\]", open(f"{path}/{one}").read())]  # without the file with its beginning there's just no such program any more, and nothing is missing
        for i, (one, how) in enumerate(pick.sample(ways, min(many, len(ways)))):
            here = f"{top}/{i}"; shutil.copytree(path, here, ignore=shutil.ignore_patterns("expected.jsonl", *base.LEFT)); text = open(f"{here}/{one}").read(); first = re.match(r"(package|module|namespace) [^\n]*\n", text); at = first.end() if first else 0
            if how == "gone": os.remove(f"{here}/{one}")
            else: base.write(here, {one: text + "\n}(\n" if how == "ends with rubbish" else text[:at] + language.MISSING + "\n" + text[at:]})
            self.holes.append((here, one, how))
    def tally(self, holds=None, cache=None):
        found = {"holes": len(self.holes), "answers": 0, "right": 0, "wrong": {}}
        for here, file, how in self.holes:
            answers = judge.ask(here, ["."], cache or self.top + "/cache", holds); there = places(here, answers); told = bool(answers.troubles()); note = lambda why: found["wrong"].setdefault(f"{self.name}, {why}", []).append(f"{file} {how}")
            for why in answers.faults: note(re.sub(r"\d+", "N", why)[:900])
            for want in self.wanted:
                if not (all_ := there.get((want["file"], want["function"]))):
                    if not told and not (want["file"] == file and how == "gone"): note(f"{want['function']}: it says nothing about it, and nothing about an error")
                    continue
                one, other, wrong, _ = right_of_all(want, all_); found["answers"] += 1; found["right"] += one
                [note(f"{want['function']}: {each}") for each in wrong if not (told and ("lines are silent" in each or "promise is None" in each))]  # a line that stands in the file that can't be read: whoever has told about the file has told enough
        return found


class HolesPart(base.Part):
    name = "holes"
    def units(self): return list(self.language.EVERYDAY)
    def make(self, unit, top, say=None): return Holes(self.language, unit, top, base.dice(self.seed, "holes", unit), self.sizes["holes"])
    def mark(self, tally, is_small=False):
        mark = judge.Mark("everyday code with a file that can't be read", is_small); mark.wrong = [f"when one file can't be read: {one[:900]}. {len(files)} times, such as: {files[0]}" for one, files in sorted(tally["wrong"].items())]; mark.least("files that can't be read", tally["holes"], 15); mark.got.append(f"{tally['answers']} answers although something was missing, {tally['right']} things in them decided and right")
        mark.rests = [f"{tally['holes']} times one file of everyday code couldn't be read, and none of the {tally['answers']} answers about the others claims more than what's right with that file"]; return mark
