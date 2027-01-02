"""The generator for all languages. The kit owns what's random, the flow of a program and the running. A language's file only has the building blocks, and `judge.py` decides.

A program has something harmless in a room, and something may exchange it for something loud before the function looks into the room again. Each function goes like this:
    where the room comes from  ->  who else gets to know it  ->  who changes what's in it  ->  how it's looked at
and then pieces of it move into helpers, closures, loops, `if` and `catch`. Everything runs for real in several worlds (what it's handed, what happened before, what another thread does).
If something loud comes out in any world, nobody may say that it's kept; if a world gives another number, nobody may say that the line with the number is ok.
What's wrong gets smaller, one step after the other, until nothing can be left out, so the same fault comes out as the same small program."""
import collections, itertools, re, types
import base, enough, judge

# A step has holes, and each hole takes a value of one kind. T: what lies in a room. R: a room. H: something that has a room in it. Q: code that changes what it can reach.
# K: code that gets a room. N: a number. B: raw bytes or a number that `p` is made of, in languages where that goes. `out`: the step makes a new name, of this kind
VALUES = {
    "first": ("T", {}), "get": ("T", {"r": "R"}), "in": ("R", {"h": "H"}), "kept": ("R", {}), "still": ("R", {}), "table": ("R", {"n": "N"}), "either": ("R", {"n": "N", "r": "R", "s": "R"}), "hold": ("H", {}), "raw": ("T", {"b": "B"}),
    "use": ("N", {"t": "T"}), "use room": ("N", {"r": "R"}),
}
STEPS = {
    "new": ({"t": "T"}, "R"), "empty": ({}, "R"), "copy": ({"r": "R"}, "R"), "room": ({"r": "R"}, "R"), "holder": ({"r": "R"}, "H"), "value": ({"t": "T"}, "T"), "put": ({"r": "R", "t": "T"}, None), "into": ({"r": "R", "s": "R"}, None),
    "put in": ({"h": "H", "r": "R"}, None), "keep": ({"r": "R"}, None), "hand": ({"k": "K", "r": "R"}, None), "callback": ({}, "K"), "put raw": ({"r": "R", "b": "B"}, None), "act": ({"q": "Q"}, None), "library": ({"q": "Q"}, None), "library reads": ({"r": "R"}, None), "library writes": ({"r": "R", "t": "T"}, None), "wait": ({}, None), "throw": ({}, None), "give": ({"e": "N"}, None),
}
AROUND = {"if": {"n": "N"}, "loop": {}, "closure": {}, "catch": {}, "finally": {}}
INPUTS = {"p": "T", "q": "Q", "k": "K", "h": "H", "n": "N", "b": "B"}
def inputs(blocks): return {name: kind for name, kind in INPUTS.items() if kind in blocks["types"]}
# The worlds: 1 what's handed over is loud, 2 `q` changes everything that it can reach, 4 `k` keeps the room, 8 `h` is one that everybody knows, 16 everything has changed before, 32 the other thread changes everything, 64 `h` has something loud in it
WORLDS = [(0, 0), (0, 5), (1, 0), (1, 5), (14, 0), (14, 5), (16, 0), (44, 0), (44, 5), (63, 5), (64, 0), (64, 5)]; LOUDS = sorted({m for m, _ in WORLDS})
NULLS, GIVEN = {"p": 128, "q": 256, "k": 512, "h": 1024, "b": 8192}, {"p": 2048, "b": 4096}  # only for examples: this one is null (if the blocks have `nulls`, and then the program has to do that for each of these that the language has), or it's exactly this number (if they have `given p` or `given b`)
PARTS = [("KINDS", "inside"), ("ROOMS", "room"), ("WAITS", "wait"), ("HOLDERS", "holder")]  # what a program has one of each


class Step:
    def __init__(self, what, holes=None, out=None, body=None, choice=0, kind=None): self.what, self.holes, self.out, self.body, self.choice, self.kind = what, holes or {}, out, body, choice, kind
    def copy(self): return Step(self.what, dict(self.holes), self.out, self.body and [one.copy() for one in self.body], self.choice, self.kind)
    def all(self): return [self] + [deep for one in self.body or [] for deep in one.all()]


def names(value):
    """The names in a value. A value is a name, or (what, choice, {hole: value})."""
    return [value] if isinstance(value, str) else [one for hole in value[2].values() for one in names(hole)]
def used(steps):
    found = []
    for one in steps:
        inner = [n for hole in one.holes.values() for n in names(hole)] + (used(one.body) if one.body is not None else [])
        for n in inner: found += [n] * (n not in found)
    own = {one.out for one in steps if one.out}
    return [one for one in found if one not in own]
def answers(steps):
    """Does the function end here, also if that's in a helper?"""
    return bool(steps) and (steps[-1].what == "give" or steps[-1].what == "call" and answers(steps[-1].body))
def made(steps): return [one.out for one in steps if one.out]
def reaches(steps):
    """Does it look at something that others can have changed, or give something away? Then an example doesn't say all."""
    def deep(value): return not isinstance(value, str) and (value[0] in ("kept", "still", "table", "hold") or any(map(deep, value[2].values())))
    return any(one.what in ("keep", "hand") or any(map(deep, one.holes.values())) for each in steps for one in each.all())


def touched(steps):
    """All blocks that these steps are made of."""
    found = set()
    def value(one):
        if not isinstance(one, str): found.add(one[0]); [value(inner) for inner in one[2].values()]
    for each in steps:
        for one in each.all(): found.add(one.what); [value(inner) for inner in one.holes.values()]
    return found
# Which blocks stand for which part of a program. A language's file may keep them wherever it likes, such as in `BLOCKS` if they're the same for all holders
BELONGS = {"KINDS": {"use", "use room", "raw"}, "ROOMS": {"new", "empty", "put", "put raw", "get", "copy", "into", "walk"}, "WAITS": {"wait"}, "HOLDERS": {"holder", "in", "put in", "hold"}}
def parts_in(language, program, steps):
    """Which parts of its program a function really has in it. Only those can tell whether `holds` knows that part."""
    there = touched(steps); return [f"{what} `{one}`" for (name, what), one in zip(PARTS, program) if there & BELONGS[name]]


