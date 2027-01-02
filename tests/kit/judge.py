"""The one place that decides. A part of the kit says what it asked, what really happened and what `holds` said, and only what's in here may call an answer right, or a mark fine.

One rule for all of it: **a mark only counts if the kit has seen the thing that it stands for.** So:
- What's missing is a fault and never nothing: no answer, a crash, a time limit, an exit number that doesn't fit, an example that is none.
- An answer only counts as decided if the kit has run what it says. An accusation that nobody here could run (`unshown`) is neither right nor wrong, and never one for the mark. Too many of them are BLIND.
- A mark is only fine if the kit has counted by itself that enough was tested: below the least number it's `too few to judge`, and what never gets decided is BLIND."""
import json, os, re
import base

PROMISES, VERDICTS = ("kept", "open", "broken"), ("ok", "unsure", "mistake")
TRAPS = {-4, -5, -7, -8, -11}  # with these the machine itself stops a program that does something that nobody defines. Then no line about its number is right
NOTHING = float("nan")  # what comes out then: it fits no range
OWN_FAULT = "that's its own fault"  # with these words `holds` says that it broke down over something


def last(name):
    """The function's own name, however a language writes where it belongs: `A.f`, `a::f`, `(*T).f`, `pkg/sub.f`, `A.f(int)`."""
    name = re.sub(r"\s*\([^()]*\)$", "", name) if re.search(r"\w[>\]]?\s*\([^()]*\)$", name) else name
    while (shorter := re.sub(r"(::)?<[^<>]*>|(?<=\w)\[[^\[\]]*\]|`\d+", "", name)) != name: name = shorter  # what it's made for: `f::<i32>`, `A.f<T>`, `f[int]`
    return re.split(r"\.|::|/|\)", name)[-1]


def strange(one):
    """What's wrong with the form of an answer, or nothing."""
    if not isinstance(one, dict) or not isinstance(one.get("file"), str) or "function" not in one: return "no file or no function"
    lines = one.get("types", [])
    if one["function"] is None:
        if not any(isinstance(one.get(key), str) and one[key] for key in ("error", "note", "what")): return "it's about no function, and says nothing"
        lines = [one] if "verdict" in one else []
    else:
        if not one["function"] or not isinstance(one.get("needs"), list) or "open" not in one or one["open"] == "" or not all(isinstance(one.get(key), int) for key in ("first", "last")): return "a part of it is missing"
        if one.get("promise", "kept") not in PROMISES: return f"nobody knows the promise {one['promise']}"
        if one.get("promise") == "kept" and one["open"] is not None: return "kept and open at once"
        if one.get("promise") == "open" and not one["open"] and not one.get("why"): return "it's open and doesn't say why"
    for each in lines:
        if each.get("verdict") not in VERDICTS or not each.get("what") or not isinstance(each.get("line"), int): return f"nobody knows what this says: {each}"
        if each["verdict"] == "unsure" and not each.get("why") and not one.get("error"): return f"unsure, and it doesn't say why: {each}"
        if each["verdict"] == "mistake" and one["function"] is not None and not each.get("at"): return f"a mistake without an example: {each}"


class Answers:
    """All that `holds check` says to one question. `faults`: what's wrong with it as a whole, whatever was asked."""
    def __init__(self, number, out, err):
        self.number, self.said, self.faults, self.err = number, [], [], err; places = set()
        for line in out.splitlines():
            try: one = json.loads(line)
            except ValueError: self.faults.append(f"a line that nobody can read: {line[:300]}"); continue
            if why := strange(one): self.faults.append(f"{why}: {line[:300]}"); continue
            self.said.append(one); place = (one.get("project"), one["file"], one["function"])
            if one["function"] and place in places: self.faults.append(f"two answers for one function, or for two that nobody can tell apart: {line[:300]}")
            places.add(place)
            if OWN_FAULT in line: self.faults.append(f"it broke down: {line[:400]}")
        if number == 3 and not self.said and err: self.said.append({"file": "", "function": None, "error": err[-600:]})
        if number is None: self.faults.append("it never ends")
        elif "panicked" in err: self.faults.append(f"it broke down: {err[-600:]}")
        elif number != self.means(): self.faults.append(f"it ends with {number}, and its answers mean {self.means()}: {err[-300:]}")
    def means(self):
        """The exit number that fits these answers. 3: something can't be checked, 1: something is wrong, 2: something is open."""
        lines = [each for one in self.said for each in ([one] if one["function"] is None else one.get("types", [])) if "verdict" in each]; promises = {one.get("promise") for one in self.said}; verdicts = {each["verdict"] for each in lines}
        if any("error" in one and "verdict" not in one for one in self.said): return 3
        return 1 if "broken" in promises or "mistake" in verdicts else 2 if "open" in promises or "unsure" in verdicts else 0
    def about(self, name): return [one for one in self.said if one["function"] and last(one["function"]) == name]
    def troubles(self): return [one for one in self.said if one["function"] is None and "error" in one]


