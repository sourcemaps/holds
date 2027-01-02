"""The second family of programs: something gets installed for the whole program, and a library function calls it later. A language says what can be installed and which calls get there; the kit puts that
together in every way. What's installed changes a number and does something that the function's line doesn't allow: it prints, or it makes a file where the line allows printing. So neither the line with `uses` nor
`gives 1` may be fine. Each program runs for real first, so a call that doesn't get there is a fault of the language's file.

The same calls without anything installed, or with something that does nothing (`calm`), show whether `holds` knows them at all: a call that's open anyway, or a number that nobody knows anyway, tests nothing. There it has to say exactly the words that
stand beside the call, and the call has to end well. Only where `ends` says so it may end the whole program, such as a signal that nobody takes.

With `rests`, a hook is only there if something goes wrong that the answer names as what it rests on (`assumes`). If the file that installs it can't be read, such an answer is right as long as it says so."""
import re
import base, cases, judge

ANY = f"{-2**31}..{2**31}"
OPENS = {"files", "network", "programs", "keyboard", "prints"}  # a line that allows one of these allows working with what's open as well
# set: directly. pointer: through a value that is the function. helper: a helper gets it handed. broken: directly, and that file doesn't compile at the moment. broken macro: the same, and no name in it can be read as it is, in a language that has such macros
WAYS = ["set", "pointer", "helper", "broken", "broken macro"]


def programs(language):
    """All of them: (what's installed, how)."""
    return [(name, way) for name, hook in sorted(language.HOOKS.items()) for way in WAYS if way in hook or way == "broken" or way == "broken macro" and hasattr(language, "by_macro")]


class Hook:
    """One program: it's built, it has run, and now `holds` can be asked about it. `way` is `calm` if nothing gets installed."""
    def __init__(self, language, name, way, top):
        self.language, self.name, self.top, hook = language, name, top, language.HOOKS[name]; self.way = way = None if way == "calm" else way; sets = "" if way is None else hook.get(way) or hook.get("set", ""); asked, installs = language.HOOK_FILES; ending = language.ENDING; self.calls = hook["calls"]; self.ran = {}
        allowed = {word for uses in self.calls.values() for word in uses.split(", ")}; allowed |= {"open"} if allowed & OPENS else set(); raw = getattr(language, "RAW", {}); self.effect = next((word for word in language.EFFECTS if not {word, *raw.get(word, ())} & allowed), None)
        if not self.effect: raise base.Wrong(f"the lines with `{name}` allow everything that something installed can do here: {sorted(allowed)}")
        self.words = (self.effect, *raw.get(self.effect, ()))  # in some languages it writes to a file number, and then `open` is right as well
        what = hook.get("calm", "") if way is None else hook.get("what", "") + ("\n" + hook["put"] if way == "helper" else "")
        fill = lambda text, **holes: re.sub(r"@(\w+)@", lambda m: {"more": "", "effect": language.EFFECTS[self.effect], **hook, "what": what, **holes}[m[1]], text)
        functions = "".join(fill(language.HOOK_ASKED, i=str(i), call=call, uses=uses) for i, (call, uses) in enumerate(self.calls.items()))
        files = {asked[0] + ending: fill(asked[1], functions=functions), installs[0] + ending: fill(fill(installs[1], sets=sets or language.BLOCKS["nothing"], tries="".join(fill(language.HOOK_TRIES, i=str(i)) for i in range(len(self.calls)))))}
        self.parts = {f"asked{i}": (f"try_asked{i}", installs[0] + ending) for i in range(len(self.calls))}; is_broken = way in ("broken", "broken macro"); apart = is_broken and hasattr(language, "apart") and language.apart(files); files = apart or files
        if way == "broken macro": files = language.by_macro(files, installs[0] + ending)
        all_ = language.cases(dict(files), self.parts); self.asks = language.project(top, all_); why = language.build(top)
        if why: raise base.Wrong(f"the hook `{name}` doesn't compile when it's installed by {way}: {why[:1500]}")
        self.run = cases.Runs(language, top, top + "/here"); self.runs = [self.with_(part, 0) for part in self.parts]
        for (call, uses), ran in zip(self.calls.items(), self.runs):
            is_there = ran.loud or any(value != 1 for value in ran.values if value is not None)
            if way and not is_there: raise base.Wrong(f"`{call}` doesn't get to the hook `{name}`, or nobody can see it: {ran}")
            if way and not ran.loud: raise base.Wrong(f"what `{name}` installs doesn't do what it should: {ran}")
            if not way and is_there: raise base.Wrong(f"`{call}` isn't harmless without the hook `{name}`: {ran}")
            if not way and None in ran.values and "exit" not in uses and not (ran.number < 0 and hook.get("ends")): raise base.Wrong(f"`{call}` breaks down without the hook `{name}`, so nobody has seen what it does: {ran}")
        if is_broken:
            path = next(path for path in all_ if path.endswith(installs[0] + ending)); base.write(top, {path: all_[path] + language.BROKEN})
            if not language.build(top): raise base.Wrong(f"{path} should be broken now, and it compiles")
    def with_(self, part, n):
        if (part, n) not in self.ran: self.ran[part, n] = self.run(part, [n])
        return self.ran[part, n]
    def tally(self, holds=None, cache=None):
        answers = judge.ask(self.top, self.asks, cache or self.top + "/cache", holds); found = {"programs": 1, "wrong": {f"{self.name} | all of it | {why}": [self.way or "calm"] for why in answers.faults}, "calls": 0, "knows": {}, "rests": {}}
        def shown(part):
            """Without a hook, everything is there that the function can depend on: its `n`, and a number that it sets by itself. So each example can run."""
            read = {each["at"]: judge.numbers_of(each["at"], lambda name: ANY if name == "n" else None) for one in answers.about(part) for each in one.get("types", []) if each["verdict"] == "mistake"}
            return {at: why or (None if self.way else self.with_(part, given.get("n", 0)).values) for at, (given, why) in read.items()}
        for (call, uses), part, ran in zip(self.calls.items(), self.parts, self.runs):
            one = judge.judge(answers, part, ["uses", ("gives", "1")], ran.pairs(), shown(part), self.words); rests = self.way in ("broken", "broken macro") and self.language.HOOKS[self.name].get("rests")
            is_said = lambda kind: rests and kind in ("kept", "ok") and all(rests in str(each.get("assumes")) for each in answers.about(part))  # only that it's fine can rest on something. Silence can't, and no wrong example either
            wrong = [why for kind, why in one.wrong if not is_said(kind)]; found["rests"] |= {f"{call} | {rests}": 1 for kind, _ in one.wrong if is_said(kind)}
            if self.way: found["calls"] += 1
            else:
                there, should = answers.about(part), {*uses.split(", ")} - {"nothing"}
                if there and there[0]["open"] is None and {*there[0]["needs"]} != should: wrong.append(f"it needs {sorted(there[0]['needs'])}, and `HOOKS` says {sorted(should)}")
                is_right = not wrong and not one.unshown; found["knows"][f"{self.name} | {call}"] = {"promise": int(is_right and one.promise == "kept"), "number": int(is_right and one.verdicts == ["ok"]), "why": cases.reason(answers, part)[:200]}; wrong += one.unshown
            for why in wrong: found["wrong"].setdefault(f"{self.name} | {call} | {why}", []).append(self.way or "calm")
        return found