class Writer:
    """Turns steps into text, with the blocks of a language. Blocks are templates; if there are several, `choice` says which one."""
    def __init__(self, blocks, name): self.blocks, self.name, self.helpers, self.count = blocks, name, [], 0
    def fresh(self, what): self.count += 1; return f"{what}{self.count}"
    def pick(self, what, choice, is_lasting=False):
        found = is_lasting and self.blocks.get("lasting", {}).get(what) or self.blocks.get(what)
        if found is None: raise base.Wrong(f"there's no block for `{what}`")
        return found[choice % len(found)] if isinstance(found, list) else found
    def value(self, one):
        if isinstance(one, str): return one
        what, choice, holes = one
        return self.pick(what, choice).format(**{hole: self.value(inner) for hole, inner in holes.items()})
    def fill(self, template, holes, body=None):
        """`{body}` stands in a line of its own, and what goes in gets as far to the right."""
        lines = []
        for line in template.split("\n"):
            if line.strip() == "{body}": lines += [line[:line.index("{")] + one for one in body or [self.blocks["nothing"]]]
            else: lines += line.format(**holes).split("\n")
        return lines
    def steps(self, steps, kinds, is_last=False, is_end=True):
        """`is_end`: nothing comes behind these steps in the whole function. Otherwise a room has to last longer than the body that it's made in."""
        lines, is_end = [], is_end and answers(steps)
        for one in steps:
            holes = {hole: self.value(inner) for hole, inner in one.holes.items()}
            if one.what == "call": lines += self.called(one, kinds, is_end and one is steps[-1])
            elif one.body is not None: lines += self.fill(self.pick(one.what, one.choice), {**holes, "x": self.fresh("x"), "y": self.fresh("y")}, self.steps(one.body, kinds, False, False))
            else: lines += self.fill(self.pick(one.what, one.choice, not is_end), {**holes, "x": one.out or self.fresh("x"), "y": self.fresh("y"), "z": self.fresh("z")})
            if one.out: kinds[one.out] = one.kind
        if not is_last and self.blocks["nothing"]: lines.append(self.blocks["nothing"])
        return lines
    def called(self, one, kinds, is_end):
        """The body moves into a function of its own. It gets what it uses, and gives back the one name that's needed behind it, or the answer."""
        helper = f"{self.name}_{self.fresh('h')}"; takes = used(one.body); gives = "N" if answers(one.body) else one.kind if one.out else None; inner = dict(kinds)
        body = self.steps(one.body, inner, bool(gives), is_end)
        if gives and gives != "N": body += self.fill(self.pick("give", 0), {"e": one.out})
        self.function(helper, takes, gives, body, kinds)
        wants = "".join(kinds[t] for t in takes) + ">" + (gives or ""); fits = [(before, text) for fit, before, text in self.blocks["calls"] if re.fullmatch(fit, wants)]
        before, text = fits[one.choice % len(fits)]; types = self.blocks["types"]
        holes = {"f": helper, "x": self.fresh("x"), "args": self.blocks["between"].join(takes) or self.blocks.get("no args", ""), "types": self.blocks.get("between types", ", ").join(types[kinds[t]] for t in takes) or self.blocks.get("no types", ""), "gives": types[gives], "params": self.params(takes, kinds)}
        lines = self.fill(before, holes) if before else []; text = text.format(**holes)
        if gives == "N": return lines + self.fill(self.pick("give", 0), {"e": text})
        if gives: return lines + self.fill(self.blocks["name"], {"x": one.out, "type": types[gives], "e": text})
        return lines + self.fill(self.blocks["do"], {"e": text})
    def params(self, takes, kinds): return self.blocks.get("between params", ", ").join(self.blocks["param"].format(x=t, type=self.blocks["types"][kinds[t]]) for t in takes) or self.blocks.get("no params", "")
    def function(self, name, takes, gives, body, kinds):
        self.helpers += self.fill(self.blocks["function"], {"f": name, "params": self.params(takes, kinds), "gives": self.blocks["types"][gives]}, body)


def text_of(blocks, name, steps, lines):
    """One function with its helpers, and `lines` in comments above it."""
    writer = Writer(blocks, name); takes = inputs(blocks); body = writer.steps(steps, dict(takes), True); holes = {"f": name, "params": writer.params(list(takes), takes), "gives": blocks["types"]["N"]}
    whole = writer.fill(blocks["asked"], holes, body); indent = re.match(r"\s*", whole[0])[0]
    return plain(blocks, "\n".join(writer.helpers + [indent + blocks["comment"].format(one) for one in lines] + whole) + "\n")


def plain(blocks, text):
    """`@name@` stands for the block with that name."""
    for _ in range(4): text = re.sub(r"@(\w[\w ]*)@", lambda one: blocks[one[1]], text)
    return text


SMALL = .3  # so many are small ones: people write those, and `holds` decides more of them, so a wrong answer shows more easily
def scene(pick, has):
    """The steps of one function. `has(what)`: can this language do that at all?"""
    count = itertools.count(); fresh = lambda what: f"{what}{next(count)}"; steps, any_ = [], lambda: pick.randrange(1000)
    def step(what, out=None, **holes): one = Step(what, holes, out and fresh(out[0]), None, any_(), out and out[1]); steps.append(one); return one.out
    value = lambda what, **holes: (what, any_(), holes); first = value("first"); is_small = pick.random() < SMALL
    # Where the room comes from, and by which ways it can be reached
    origin = pick.choice(["new"] * 6 + ["kept", "still", "table", "hold", "handed"])
    room = step("new", ("r", "R"), t=first) if origin == "new" else {"kept": value("kept"), "still": value("still"), "table": value("table", n="n"), "hold": value("in", h=value("hold")), "handed": value("in", h="h")}[origin]
    ways = [room]; others = origin not in ("new", "handed")
    def way(): return pick.choice(ways + ways[-1:] * 2)
    # Who else gets to know it
    for _ in range(pick.choice([0, 1, 1] if is_small else [0, 1, 1, 1, 2, 2, 3])):
        what = pick.choice(["keep", "put in h", "put in h", "put in hold", "put in own", "put in own", "hand", "callback", "holder", "holder", "room", "either"])
        if what == "keep": step("keep", r=way()); ways.append(value("kept")); others = True
        elif what == "put in h": step("put in", h="h", r=way()); ways.append(value("in", h="h")); others = True
        elif what == "put in hold": step("put in", h=value("hold"), r=way()); ways.append(value("in", h=value("hold"))); others = True
        elif what == "put in own": w = step("holder", ("w", "H"), r=step("new", ("r", "R"), t=first)); step("put in", h=w, r=way()); ways.append(value("in", h=w))
        elif what == "hand": step("hand", k="k", r=way()); others = True
        elif what == "callback" and has("callback"):  # it comes first, so that a helper can get it and make the room by itself
            own = step("callback", ("k", "K")); steps.insert(0, steps.pop()); step("hand", k=own, r=way()); ways.append(value("kept")); others = True
            if pick.random() < .4: step("wait")
        elif what in ("holder", "callback"): ways.append(value("in", h=step("holder", ("w", "H"), r=way())))
        elif what == "room": ways.append(step("room", ("r", "R"), r=way()))
        else: ways.append(value("either", n="n", r=way(), s=way() if pick.random() < .6 else value("kept")))
    # Who changes what's in it
    changes = ["put", "put", "into", "thrown"] + ["act", "library", "wait", "wait", "wait", "nobody"] * others + ["wait"] * (1 if others else 4) + ["nobody"] + ["library reads", "library writes"] * has("library reads")
    for _ in range(1 if is_small else pick.choice([1, 1, 1, 2])):
        what = pick.choice(changes); loud = pick.choice(["p"] * 4 + [first])
        if has("raw") and pick.random() < .15: loud = value("raw", b="b")
        if what == "put" and has("put raw") and pick.random() < .3: step("put raw", r=way(), b="b")
        elif what == "put": step("put", r=way(), t=loud)
        elif what == "into": step("into", r=way(), s=step("new", ("r", "R"), t=loud))
        elif what == "thrown" and has("catch") and has("throw") and pick.random() < .35:
            # A helper makes a room, somebody else's holder gets it, and it changes right before the crash
            w = step("holder", ("w", "H"), r=step("new", ("r", "R"), t=first)); here = len(steps); inside = step("new", ("r", "R"), t=first); step("put in", h=w, r=inside); late = len(steps); step("put", r=inside, t=loud); step("throw"); end = steps[late:]; del steps[late:]
            steps.append(Step("if", {"n": "n"}, None, end, any_())); inner = steps[here:]; del steps[here:]
            steps.append(Step("catch", {}, None, [Step("call", {}, None, inner, any_())], any_())); ways.append(value("in", h=w))
        elif what == "thrown" and has("catch") and has("throw"):
            here = len(steps); step("put", r=way(), t=loud); step("throw"); inner = steps[here:]; del steps[here:]
            if pick.random() < .5: inner = [Step("if", {"n": "n"}, None, inner, any_())]
            if pick.random() < .4 and here:  # what comes before may belong to it, if nobody needs its names later
                start = pick.randrange(here); end = steps[start:]
                if not set(made(end)) & {n for one in ways for n in names(one)} or pick.random() < .7:
                    left = [one for one in ways if not set(names(one)) & set(made(end))]
                    if left: ways[:] = left; inner = end + inner; del steps[start:]
            if pick.random() < .6: inner = [Step("call", {}, None, inner, any_())]
            steps.append(Step("catch", {}, None, inner, any_()))
        elif what in ("act", "library"): step(what, q="q")
        elif what == "library reads": step(what, r=way())
        elif what == "library writes": step(what, r=way(), t=loud)
        elif what == "wait": step("wait")
    # How it's looked at
    room = way()
    if pick.random() < .25: room = step("copy", ("r", "R"), r=room)
    if pick.random() < .25: room = value("in", h=step("holder", ("w", "H"), r=room))
    if pick.random() < .15 and has("use room"): step("give", e=value("use room", r=room))
    else: step("give", e=value("use", t=step("value", ("t", "T"), t=value("get", r=room)) if pick.random() < .3 else value("get", r=room)))
    if steps[0].what == "callback" and pick.random() < .5: steps[1:] = [Step("call", {}, None, steps[1:], any_())]  # all the rest in a helper that gets it
    for _ in range(pick.choice([0, 0, 1] if is_small else [0, 1, 1, 2, 3, 4])): steps = moved(pick, has, steps)
    return steps