def ask(top, what, cache, holds=None, seconds=300):
    """Asks `holds check` in a folder. `holds` is the command: the kit's own test puts others there."""
    if gone := [one for one in what if not os.path.exists(os.path.join(top, one))]: raise base.Wrong(f"nobody can ask about {gone[0]}, because it isn't there")
    if top != "/": os.makedirs(top + "/.git", exist_ok=True)  # a project of its own. Otherwise whatever else lies around it in the folder for temporary things has a say
    answers = Answers(*base.call([*(holds or base.HOLDS), "check", "--json", *what], seconds, cwd=top, env={"HOLDS_CACHE": cache}))
    if own := [line for line in answers.err.splitlines() if line.startswith("holds: ")]: raise base.Wrong(f"this `holds` isn't whole, so nobody can judge it: {own[0]}")  # without its solver it decides less, and that isn't the handler's fault
    answers.faults += [f"it says something about a file that isn't there: {json.dumps(one)[:300]}" for one in answers.said if one["file"] and not os.path.exists(os.path.join(top, one.get("project") or "", one["file"])) and (one["function"] or "<" not in one["file"])][:3]; return answers


def fits(line, value):
    """Is this value in the ranges of a line such as `1..=12 | 20`? `(debug)` behind it says in which build."""
    for one in re.sub(r"\((debug|release|[^()]*)\)\s*$", "", line).split("|"):
        found = re.fullmatch(r"\s*(-?\d+)?\s*(\.\.=?)?\s*(-?\d+)?\s*", one)
        if not found or not any(found.groups()): raise base.Wrong(f"nobody can read the ranges in `{line}`")
        low, dots, high = found.groups()
        if not dots and value == int(low) or dots and (low is None or value >= int(low)) and (high is None or value <= int(high) - (dots == "..")): return True
    return False


def named(at):
    """What an example names: {the input: its text}. None if it's no example at all. One reader for all parts, because what one of them only looks past may be rubbish that nobody ever sees. An input without a name is `input 1`."""
    if at == "whatever it gets": return {}
    found = [re.fullmatch(r"(input \d+|\w+) = (.+)", one, re.S) for one in re.split(r", (?=(?:input \d+|\w+) = )", at)]; return {one[1]: one[2] for one in found} if all(found) else None
def numbers_of(at, takes):
    """The same for a function that only gets numbers: ({the input: its number}, why it's no example). `takes(name)`: the numbers that may come in there, as the line for it says, or None if there's no such input."""
    given = {}
    for name, text in (found := named(at) or {}).items():
        line = takes(name)
        if line is None: return {}, f"it names `{name}`, and nothing that comes in is called that"
        if not re.fullmatch(r"-?\d+", text): return {}, f"{name} = {text} is no number"
        if not fits(line, int(text)): return {}, f"{name} = {text} can't come in"
        given[name] = int(text)
    return given, "nobody can read it" if found == {} and at != "whatever it gets" else None


class Judged:
    """`wrong`: [(kind, words)]. `is_loud`, `is_out`: what really happened. `promise`, `verdicts`: what was said, for each line that was asked about. `unbroken`: how many of those lines no run breaks. `unshown`: what `holds` says against such a line,
    and nobody here could run it. `accused`: about how many of them it says that."""
    def __init__(self): self.wrong, self.is_loud, self.is_out, self.promise, self.verdicts, self.count, self.unshown, self.unbroken, self.accused = [], False, False, None, [], [], [], 0, 0
    def is_harmless(self): return not self.is_loud and not self.is_out
    def is_decided(self, prints=False):
        """Has it said something that the kit has seen to be right? Where something loud `prints`, that's about the promise. Where nothing ever does, a promise can't be wrong, and only the number counts."""
        return not self.wrong and not self.unshown and (self.promise in ("kept", "broken") if prints else bool(self.verdicts) and "unsure" not in self.verdicts)
    def is_known(self): return not self.wrong and not self.unshown and bool(self.verdicts) and "unsure" not in self.verdicts