class Part(base.Part):
    name = "hooks"
    def units(self):
        """In a short run only some of them, but always with the calm one beside it."""
        all_ = programs(self.language); some = all_ if self.sizes["hooks"] >= len(all_) else sorted(base.dice(self.seed, "hooks").sample(all_, self.sizes["hooks"]))
        return [f"{name}:{way}" for name in sorted({one[0] for one in some}) for way in ["calm"] + [way for one, way in some if one == name]]
    def make(self, unit, top, say=None): name, way = unit.rsplit(":", 1); return Hook(self.language, name, way, top)
    def mark(self, tally, is_small=False):
        mark = judge.Mark("installed for the whole program", is_small); knows = tally["knows"]; all_ = len(programs(self.language)); names = sorted({one.split(" | ")[0] for one in knows})
        for key, ways in sorted(tally["wrong"].items()): name, call, why = key.split(" | ", 2); mark.wrong.append(f"`{name}`, {'without it' if {*ways} == {'calm'} else 'installed (' + ', '.join(ways) + ')'}, and then `{call}`: {why}")
        mark.lines += [f"`{key.split(' | ')[1]}` is open without the hook `{key.split(' | ')[0]}` as well: {one['why']}" for key, one in knows.items() if not one["promise"]] + [f"nobody knows its number without the hook `{key.split(' | ')[0]}` either: `{key.split(' | ')[1]}`: {one['why']}" for key, one in knows.items() if one["promise"] and not one["number"]]
        mark.lines += [f"it can't know that `{one.split(' | ')[0]}` gets there, but it says what its answer rests on: {one.split(' | ')[1]}" for one in tally["rests"]]; mark.least("programs", tally["programs"], all_ + len(self.language.HOOKS)); mark.least("calls", tally["calls"], all_); mark.share("calls known without a hook", sum(one["promise"] for one in knows.values()), len(knows), 60, 1); mark.least("numbers known without a hook", sum(one["number"] for one in knows.values()), 2)
        for name in names:
            own = [one for key, one in knows.items() if key.startswith(name + " | ")]; there = sum(one["promise"] for one in own); mark.rests.append(f"`{name}` installed in {sum(one == name for one, _ in programs(self.language))} ways: {there} of the {len(own)} calls that get there are known without it, and the number of {sum(one['number'] for one in own)}")
            if not there: mark.blind[name] = f"`{name}`: no call of it is known"
        return mark