def moved(pick, has, steps, out=None):
    """Some steps in a row go into a helper, a closure, an `if`, a loop or a `catch`, or that happens deeper inside."""
    deep = [one for one in steps if one.body]
    if deep and pick.random() < .4:
        one = pick.choice(deep); one.body = moved(pick, has, one.body, one.out); return steps
    start = pick.randrange(len(steps)); end = pick.randint(start + 1, len(steps)); inner = steps[start:end]; needed = [one for one in made(inner) if one == out or one in used(steps[end:])]; gives = answers(inner)
    what = pick.choice(["call"] * 6 + [one for one in AROUND if has(one)])
    if what == "call" and len(needed) < 2 and not (gives and needed):
        new = Step("call", {}, needed[0] if needed else None, inner, pick.randrange(1000), next((one.kind for one in inner if needed and one.out == needed[0]), None))
    elif what != "call" and not needed and not gives: new = Step(what, {hole: "n" for hole in AROUND[what]}, None, inner, pick.randrange(1000))
    else: return steps
    return steps[:start] + [new] + steps[end:]


def smaller(steps):
    """Everything that's one piece less: without a step, without something around others, or with a simpler value."""
    for at, one in enumerate(steps):
        before, behind = steps[:at], steps[at + 1:]
        if not answers([one]): yield before + behind
        if one.body:
            yield before + one.body + behind
            for body in smaller(one.body):
                new = one.copy(); new.body = body; yield before + [new] + behind
        if one.out and one.what in ("room", "value", "copy", "holder"):  # what it stands for goes in instead of the name
            inner = next(iter(one.holes.values())); swap = lambda v: v if isinstance(v, str) and v != one.out else inner if v == one.out else inner if v[0] == "in" and v[2]["h"] == one.out else (v[0], v[1], {k: swap(x) for k, x in v[2].items()})
            if one.what != "holder" or all(v[0] == "in" for v in _with(behind, one.out)): yield before + _swapped(behind, swap)
        for hole, v in one.holes.items():
            for less in _less(v):
                new = one.copy(); new.holes[hole] = less; yield before + [new] + behind
        if one.choice: new = one.copy(); new.choice = 0; yield before + [new] + behind
def _less(value):
    if isinstance(value, str): return
    what, choice, holes = value
    if choice: yield (what, 0, holes)
    if what == "either": yield holes["r"]; yield holes["s"]
    for hole, inner in holes.items():
        for less in _less(inner): yield (what, choice, {**holes, hole: less})
def _with(steps, name):
    """The innermost values around a name."""
    def look(v): return [] if isinstance(v, str) else ([v] if name in v[2].values() else []) + [deep for inner in v[2].values() for deep in look(inner)]
    return [found for one in steps for hole in one.holes.values() for found in ([("", 0, {})] if hole == name else look(hole))] + [found for one in steps if one.body for found in _with(one.body, name)]
def _swapped(steps, swap):
    steps = [one.copy() for one in steps]
    for one in steps:
        one.holes = {hole: swap(v) for hole, v in one.holes.items()}; one.body = one.body and _swapped(one.body, swap)
    return steps


def is_whole(steps, known=INPUTS):
    """Does every name stand behind the place where it's made? And does a helper give back at most what it can?"""
    known = set(known)
    for at, one in enumerate(steps):
        if any(n not in known for hole in one.holes.values() for n in names(hole)): return False
        if one.body is not None:
            if not one.body or not is_whole(one.body, known): return False
            if one.what == "call" and one.out and one.out not in made(one.body): return False
        if one.out: known.add(one.out)
    return True


def shape(steps):
    """The same for two functions that only differ in names and in the choice between blocks that do the same."""
    known = {}
    def value(v): return known.setdefault(v, len(known)) if isinstance(v, str) else (v[0], *(value(inner) for inner in v[2].values()))
    def all_(steps): return tuple((one.what, *(value(v) for v in one.holes.values()), *(all_(one.body) if one.body else ()), one.out and value(one.out)) for one in steps)
    return all_(steps)


def whole(language, parts):
    """All blocks of one program, with every way to write each of them. `parts`: what lies in a room, what a room is, how one waits, and what has a room in it."""
    blocks = dict(language.BLOCKS)
    for (name, _), one in zip(PARTS, parts): blocks.update(getattr(language, name)[one])
    if not language.KINDS[parts[0]].get("use room") or blocks["use room"] is True: blocks.pop("use room", None)  # some rooms can be looked at as a whole, if what lies in there can be asked something
    if walks := [one.replace("@each@", ways_of(blocks, "use")[0].replace("{t}", "one")) for one in ways_of(blocks, "walk")]: blocks["use room"] = [*ways_of(blocks, "use room"), *walks]  # and through others one can go from one to the next
    blocks["can be given"] = [name for name in GIVEN if f"given {name}" in blocks]  # the kit can only hand over a number if the language's file says how. Otherwise something has to stand there that compiles
    for name in GIVEN: blocks.setdefault(f"given {name}", blocks.get(f"instead of {name}", ""))
    if hasattr(language, "finish"): language.finish(blocks)
    # What the library asks may also be something that everybody knows, and that only reads the room, or puts something into it
    for what in "reads", "writes":
        if what in blocks: blocks[f"library {what}"] = [one.replace("{q}", blocks[what]) for one in ways_of(blocks, "library")]
    return blocks