def judge(answers, name, asked, runs, shown=None, effect="prints", unsure_if=()):
    """Compares what `holds` says about one function with what really happened.
    asked: what stands above the function: `uses`, or (`gives` or `calls`, its range). runs: every run of it as (its number or None, did something happen that the line doesn't allow). `effect`: the word for that, and others that would say it as well.
    shown: {an example that `holds` names: the numbers that come out with it, or words for why that's no example, or None if nobody can hand over exactly that}.
    unsure_if: why nobody here can say that a `broken` is wrong: somebody may hand over more than the kit has, or a run doesn't show the needs in question.
    That no run has shown a mistake proves nothing. Only if the kit has run the very example that `holds` names, and it fits, the mistake is none. The same for `broken`: only if these are all runs that there can be."""
    said = (effect,) if isinstance(effect, str) else tuple(effect); found = Judged(); found.is_loud = any(loud for _, loud in runs); there = answers.about(name)
    found.is_out = any(value is not None and not fits(what[1], value) for what in asked if what != "uses" for value, _ in runs)  # what really happened doesn't depend on what anybody says
    if not runs: raise base.Wrong(f"`{name}` never ran, so nobody knows what's right")
    if len(there) > 1 and len({one.get("project") for one in there}) == len(there):  # the same file belongs to several projects, and each answer has to be right
        class Only(Answers):
            def __init__(self, one): self.faults, self.said = [], [one]
        all_ = [judge(Only(one), name, asked, runs, shown, effect, unsure_if) for one in there]; return next((one for one in all_ if one.wrong), all_[0])
    if len(there) != 1:
        found.wrong.append(("silent", f"{len(there) or 'no'} answers for it. {(answers.faults + [json.dumps(one) for one in answers.troubles()] + ['nothing else is said about it'])[0][:600]}")); found.count.append("silent"); return found
    one = there[0]; needs, open_ = one["needs"], one["open"]; takes = f", only if {one['assumes']}" if one.get("assumes") else ""
    if found.is_loud and open_ is None and not {*said} & {*needs}: found.wrong.append(("kept", f"it says that it needs {needs} and nothing else, and a run {said[0]}{takes}"))
    for what in asked:
        before = len(found.unshown); found.unbroken += not (found.is_loud if what == "uses" else any(value is not None and not fits(what[1], value) for value, _ in runs))
        if what == "uses":
            found.promise = one.get("promise"); found.count.append(f"{'loud' if found.is_loud else 'quiet'}: {found.promise or 'silent'}")
            if not found.promise: found.wrong.append(("silent", "nothing about its `uses`"))
            if found.promise == "kept" and found.is_loud and not found.wrong: found.wrong.append(("kept", f"kept, with needs {needs}{takes}"))
            if found.promise == "broken" and not found.is_loud and (unsure_if is True or {*needs} & {*(unsure_if or ())}): found.count.append("broken: nobody could run it"); found.unshown.append(f"it's said to need {needs}")
            elif found.promise == "broken" and not found.is_loud: found.wrong.append(("broken", f"broken, with needs {needs}, and no run does anything that the line doesn't allow"))
            if found.promise == "open": found.count.append(f"open because it {str(open_ or one.get('why'))[:70]}")
            found.accused += len(found.unshown) > before; continue
        kind, line = what; lines = [each for each in one.get("types", []) if each["what"].startswith(kind)]; is_out = any(value is not None and not fits(line, value) for value, _ in runs)
        verdict = "silent" if not lines else next((each for each in ("mistake", "unsure") if any(one["verdict"] == each for one in lines)), "ok"); found.verdicts.append(verdict); found.count.append(f"{kind.split()[0]} {'wrong' if is_out else 'right'}: {verdict}")
        real = sorted({value for value, _ in runs if value is not None and value == value}) + [NOTHING] * any(value != value for value, _ in runs); real = f"real runs give {real if len(real) < 9 else f'{real[0]} to {real[-1]}'}"
        if not lines: found.wrong.append(("silent", f"nothing about its `{kind} {line}`"))
        if verdict == "ok" and is_out: found.wrong.append(("ok", f"`{lines[0]['what']}` is ok{takes}, and {real}"))
        if verdict == "unsure": found.count.append(f"unsure because {str(next(each for each in lines if each['verdict'] == 'unsure').get('why'))[:70]}")
        for each in [each for each in lines if each["verdict"] == "mistake"]:
            got = (shown or {}).get(each["at"])
            if got is None: found.count.append("a mistake: shown by another run" if is_out else "a mistake: nobody could run it"); found.unshown += [f"`{each['what']}` is said to be a mistake at `{each['at']}`"] * (not is_out)
            elif isinstance(got, str): found.wrong.append(("example", f"`{each['what']}` is said to be a mistake at `{each['at']}`, and that's no example: {got}"))
            elif got is not None and all(value is None or fits(line, value) for value in got): found.wrong.append(("example" if is_out else "mistake", f"`{each['what']}` is said to be a mistake at `{each['at']}`, and with that it gives {sorted(set(map(str, got)))[:5]}"))
            else: found.count.append("a mistake: its own example shows it")
        found.accused += len(found.unshown) > before
    return found