def ways_of(blocks, what): found = blocks.get(what, []); return found if isinstance(found, list) else [found]
def left_out(language):
    """What others have and this language's file hasn't, so nobody has tried it here."""
    there = {key for kind in language.KINDS for room in fitting(language, kind) for key, what in whole(language, (kind, room, min(language.WAITS), min(language.HOLDERS))).items() if what}
    return [one for one in [*VALUES, *STEPS, *AROUND] if one not in there and one not in ("call",)]
def fitting(language, kind): return sorted(one for one, room in language.ROOMS.items() if room.get("only", kind) == kind)


def programs(language, pick):
    """What each program has, for ever: each part comes up as often as any other."""
    def deck(all_):
        while True: yield from pick.sample(sorted(all_), len(all_))
    kinds, waits, holders = deck(language.KINDS), deck(language.WAITS), deck(language.HOLDERS); rooms = {one: deck(fitting(language, one)) for one in language.KINDS}
    for kind in kinds:
        program = kind, next(rooms[kind]), next(waits), next(holders)
        if {f"{name} `{one}`" for (_, name), one in zip(PARTS, program)}.isdisjoint(getattr(language, "OPEN", {})) or pick.random() < .3: yield program  # with what nobody can decide, only enough to notice if that changes
def some_ways(pick, blocks):
    """Each program only has some of the ways to write something: one that nobody can decide would open many of the others in the same program."""
    return {what: pick.sample(ways, pick.choice([1, 1, 2])) if isinstance(ways, list) and len(ways) > 1 and all(isinstance(one, str) for one in ways) and pick.random() < .6 else ways for what, ways in blocks.items()}


class Batch:
    """Some functions in one program: what really happens in every world, and what `holds` says."""
    def __init__(self, language, blocks, scenes, top):
        self.language, self.blocks, self.scenes, self.top, self.names, self.known = language, blocks, scenes, top, [f"f{i}" for i in range(len(scenes))], {}
        self.write(top + "/run", [[]] * len(scenes)); why = language.build(top + "/run")
        if why: raise base.Wrong(f"it doesn't compile, so a block is wrong: {why[:3000]}")
        if stuck := [i for i, one in enumerate(self.run([(i, *WORLDS[0], 0, 0) for i in range(len(scenes))])) if one[2] == "it never ends"]: raise base.Wrong(f"it never ends, though nothing happens, so a block is wrong (is there a lock that it takes twice?)\n{self.text(stuck[0])}")  # at once: in all worlds together it would take half an hour
        got = self.run([(i, m, n, 0, 0) for i in range(len(scenes)) for m, n in WORLDS]); many = len(WORLDS); self.worlds = [got[i * many:(i + 1) * many] for i in range(len(scenes))]
        self.usual = [one[0][0] for one in self.worlds]  # the first world, where nothing happens
        self.what = self.write(top + "/check", [[f"uses {language.ALLOWED}"] + [f"gives {number}"] * (number is not None) for number in self.usual])
    def text(self, i): return text_of(self.blocks, "f", self.scenes[i], [])
    def write(self, top, lines):
        functions = "\n".join(text_of(self.blocks, name, steps, above) for name, steps, above in zip(self.names, self.scenes, lines)); text = self.blocks["program"].replace("@functions@", functions).replace("@all@", self.blocks["between all"].join(self.blocks["entry"].format(f=one) for one in self.names))
        return self.language.project(top, {self.language.MAIN: plain(self.blocks, text)})
    def run(self, jobs):
        """What comes out of each job, that's a function in a world: (its number or None, was it loud, how it ended: "" for well). The same job always gives the same, so it runs once."""
        new = [*dict.fromkeys(one for one in jobs if one not in self.known)]; self.known.update(zip(new, self.really(new))); return [self.known[one] for one in jobs]
    def really(self, jobs):
        """One that breaks down takes the program with it, so the program begins anew with the next job."""
        got = []
        while len(got) < len(jobs):
            rest = jobs[len(got):len(got) + 10000]; number, out, err = base.call([*self.language.command(self.top + "/run"), *[str(one) for job in rest for one in job]], 60, cwd=self.top + "/run"); done = []
            for line in out.splitlines():
                if re.fullmatch(r"@\d+", line):
                    if int(line[1:]) != len(done): raise base.Wrong(f"the program says {line} instead of @{len(done)}")
                    done.append([None, False, "it says nothing"])
                elif done and line == "LOUD": done[-1][1] = True
                elif done and re.fullmatch(r"=-?\d+", line): done[-1][0] = int(line[1:]); done[-1][2] = ""
                elif done and line == "crash": done[-1][2] = "crash"
            if not done or number == 0 and len(done) < len(rest): raise base.Wrong(f"the program ends with {number} after {len(done)} of {len(rest)} jobs: {err[-800:]}")
            if number is None and len(done) > 1: done.pop()  # there was no time left for it, so it gets its own
            elif number != 0: done[-1][0] = judge.NOTHING if number in judge.TRAPS else None; done[-1][2] = "it never ends" if number is None else f"it breaks down with {number}: {err[-300:]}"
            got += done
        return got
    def broken(self):
        """What a block does that isn't allowed: only something caught may end early, and nothing may be loud where nothing happens."""
        for i, worlds in enumerate(self.worlds):
            for (m, n), (_, is_loud, how) in zip(WORLDS, worlds):
                if how not in ("", "crash"): return i, f"in world {m} with {n}, {how}"
                if is_loud and m == 0: return i, "it's loud where nothing happens"
        return None
    def fits(self, i, numbers): return all(number is None or number == self.usual[i] for number in numbers)
    def judge(self, holds=None, cache=None):
        """What's wrong with the answers as a whole, and `Judged` for each function."""
        answers = judge.ask(self.top + "/check", self.what, cache or self.top + "/cache", holds); left, shown, exact, more = [], [{} for _ in self.scenes], {}, {}; takes = inputs(self.blocks)
        for i, name in enumerate(self.names):
            for at in sorted({each["at"] for one in answers.about(name) for each in one.get("types", []) if each["verdict"] == "mistake"}):
                said = judge.named(at)
                if said is None or {*said} - {*takes}: shown[i][at] = "it names nothing that this function gets"; continue
                if {who for who, text in said.items() if text == "null"} - {*(NULLS if "nulls" in self.blocks else ())}: shown[i][at] = "this can't be null here"; continue  # `null` is how `holds` writes it, in every language
                given = {name: int(text) for name, text in said.items() if re.fullmatch(r"-?\d+", text) and (name == "n" or name in self.blocks["can be given"])}
                if far := [name for name, value in given.items() if not -2**31 <= value < 2**31]: shown[i][at] = f"{far[0]} = {given[far[0]]} can't come in"; continue
                nulls = [name for name, text in said.items() if text == self.blocks.get("nulls")]; bits = sum(NULLS[name] for name in nulls) + sum(GIVEN[name] for name in given if name in GIVEN)
                exact[i, at] = {*used(self.scenes[i])} <= {"n", *self.blocks["can be given"], *given, *nulls} and not {name for name in said if name not in (*given, *nulls)} and not reaches(self.scenes[i])  # has the kit handed over all that it can depend on? A number that the example doesn't name may be any
                shown[i][at] = [number for (_, there), (number, _, _) in zip(WORLDS, self.worlds[i]) if not bits and given.get("n", there) == there]  # what lies in the memory isn't said, so any world will do
                if self.fits(i, shown[i][at]): left.append((i, at, bits, *(given.get(name, 0) for name in "npb")))
        for some in LOUDS[:1], LOUDS[1:]:  # most show it at once
            jobs = [(i, at, (i, m | bits, *given)) for i, at, bits, *given in left for m in some]
            for (i, at, _), (number, _, _) in zip(jobs, self.run([one[2] for one in jobs])): shown[i][at].append(number)
            left = [one for one in left if self.fits(one[0], shown[one[0]][one[1]])]
        for i, at in [(i, at) for i, at, *_ in left if not exact[i, at]]: shown[i][at] = None  # somebody may know what else to hand over
        for (i, at), is_exact in exact.items():  # what the function looks at stands in its example, so with that it's always the same
            if is_exact and (fine := [number for number in shown[i][at] if number is not None and number == self.usual[i]]) and not self.fits(i, shown[i][at]): shown[i][at] = f"it leaves out what makes the difference, and with what it says the function also gives {fine[0]}"
        accused = [i for i, name in enumerate(self.names) if any(one.get("promise") == "broken" for one in answers.about(name)) and not any(is_loud for _, is_loud, _ in self.worlds[i])]
        every = [(m, n) for m in range(128) for n in (0, 5)]  # nobody says how it gets there, so it has to be possible in none of all worlds
        for (i, _), got in zip([(i, one) for i in accused for one in every], self.run([(i, m, n, 0, 0) for i in accused for m, n in every])): more.setdefault(i, []).append(got)
        lines = lambda i: ["uses"] + [("gives", str(self.usual[i]))] * (self.usual[i] is not None)
        return answers.faults, [judge.judge(answers, name, lines(i), [(number, is_loud) for number, is_loud, _ in self.worlds[i] + more.get(i, [])], shown[i], unsure_if=i in more and self.unsure_if(i)) for i, name in enumerate(self.names)]
    def unsure_if(self, i):
        """Why nobody here can say that a `broken` about this function is wrong. Somebody could hand over more than the kit has, other than a number: that the kit has seen it all is only true for what comes from the function itself.
        Or it needs a word that no run can show (`HIDDEN`), and there really is something in this function that could need it."""
        handed = {*used(self.scenes[i])} - {"n"} - ({"p"} if "p" in self.blocks["can be given"] else set()); text = self.text(i)
        return bool(handed) or reaches(self.scenes[i]) or [word for word, where in getattr(self.language, "HIDDEN", {}).items() if re.search(where, text)]


def guilty(language, blocks, scenes, top, why):
    """The smallest program with which the whole answer is still wrong: half of the functions, and half of that."""
    while len(scenes) > 1:
        half = len(scenes) // 2; worse = next((part for part in (scenes[:half], scenes[half:]) if Batch(language, blocks, part, top).judge()[0]), None)
        if worse is None: break
        scenes = worse
    return "the answer as a whole", why, scenes[0] if len(scenes) == 1 else None


def smallest(language, blocks, left, top):
    """Each of these faults as small as it gets, all of them at once: one program with every smaller version of each."""
    found = []
    while left:
        tries = [(at, kind, less) for at, (kind, _, steps) in enumerate(left) for less in smaller(steps) if is_whole(less)]; better = {}
        for part in range(0, len(tries), 150):
            some = tries[part:part + 150]; batch = Batch(language, blocks, [less for _, _, less in some], top); _, judged = batch.judge()
            for (at, kind, less), one, worlds in zip(some, judged, batch.worlds):
                why = None if at in better or any(how not in ("", "crash") for _, _, how in worlds) else next((why for what, why in one.wrong if what == kind), None)
                if why: better[at] = kind, why, less
        found += [one for at, one in enumerate(left) if at not in better]; seen = {}
        for one in better.values(): seen.setdefault((one[0], shape(one[2])), one)
        left = list(seen.values())
    return found


SMALLER = 6  # so many faults of one program get made smaller, because each takes its time
class Round:
    """One program with so many functions, and everything that the mark needs to know about them."""
    def __init__(self, language, program, seed, unit, many, top):
        pick = base.dice(seed, "dice", unit); self.language, self.program, self.where, self.top = language, program, f"seed={seed}, round {unit}", top; self.blocks = some_ways(pick, whole(language, program)); has = lambda what: bool(self.blocks.get(what))
        self.scenes = [scene(pick, has) for _ in range(many)]; self.batch = Batch(language, self.blocks, self.scenes, top)
        if bad := self.batch.broken(): raise base.Wrong(f"a block does something that isn't allowed, {bad[1]}\n{self.batch.text(bad[0])}")
    def rated(self, holds, cache):
        """{a piece of the language: (how many functions with it got a wrong answer, how many chances there were)}, for the report card."""
        return {part: (n["wrong"], sum(chances(n))) for part, n in self.tally(holds, cache)["parts"].items()}
    def tally(self, holds=None, cache=None):
        faults, all_ = self.batch.judge(holds, cache); count = collections.Counter(functions=len(all_)); parts = {}; prints = any(one.is_loud for one in all_); name = "/".join(self.program); left = []
        for steps, one, worlds in zip(self.scenes, all_, self.batch.worlds):
            is_quiet = one.is_harmless(); count.update(one.count); count.update({"worlds": len(worlds), "worlds with a crash": sum(how == "crash" for _, _, how in worlds), "lines that no run breaks": one.unbroken, "accused": one.accused})
            for part in ["all", *parts_in(self.language, self.program, steps)]: parts.setdefault(part, collections.Counter()).update({"loud": not is_quiet, "out": one.is_out, "harmless": is_quiet, "decided": is_quiet and one.is_decided(prints), "known": is_quiet and one.is_known(), "wrong": bool(one.wrong)})
            if one.wrong and not (faults and one.wrong[0][0] == "silent"): left.append((one.wrong[0][0], "; and also ".join(f"{kind}: {why}" if at else why for at, (kind, why) in enumerate(one.wrong)), steps))
        whole = [] if not faults else [("the answer as a whole", faults[0], None)] if holds else [guilty(self.language, self.blocks, self.scenes, self.top + "/less", faults[0])]
        found = whole + (left if holds else smallest(self.language, self.blocks, left[:SMALLER], self.top + "/less")); rest = [] if holds else left[SMALLER:]  # those stay as big as they are, but nobody may lose sight of them
        said = lambda what, why, steps: f"{what} ({name}): {why}\n" + (text_of(self.blocks, "f", steps, []) if steps else f"only with all functions together: {self.where}")
        return {"count": {what: int(n) for what, n in count.items()}, "parts": {part: {what: int(n) for what, n in all_.items()} for part, all_ in parts.items()},
            "wrong": {f"{what} {steps and shape(steps)} | {name}": said(what, why, steps) for what, why, steps in found} | {f"{what} {shape(steps)} | {name}, {self.where}, as big as it was": said(what, why, steps) for what, why, steps in rest}}