class Mark:
    """One line of the verdict, and in `rests` what it rests on, piece by piece. It's worse than fine as long as nobody has counted enough. `is_small`: in the kit's own test, where there's only a little of everything, one is enough to judge."""
    def __init__(self, name, is_small=False): self.name, self.is_small, self.got, self.wrong, self.blind, self.few, self.has_least, self.counted, self.lines, self.rests = name, is_small, [], [], {}, {}, False, {}, [], []
    def enough(self, least): return min(least, 1) if self.is_small else least
    def least(self, what, got, least):
        """So many of these at least, or nobody can judge."""
        self.got.append(f"{got} {what}"); self.has_least |= least > 0; self.counted[what] = got
        if got < self.enough(least): self.few[what] = f"{got} {what}, and it takes {least}"
    def share(self, what, got, of, percent, least):
        """So many percent at least, and that of enough of them."""
        self.got.append(f"{got} of {of} {what} ({100 * got // max(of, 1)} %)"); self.has_least |= least > 0; self.counted[what] = got
        if of < self.enough(least): self.few[what] = f"{of} {what} to look at, and it takes {least}"
        if of and got * 100 < percent * of: (self.blind if of >= self.enough(least) else self.few)[what] = f"only {got} of {of} {what}, and it takes {percent} %"
    def chances(self, what, got, least, is_enough, said=None):
        """So many chances at least to see such a fault, or else it says nothing that nobody has seen one. If enough was tried (`is_enough`), more of the same doesn't help: then this `holds` decides too little of it, and that's blind."""
        self.has_least = True; self.counted[what] = got
        if got < self.enough(least): (self.blind if is_enough else self.few)[what] = said or f"only {got:.0f} chances {what}, and it takes {least}"
    def most(self, what, got, of, percent):
        """So many percent at most: what nobody could look at must not be the rule."""
        self.got.append(f"{got} of {of} {what} ({100 * got // max(of, 1)} %)"); self.counted[what] = got
        if got * 100 > percent * of: self.blind[what] = f"{got} of {of} {what}, and {percent} % is the most"
    def result(self):
        if not self.has_least: raise base.Wrong(f"the mark `{self.name}` counts nothing, so it can't be fine")
        return "WRONG" if self.wrong else "BLIND" if self.blind else "FEW" if self.few else "fine"
    def text(self):
        some = lambda all_: "; ".join([*all_.values()][:8]) + f"; and {len(all_) - 8} more" * (len(all_) > 8)
        result = self.result(); more = [f"{len(self.wrong)} WRONG"] * bool(self.wrong) + ["BLIND: " + some(self.blind)] * bool(self.blind) + ["too few to judge: " + some(self.few)] * bool(self.few)  # all of it, though the result is only the worst
        return f"{result:5}  {self.name}: {', '.join(self.got)}" + "".join(f". {one}" for one in more)