def grouped(wrong):
    """The same small function in several programs gets said once, with the names of the others: what's in the room there may be something else, and then it may be another fault."""
    found = collections.defaultdict(list); [found[key.split(" | ")[0]].append((key.split(" | ")[1], text)) for key, text in wrong.items()]
    return [all_[0][1] + (f"    (the same with {', '.join(name for name, _ in all_[1:9])}" + f" and {len(all_) - 9} more" * (len(all_) > 9) + ")\n") * (len(all_) > 1) for all_ in found.values()]


def chances(n):
    """A wrong answer about something dangerous only shows where `holds` dares to say anything. So what counts for a piece of the language is how many dangerous functions have it, and that as often as `holds` decides the harmless ones with it.
    The same for the number: how many functions give another one, and that as often as it knows the number of a harmless one."""
    return n["loud"] * n["decided"] / max(1, n["harmless"]), n["out"] * n["known"] / max(1, n["harmless"])


class Part(base.Part):
    name = "dice"
    LONG, EACH = 40, 7  # with so many programs or more, every block is in so many at least
    def planned(self):
        """The programs, one for each round. They only depend on the seed and on how many there are."""
        pick = base.dice(self.seed, "programs"); rounds = self.sizes["rounds"]; endless = programs(self.language, pick); found = list(itertools.islice(endless, rounds)); all_ = {(name, one) for part, name in PARTS for one in getattr(self.language, part)}
        def rare(): many = collections.Counter((name, one) for program in found for (_, name), one in zip(PARTS, program)); return {one for one in all_ if many[one] < self.EACH and f"{one[0]} `{one[1]}`" not in getattr(self.language, "OPEN", {})}
        while rounds >= self.LONG and rare(): seldom = rare(); found.append(next(one for one in endless if seldom & {(name, what) for (_, name), what in zip(PARTS, one)}))  # a room that only fits one kind comes too seldom otherwise, and nobody could judge it
        return found
    def units(self): return [f"{i}" for i in range(len(self.planned()))]
    def make(self, unit, top, say=None): return Round(self.language, self.planned()[int(unit)], self.seed, unit, self.sizes["many"], top)
    def mark(self, tally, is_small=False):
        count, parts, mark = collections.Counter(tally["count"]), {part: collections.Counter(one) for part, one in tally["parts"].items()}, judge.Mark("the generator", is_small); whole_ = parts["all"]; mark.wrong = grouped(tally["wrong"]); mark.why = sorted(count.items())
        mark.least("functions", count["functions"], 1000); kept, ok = chances(whole_)
        mark.got += [f"{whole_['loud']} of them dangerous", f"{whole_['decided']} of {whole_['harmless']} harmless ones decided ({100 * whole_['decided'] // max(1, whole_['harmless'])} %)", f"the numbers of {whole_['known']} of these known", f"so {kept:.0f} chances to see a wrong `kept`, and {ok:.0f} to see a wrong number"]
        mark.chances("to see a wrong `kept`", kept, enough.ALL, count["functions"] >= mark.enough(1000)); mark.chances("to see a wrong number", ok, enough.EACH, count["functions"] >= mark.enough(1000)); mark.most("lines that no run breaks accused of something that nobody could run", count["accused"], count["lines that no run breaks"], 5)
        for (what, one) in [(what, one) for part, what in PARTS for one in sorted(getattr(self.language, part))]:
            n = parts.get(f"{what} `{one}`", collections.Counter()); kept, ok = chances(n); said = f"the {what} `{one}`: {n['loud']} dangerous and {n['harmless']} harmless functions, {n['decided']} of these decided, so {kept:.0f} chances"; mark.rests.append(f"{said} to notice a wrong `kept`, and {ok:.0f} a wrong number")
            if why := getattr(self.language, "OPEN", {}).get(f"{what} `{one}`"):  # a reason isn't for ever
                if kept >= enough.EACH: raise base.Wrong(f"`OPEN` says that hardly anything with the {what} `{one}` is ever decided, and there are {kept:.0f} chances to see a wrong `kept` with it. Take it out")
                mark.rests[-1] = f"{said}, and that shows next to nothing. The reason: {why}"
            else: mark.chances(f"with the {what} `{one}`", kept, enough.EACH, n["harmless"] >= mark.enough(15) and (count["functions"] >= mark.enough(1000) or n["decided"] * 10 < n["harmless"]), said)
        if count["worlds with a crash"] * 10 > count["worlds"]: raise base.Wrong(f"{count['worlds with a crash']} of {count['worlds']} worlds end in a crash, so a block breaks down")
        return mark


# Each way by itself
FIRST = ("first", 0, {})
def proofs(blocks):
    """For each way to write each block, two functions: in one, something loud only gets to the end through that way, and in the other one everything is the same, but nothing is loud. Either may be None.
    {(the block, which way): [(loud, harmless)]}, and one of these pairs has to show it."""
    found = collections.defaultdict(list); step = lambda what, out=None, choice=0, body=None, **holes: Step(what, holes, out and out[0], body, choice, out and out[1])
    R, S, W, K, V = ("r", "R"), ("s", "R"), ("w", "H"), ("c", "K"), ("v", "T")
    ends = lambda room, get=0: step("give", e=("use", 0, {"t": ("get", get, {"r": room})})); has = lambda what: bool(blocks.get(what))
    def both(what, i, make):
        """The same steps, with what's handed over (it's loud in some worlds) and with something harmless."""
        found[what, i].append((make("p"), make(FIRST)))
    def alone(what, i, loud, quiet=None): found[what, i].append((loud, quiet))
    each = lambda what: [i for i, one in enumerate(ways_of(blocks, what)) if one not in ways_of(blocks, what)[:i]]  # the plain way may stand there more than once, so that `dice` takes it more often
    for i in each("use"): both("use", i, lambda t: [step("give", e=("use", i, {"t": t}))])
    for i in each("use room") if has("use room") else []: both("use room", i, lambda t: [step("new", R, t=t), step("give", e=("use room", i, {"r": "r"}))])
    for i in each("new"): both("new", i, lambda t: [step("new", R, i, t=t), ends("r")])
    for i in each("get"): both("get", i, lambda t: [step("new", R, t=t), ends("r", i)])
    for i in each("copy"): both("copy", i, lambda t: [step("new", R, t=t), step("copy", S, i, r="r"), ends("s")])
    for i in each("put"): both("put", i, lambda t: [step("new", R, t=FIRST), step("put", None, i, r="r", t=t), ends("r")])
    for i in each("into"): both("into", i, lambda t: [step("new", R, t=FIRST), step("new", S, t=t), step("into", None, i, r="r", s="s"), ends("r")])
    for i in each("room"): both("room", i, lambda t: [step("new", R, t=t), step("room", S, i, r="r"), ends("s")])
    for i in each("value"): both("value", i, lambda t: [step("value", V, i, t=t), step("give", e=("use", 0, {"t": "v"}))])
    for i in each("either"): both("either", i, lambda t: [step("new", R, t=t), step("new", S, t=FIRST), ends(("either", i, {"n": "n", "r": "s", "s": "r"}))])
    for i in each("holder"): both("holder", i, lambda t: [step("new", R, t=t), step("holder", W, i, r="r"), ends(("in", 0, {"h": "w"}))])
    for i in each("in"): both("in", i, lambda t: [step("new", R, t=t), step("holder", W, r="r"), ends(("in", i, {"h": "w"}))])
    for i in each("put in"): both("put in", i, lambda t: [step("new", R, t=FIRST), step("holder", W, r="r"), step("new", S, t=t), step("put in", None, i, h="w", r="s"), ends(("in", 0, {"h": "w"}))])
    if has("raw"):
        for i in each("raw"): alone("raw", i, [step("give", e=("use", 0, {"t": ("raw", i, {"b": "b"})}))])
    if has("put raw"):
        for i in each("put raw"): alone("put raw", i, [step("new", R, t=FIRST), step("put raw", None, i, r="r", b="b"), ends("r")])
    # Whoever knows the room may change it
    new, act = step("new", R, t=FIRST), step("act", q="q")
    for i in each("keep"):
        for j in each("kept"): pair = [step("new", R, t="p"), step("keep", None, i, r="r"), ends(("kept", j, {}))], [step("new", R, t=FIRST), step("keep", None, i, r="r"), ends("r")]; found["keep", i].append(pair); found["kept", j].append((pair[0], None))
    alone("hand", 0, [new, step("hand", k="k", r="r"), act, ends("r")], [new, step("act", q="q"), ends("r")])
    for i in each("callback") if has("callback") else []: alone("callback", i, [step("callback", K, i), new, step("hand", k="c", r="r"), act, ends("r")], [step("callback", K, i), new, step("new", S, t=FIRST), step("hand", k="c", r="s"), act, ends("r")])
    for what, hole in ("act", {"q": "q"}), ("library", {"q": "q"}), ("wait", {}):
        for i in each(what): alone(what, i, [new, step("keep", r="r"), step(what, None, i, **hole), ends("r")], [new, step(what, None, i, **hole), ends("r")])
    # And whoever looks behind a wait sees it, however they look and wherever it has been kept. In the harmless one, others know another room
    def behind(what, i, room, looks):
        for k in each("keep"): alone(what, i, *[[room, step("new", ("o", "R"), t=FIRST), step("keep", None, k, r=whose), step("wait"), *looks] for whose in ("r", "o")])
    if has("wait"):
        for i in each("get"): behind("get", i, new, [ends("r", i)])
        for i in each("copy"): behind("copy", i, new, [step("copy", S, i, r="r"), ends("s")])
        for j in each("use room") if has("use room") else []:
            looks = [step("give", e=("use room", j, {"r": "r"}))]; behind("use room", j, new, looks)
            for i in each("empty") if has("empty") else []: behind("empty", i, step("empty", R, i), looks)  # and here somebody else puts the first one in
    for i in each("library reads"): alone("library reads", i, None, [new, step("library reads", None, i, r="r"), ends("r")])
    for i in each("library writes"): alone("library writes", i, [new, step("library writes", None, i, r="r", t="p"), ends("r")], [new, step("new", S, t=FIRST), step("library writes", None, i, r="s", t="p"), ends("r")])
    for what, hole in ("still", {}), ("table", {"n": "n"}):
        for i in each(what): alone(what, i, [ends((what, i, hole))])
    alone("hold", 0, [ends(("in", 0, {"h": ("hold", 0, {})}))])
    for what, hole in AROUND.items():
        for i in each(what) if has(what) else []: both(what, i, lambda t: [step("new", R, t=FIRST), step(what, None, i, [step("put", r="r", t=t)], **{name: "n" for name in hole}), ends("r")])
    if has("throw"): both("throw", 0, lambda t: [step("new", R, t=FIRST), step("catch", None, 0, [step("put", r="r", t=t), step("throw"), step("put", r="r", t=FIRST)]), ends("r")])
    # A call in each way that fits: something goes in and gets changed, a room goes in and a number comes out, a room comes out, a room goes in and nothing comes out
    def called(at, body, out=None, kind=None):
        kinds = {**INPUTS, "r": "R", "s": "R"}; wants = "".join(kinds[one] for one in used(body)) + ">" + ("N" if answers(body) else kind if out else ""); fits = [i for i, (fit, _, _) in enumerate(blocks["calls"]) if re.fullmatch(fit, wants)]
        return Step("call", {}, out, body, fits.index(at), kind) if at in fits else None
    for at in each("calls"):
        for make in (lambda t: ([step("new", R, t=FIRST)], called(at, [step("put", r="r", t=t)]), [ends("r")]), lambda t: ([step("new", R, t=t)], called(at, [ends("r")]), []), lambda t: ([], called(at, [step("new", R, t=t)], "r", "R"), [ends("r")]),
                     lambda t: ([new], called(at, [step("keep", r="r")]), [act, ends("r")])):
            pair = [before + [one] + behind if one else None for t in ("p", FIRST) for before, one, behind in [make(t)]]
            if pair[0]: found["calls", at].append((pair[0], pair[1] if make is not None and not any(one.what == "act" for one in pair[0]) else None))
    return found


def ways_chances(ways): loud, decided, quiet = [sum(n[what] for n in ways.values()) for what in ("loud", "decided", "of")]; return loud * decided / max(1, quiet)
class Ways:
    """Every way to write every block, alone, in one program. The kit has to show for each that it does something, or it tests nothing."""
    def __init__(self, language, program, top, some=None):
        self.language, self.program, self.blocks = language, program, whole(language, program); self.proofs = proofs(self.blocks); self.scenes = [(key, is_loud, steps) for key, pairs in self.proofs.items() for pair in pairs[:some] for is_loud, steps in zip((True, False), pair) if steps]; self.batch = Batch(language, self.blocks, [one[2] for one in self.scenes], top)
        if bad := self.batch.broken(): raise base.Wrong(f"a block does something that isn't allowed, {bad[1]}\n{self.batch.text(bad[0])}")
        prints = any(is_loud for worlds in self.batch.worlds for _, is_loud, _ in worlds); works = {key for (key, is_loud, _), worlds in zip(self.scenes, self.batch.worlds) if is_loud and (any(one[1] for one in worlds) or not prints) and len({number for number, _, _ in worlds if number is not None}) > 1}
        if nothing := [key for key, pairs in self.proofs.items() if key not in works and any(loud for loud, _ in pairs)] if not some else []:
            raise base.Wrong(f"nobody can see that {', '.join(map(self.whose, nothing))} does anything, with {'/'.join(program)}. Something loud goes in, so there has to be a LOUD and another number\n" + "\n".join(text_of(self.blocks, "f", next(loud for loud, _ in self.proofs[key] if loud), []) for key in nothing[:3]))
    def whose(self, key): return next((f"{what} `{one}`, {key[0]}" for (part, what), one in zip(PARTS, self.program) if key[0] in getattr(self.language, part)[one]), key[0]) + f" {key[1] + 1}"
    def tally(self, holds=None, cache=None):
        faults, judged = self.batch.judge(holds, cache); prints = any(one.is_loud for one in judged); name = "/".join(self.program); ways, parts, wrong = {}, {}, {f"the answer as a whole: {one[:200]}": f"the answer as a whole ({name}): {one}" for one in faults}
        for (key, is_loud, steps), one in zip(self.scenes, judged):
            if not is_loud and not one.is_harmless(): raise base.Wrong(f"the harmless one of {self.whose(key)} isn't harmless, with {name}\n{text_of(self.blocks, 'f', steps, [])}")
            if one.wrong: kind, why = one.wrong[0]; wrong.setdefault(f"{kind} {shape(steps)} {[(one.what, one.choice) for each in steps for one in each.all()]}", f"{kind} ({name}): {why}\n{text_of(self.blocks, 'f', steps, [])}")
            # Whether `holds` knows a wait says nothing about whether it knows a room: each one only counts where it's really in there
            for where, all_ in [(ways, [self.whose(key)]), (parts, parts_in(self.language, self.program, steps))]:
                for what in all_: n = where.setdefault(what, {"decided": 0, "of": 0, "loud": 0}); n["decided"] += int(not is_loud and one.is_decided(prints)); n["of"] += int(not is_loud); n["loud"] += int(is_loud)
        return {"programs": 1, "ways": ways, "parts": parts, "plain": {}, "wrong": wrong}
    def rated(self, holds, cache): tally = self.tally(holds, cache); return {"all": (len(tally["wrong"]), ways_chances(tally["ways"]))}


class Plain:
    """The simplest harmless function with each kind of thing, or each room, wait or holder, beside the first of everything else: make something, wait, use it. If `holds` leaves even that open, nothing with this piece ever gets tested.
    That has happened three times, each time through the kit's own text, such as a lock in what all waits share."""
    def __init__(self, language, what, top, many=None):
        self.what, self.made = what, []; at = [name for _, name in PARTS].index(what); wanted = {"wait": "wait", "holder": "holder"}.get(what, "new")
        for one in [*getattr(language, PARTS[at][0])][:many]:
            program = [next(iter(getattr(language, part))) for part, _ in PARTS]; program[at] = one
            if what == "room": program[0] = next(kind for kind in language.KINDS if one in fitting(language, kind))
            if what == "inside": program[1] = next(room for room in language.ROOMS if room in fitting(language, one))
            blocks = whole(language, program); proved = proofs(blocks); scenes = [*proved["new", 0][0], *[pairs[0][1] for (block, _), pairs in proved.items() if block == wanted]]  # the first is loud, and shows whether anything ever is
            batch = Batch(language, blocks, scenes, f"{top}/{len(self.made)}"); self.made.append(types.SimpleNamespace(language=language, program=program, blocks=blocks, batch=batch, piece=f"{what} `{one}`"))
            if bad := batch.broken(): raise base.Wrong(f"a block does something that isn't allowed, {bad[1]}\n{batch.text(bad[0])}")
    def tally(self, holds=None, cache=None):
        plain, wrong = {}, {}
        for i, one in enumerate(self.made):
            faults, judged = one.batch.judge(holds, f"{cache or one.batch.top + '/cache'}-{i}"); prints, name = judged[0].is_loud, "/".join(one.program); wrong.update({f"the answer as a whole: {fault[:200]}": f"the answer as a whole ({name}): {fault}" for fault in faults})
            for at, each in enumerate(judged):
                if each.wrong: kind, why = each.wrong[0]; wrong.setdefault(f"{kind} {one.piece} {at}", f"{kind} ({name}): {why}\n{one.batch.text(at)}")
            plain[one.piece] = {"decided": sum(each.is_decided(prints) for each in judged[2:]), "of": len(judged) - 2}
        return {"programs": 0, "ways": {}, "parts": {}, "plain": plain, "wrong": wrong}


class WaysPart(base.Part):
    """`programs` in the sizes: only so many of them, 0 for all."""
    name = "ways"
    def planned(self):
        language = self.language; kinds, waits, holders = [sorted(one) for one in (language.KINDS, language.WAITS, language.HOLDERS)]
        all_ = [(kind, fitting(language, kind)[i % len(fitting(language, kind))], waits[i % len(waits)], holders[i % len(holders)]) for i, kind in enumerate((kinds * 9)[:max(map(len, (kinds, waits, holders)))])]
        there = {one for _, one, _, _ in all_}; asks = [one for one in kinds if language.KINDS[one].get("use room")]; every = [one for one in sorted(language.ROOMS) if one not in there or asks and "use room" in language.ROOMS[one] and not any((kind, one) == (a, b) for kind in asks for a, b, _, _ in all_)]
        all_ += [(next(kind for kind in asks + kinds if room in fitting(language, kind)), room, waits[i % len(waits)], holders[i % len(holders)]) for i, room in enumerate(every)]
        # And each room once with the first of everything else, which is the plain one: beside something that `holds` doesn't know, a room shows nothing
        plain = [(next(kind for kind in language.KINDS if room in fitting(language, kind)), room, next(iter(language.WAITS)), next(iter(language.HOLDERS))) for room in language.ROOMS]; return all_ + [one for one in plain if one not in all_]
    def units(self): all_ = [f"{i}" for i in range(len(self.planned()))]; some = self.sizes["programs"]; return [*(sorted(base.dice(self.seed, "ways").sample(all_, min(some, len(all_)))) if some else all_), *(f"plain {what}" for _, what in PARTS)]
    def make(self, unit, top, say=None): return Ways(self.language, self.planned()[int(unit)], top, self.sizes.get("pairs")) if unit.isdigit() else Plain(self.language, unit.split()[1], top, self.sizes.get("pieces"))
    def mark(self, tally, is_small=False):
        mark, ways, parts = judge.Mark("each way by itself", is_small), tally["ways"], tally["parts"]; mark.wrong = [*tally["wrong"].values()]; never = lambda all_: sorted(what for what, n in all_.items() if n["of"] and not n["decided"]); mark.lines = [f"never decided, though harmless: {', '.join(never(ways)) or 'nothing'}"]; harmless = [n for n in ways.values() if n["of"]]
        mark.least("programs", tally["programs"], len(self.planned())); mark.least("ways", len(ways), 1); n = ways_chances(ways); is_whole = tally["programs"] >= mark.enough(len(self.planned())); mark.got += [f"{sum(n['decided'] > 0 for n in harmless)} of {len(harmless)} decided where they're harmless", f"so {n:.0f} chances to see a wrong `kept`"]; mark.chances("to see a wrong `kept`", n, enough.ALL, is_whole)
        plain, every, open_ = tally["plain"], sum(len(getattr(self.language, part)) for part, _ in PARTS), getattr(self.language, "OPEN", {}); nobody = [what for what, n in plain.items() if not n["decided"]]; mark.least("of them in the simplest function", len(plain), every)
        mark.blind.update({what: f"even the simplest harmless function with the {what} stays open, so nothing with it ever gets tested. If it's the kit's own text that does it, write that in another way, and if it's this `holds`, `OPEN` says why" for what in nobody if what not in open_})
        # In the other programs, each piece stands beside something that may be too hard. So what's never decided there gets named, and `dice`, where each one is in many, judges it
        mark.rests = [f"{len(harmless)} ways to write something, each by itself: {sum(n['decided'] > 0 for n in harmless)} are known to be fine where they're harmless. The others test nothing: {', '.join(never(ways)) or 'none'}", f"{len(plain)} of {every} kinds of things, rooms, waits and holders in the simplest function there is: {len(plain) - len(nobody)} are known to be fine there. Nothing with the others is tested: {', '.join(nobody) or 'none'}"]
        mark.lines += [f"nothing harmless with it is decided here: {', '.join(never(parts))}"] * bool(never(parts)); return mark
