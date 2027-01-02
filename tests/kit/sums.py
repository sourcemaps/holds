"""The third family: numbers and flow. Each function takes two small numbers and runs with all 65,536 pairs, so the smallest and the biggest answer are known exactly. Then `holds` gets asked about the line that
fits, about one that's too small by one at either end, and about calls of something that takes just that much. Each example for a mistake runs as well. The kit owns the expressions, a language only says how
each of them is written. No sum gets bigger than 30 bits, because languages differ in what happens then, except for two kinds that are there for that (`edge` and `brim`)."""
import collections, re
import base, enough, judge

BINARY = {"add": lambda x, y: x + y, "sub": lambda x, y: x + y, "mul": lambda x, y: x * y, "and": lambda x, y: 2 * max(x, y) + 1, "or": lambda x, y: 2 * max(x, y) + 1, "xor": lambda x, y: 2 * max(x, y) + 1, "min": max, "max": max}
COMPARE = ["<", "<=", ">", ">=", "==", "!="]
CUT = {"short": 32768, "byte": 128, "wide": 1000003, "unsigned": 1000, "part": 1, "edge": 715828, "brim": 21475}  # these never get bigger than this
SMALL = [0, 1, 2, 3, 5, 7, 10, 12, 31, 64, 100, 127, 128, 255, 1000]


# An expression is a name, a number, or (what, parts...). `a` and `b` come in, `x0` is a number that can change, `y0` a row of four numbers, and `q0` leads into a row. `size` is how big it can get, counted roughly.
# `known`: {a number's name: how big it is}, and {a row's name, or that of something that leads there: the first name of this row}, and that one's size is `#` and its name
def left_out(numbers):
    """The same for what's written here."""
    there = {*numbers, *(one for row in numbers.get("rows", []) for one in row)}
    return [one for one in [*BINARY, *CUT, "if", "if both", "if any", "divide", "rest", "shift up", "shift down", "minus", "size of", "table", "helper", "again", "over", *SUMS, "copy"] if one not in there]
def size(e, known):
    if isinstance(e, int): return abs(e)
    if isinstance(e, str): return known.get(e, 0)
    if e[0] in BINARY: return BINARY[e[0]](size(e[1], known), size(e[2], known))
    if e[0] in ("if", "if both", "if any"): return max(size(e[-2], known), size(e[-1], known))
    if e[0] == "shift up": return size(e[1], known) << e[2]
    if e[0] in CUT: return CUT[e[0]]
    if e[0] == "table": return max(map(abs, e[2]))
    if e[0] in LEADS: return known.get(f"#{known.get(e[LEADS[e[0]]])}", 0)
    return size(e[1], known)
LEADS = {"get": 2, "at": 1, "free": 1}  # what reads from a row, and where its name stands
def numbers(known): return sorted(one for one in known if one[0] in "abxi")
def number(pick, has, known, deep):
    """Some expression with these names."""
    rows, leads = [sorted(one for one in known if one[0] == letter) for letter in "yq"]
    if rows and deep >= 0 and pick.random() < .35: return ("at", pick.choice(leads)) if leads and pick.random() < .4 else ("get", pick.randrange(1000), pick.choice(rows), number(pick, has, known, min(deep - 1, 1)))
    if "!" in known and has("edge") and deep >= 0 and pick.random() < .12: return (pick.choice(["edge", "brim"]), number(pick, has, known, 0))
    if "!" in known and deep >= 0 and pick.random() < .3 and (rows or has("over")): return ("free", pick.choice(rows), loose(pick, has, known)) if rows and (not has("over") or pick.random() < .7) else ("over", number(pick, has, known, 0), number(pick, has, known, 0))
    if deep <= 0 or pick.random() < .1: return pick.choice(numbers(known) * 3 + [pick.choice(SMALL) * pick.choice([1, 1, -1])])
    part = lambda: number(pick, has, known, deep - 1); what = pick.choice([one for one in [*BINARY, "mul", "add", "if", "if", "divide", "rest", "shift up", "shift down", "minus", "size of", "short", "byte", "wide", "part", "unsigned", "table", "helper", "again", "if both", "if any"] if has(one)])
    if what in BINARY or what in ("wide", "part"): e = (what, part(), part())
    elif what == "if": e = ("if", part(), pick.choice(COMPARE), part(), part(), part())
    elif what in ("if both", "if any"): e = (what, part(), pick.choice(COMPARE), number(pick, has, known, 0), number(pick, has, known, 0), pick.choice(COMPARE), part(), part(), part())
    elif what in ("divide", "rest"): e = (what, part(), pick.choice([2, 3, 5, 7, 10, 16, -3]))
    elif what in ("shift up", "shift down"): e = (what, part(), pick.randrange(1, 7))
    elif what == "table": e = ("table", part(), tuple(pick.choice(SMALL) for _ in range(4)))
    else: e = (what, part())
    return e if size(e, known) < 2**30 else part()
def loose(pick, has, known):
    """A place that's nearly always there, and sometimes not."""
    e = pick.choice(numbers(known)); return pick.choice([pick.randrange(5), ("rest", e, 4), ("rest", e, 5), ("and", e, 7), ("rest", ("size of", e), pick.choice([4, 5])), ("if", e, "<", pick.choice([3, 4, 5]), ("size of", ("rest", e, 5)), 0)] + [("max", 0, ("min", e, pick.choice([3, 4])))] * (has("max") and has("min")) + ["i"] * ("i" in known))
def function(pick, has):
    """Its lines, and the last one is the answer."""
    known, lines = {"a": 128, "b": 128, **({"!": 1} if pick.random() < .15 else {})}, []  # `!`: here something may go wrong, such as a division by 0
    for i in range(pick.choice([0, 0, 1, 2, 3])):
        what = pick.choice([one for one in ["let", "let", "when", "early", "repeat", "loop", "skip", "choose"] + ["order"] * (pick.random() < .15) if one == "let" or has(one) and (one not in ("repeat", "loop", "skip") or has("short"))]); lines.append(flow(pick, has, known, what, i)); known = after(lines[-1], known)
    return lines + [("back", number(pick, has, known, 3))]
def flow(pick, has, known, what, i):
    """One line that only has to do with numbers."""
    own = [one for one in known if one[0] == "x"]; part = lambda deep: number(pick, has, known, deep)
    if what == "let" or not own and what != "early": return ("let", f"x{i}", part(2))
    if what == "early": return ("early", part(1), pick.choice(COMPARE), part(1), part(1))
    if what == "when": return ("when", part(1), pick.choice(COMPARE), part(1), pick.choice(own), part(2))
    x = pick.choice(own); inner = {**known, "i": 9, x: max(known[x], 32768)}
    if what == "order": others = {one: size for one, size in known.items() if one != x}; return ("order", x, number(pick, has, others, 1), number(pick, has, others, 1))
    if what == "choose": return ("choose", x, *[part(1) for _ in range(5)])
    if what in ("loop", "skip"): return (what, x, number(pick, has, inner, 1), pick.choice(COMPARE), number(pick, has, inner, 0), ("short", number(pick, has, inner, 1)))
    return ("repeat", pick.choice([2, 3, 5, 9]), x, ("short", number(pick, has, inner, 2)))
def in_memory(pick, has, kinds):
    """The same with a row of four numbers, where a place may only be known by its number, and where two names may lead to the same place. `kinds`: in which ways this language can have such a row, and what each way can do."""
    kind = pick.randrange(len(kinds)); there = kinds[kind]; known, lines = {"a": 128, "b": 128, "x0": 128}, [("with", kind), ("let", "x0", number(pick, has, {"a": 128, "b": 128}, 1))]; known["x0"] = size(lines[1][2], known)
    part = lambda deep: number(pick, has, known, deep); plain = lambda: number(pick, has, {one: known[one] for one in numbers(known)}, pick.choice([0, 0, 1])); place = lambda: pick.choice([pick.randrange(4), pick.randrange(4), part(0), part(0)])
    lines.append(("row", "y1", *[plain() for _ in range(4)])); known = after(lines[-1], known, there); is_free = "get free" in there and pick.random() < .4; known.update({"!": 1} if is_free else {})
    for i in range(2, pick.choice([4, 5, 6, 7])):
        what = pick.choice(["put", "put", "put", "let", "when"] + [one for one in ("lead", "put at", "put at", "copy", "same", "hand", "fill", "room", "end") if one in there] + [one for one in ["loop", "choose"] + ["order"] * (pick.random() < .2) if has(one) and has("short")]); rows, leads = [sorted(one for one in known if one[0] == letter) for letter in "yq"]; row, way = pick.choice(rows), pick.randrange(1000)
        if is_free and pick.random() < .3: what = pick.choice([one for one in ("try", "put free", "fill free") if one in there or has(one)])
        if what in ("put at", "room") and not leads: what = "lead" if "lead" in there else "put"
        line = {"room": lambda: ("room", pick.choice(leads), part(0), pick.choice(COMPARE), part(0), part(1), part(0)), "end": lambda: ("end", row, part(0), pick.choice(COMPARE), part(0)), "put free": lambda: ("put free", row, loose(pick, has, known), part(0)), "fill free": lambda: ("fill free", row, pick.choice([2, 3, 4, 4, 5]), ("short", number(pick, has, {**known, "i": 9, f"#{known[row]}": 32768}, 1))), "try": lambda: ("try", pick.choice([one for one in known if one[0] == "x"]), part(1), part(0)), "put": lambda: ("put", way, row, place(), part(pick.choice([0, 0, 1]))), "lead": lambda: ("lead", f"q{i}", row, place()), "put at": lambda: ("put at", pick.choice(leads), part(pick.choice([0, 0, 1]))), "copy": lambda: ("copy", way, f"y{i}", row), "same": lambda: ("same", row, place(), place()),
            "hand": lambda: ("hand", row, place(), part(pick.choice([0, 0, 1]))), "fill": lambda: ("fill", row, pick.choice([2, 3, 4, 5]), ("short", number(pick, has, {**known, "i": 9, f"#{known[row]}": 32768}, 1)))}.get(what, lambda: flow(pick, has, known, what, i))(); then = after(line, known, there)
        if then: lines.append(line); known = then
    return lines + [("back", ("get", pick.randrange(1000), pick.choice([one for one in known if one[0] == "y"]), place()) if pick.random() < .6 else part(1))]


# Which pieces of a line are expressions, and which one is a name that has to be there already
SUMS = {"order": [2, 3], "choose": [2, 3, 4, 5, 6], "loop": [2, 4, 5], "skip": [2, 4, 5], "room": [2, 4, 5, 6], "end": [2, 4], "let": [2], "when": [1, 3, 5], "early": [1, 3, 4], "repeat": [3], "back": [1], "row": [2, 3, 4, 5], "put": [3, 4], "lead": [3], "put at": [2], "same": [2, 3], "hand": [2, 3], "fill": [3], "put free": [2, 3], "fill free": [3], "try": [2, 3]}
NEEDS = {"order": 1, "choose": 1, "loop": 1, "skip": 1, "room": 1, "end": 1, "when": 4, "repeat": 2, "put": 2, "lead": 2, "put at": 1, "copy": 3, "same": 1, "hand": 1, "fill": 1, "put free": 1, "fill free": 1, "try": 1}
def after(line, known, there=None):
    """What's known behind this line. None: the line can't stand here, because a name isn't there yet or a sum may get too big."""
    what, known = line[0], dict(known)
    def fits(e, known):
        if isinstance(e, str): return e in known and e[0] in "abxi"
        if not isinstance(e, tuple): return True
        if e[0] in LEADS: return e[LEADS[e[0]]] in known and (e[0] == "at" or fits(e[-1], known))
        return size(e, known) < 2**30 and all(fits(one, known) for one in (e[1:2] if e[0] == "table" else e[1:]) if one not in COMPARE)
    def grows(name, e): room = f"#{known[name]}"; known[room] = max(known[room], size(e, known), (there or {}).get("rough", 0))
    if what == "with": return known
    names, parts, inner = line[NEEDS[what]:NEEDS[what] + 1] if what in NEEDS else (), [line[i] for i in SUMS.get(what, [])], known
    if any(one not in known for one in names): return None
    if what in ("repeat", "loop", "skip"): x = line[NEEDS[what]]; inner = {**known, "i": 9, x: max(known[x], 32768)}  # the first time it's still what it was before
    if what in ("fill", "fill free"): inner = {**known, "i": 9, f"#{known[line[1]]}": max(known[f"#{known[line[1]]}"], 32768)}
    if not all(fits(e, inner) for e in parts): return None
    if what == "let": known[line[1]] = size(line[2], known)
    elif what == "when": known[line[4]] = max(known[line[4]], size(line[5], known))
    elif what == "order": known[line[1]] = max(known[line[1]], 400)
    elif what in ("try", "choose"): known[line[1]] = max(known[line[1]], *[size(e, known) for e in line[2:]])
    elif what in ("repeat", "loop", "skip", "fill", "fill free"): known = {one: size for one, size in inner.items() if one != "i"}
    elif what == "row": known[line[1]] = line[1]; known["#" + line[1]] = max([(there or {}).get("rough", 0), *[size(e, known) for e in line[2:]]])
    elif what in ("lead", "copy"): known[line[1 if what == "lead" else 2]] = known[names[0]]  # a copy may still have the same places in it, so both count as one
    elif what in ("put", "put at", "hand", "put free"): grows(names[0], line[-1])
    elif what == "room": grows(names[0], line[5]); grows(names[0], line[6])
    return known


def smaller(e):
    """An expression with one piece less."""
    if isinstance(e, int):
        if e: yield 0; yield 1; yield e // 2
        return
    if isinstance(e, str): return
    if e[0] == "table": yield e[1]
    if e[0] == "at": return
    if e[0] == "free":
        yield 1; yield ("get", 0, *e[1:])
        for one in smaller(e[2]): yield (*e[:2], one)
        return
    if e[0] == "get":
        yield 1; yield from [("get", 0, *e[2:])] * bool(e[1])
        for one in smaller(e[3]): yield (*e[:3], one)
        return
    for at, one in enumerate(e[1:], 1):
        if isinstance(one, (int, tuple)) and e[0] not in ("table",) or isinstance(one, str) and one not in COMPARE:
            if not (e[0] in ("divide", "rest", "shift up", "shift down") and at == 2): yield one
            if not (e[0] in ("divide", "rest", "shift up", "shift down") and at == 2):
                for less in smaller(one): yield (*e[:at], less, *e[at + 1:])
def less(lines):
    for at, line in enumerate(lines):
        if line[0] != "back": yield lines[:at] + lines[at + 1:]
        if line[0] in ("put", "copy") and line[1]: yield lines[:at] + [(line[0], 0, *line[2:])] + lines[at + 1:]
        for i in SUMS.get(line[0], []):
            for e in smaller(line[i]): yield lines[:at] + [(*line[:i], e, *line[i + 1:])] + lines[at + 1:]
def is_whole(lines):
    """Is every name there before it's used, and does no sum get too big?"""
    known = {"a": 128, "b": 128}
    if any(one[0] == "row" for one in lines) and lines[0][0] != "with": return False
    for line in lines:
        known = after(line, known)
        if known is None: return False
    return True


class Writer:
    """`is_run`: for the program that runs. What a language leaves open, such as which part comes first, or a place whose block has ended, is written there in another way (`run`), so that the run notices."""
    def __init__(self, blocks, name, is_run=False): self.blocks, self.name, self.helpers, self.rows, self.is_run = {**blocks, **(blocks.get("run", {}) if is_run else {})}, name, [], {}, is_run
    def way(self, what, which): found = self.rows[what]; return found[which % len(found)] if isinstance(found, list) else found
    def text(self, e):
        if isinstance(e, int): return str(e) if e >= 0 else f"({e})"
        if isinstance(e, str): return e
        if e[0] in ("if", "if both", "if any"): return self.blocks[e[0]].format(*[self.blocks.get(one, one) if isinstance(one, str) and one in COMPARE else self.text(one) for one in e[1:]])
        if e[0] == "table": return self.blocks["table"].format(self.text(e[1]), self.blocks.get("between numbers", ", ").join(map(str, e[2])))
        if e[0] in ("helper", "again"):
            name = f"{self.name}_h{len(self.helpers)}"; self.helpers.append(self.blocks[e[0]].format(name)); return self.blocks["call"].format(name, self.text(e[1]))
        if e[0] == "get": return self.way("get", e[1]).format(e[2], self.text(e[3]))
        if e[0] == "at": return self.rows["at"].format(e[1])
        if e[0] == "free": return self.rows["get free"].format(e[1], self.text(e[2]))
        return self.blocks[e[0]].format(*map(self.text, e[1:]))
    def lines(self, lines):
        out = []
        for line in lines:
            if line[0] == "with": row = self.blocks["rows"][line[1]]; self.rows = {**row, **(row.get("run", {}) if self.is_run else {})}; continue
            if line[0] in ("put", "copy"): out += self.way(line[0], line[1]).format(*map(self.text, line[2:])).split("\n"); continue
            if line[0] == "hand": name = f"{self.name}_h{len(self.helpers)}"; self.helpers.append(self.rows["helper"].format(name)); out.append(self.rows["hand"].format(name, *map(self.text, line[1:]))); continue
            if line[0] in ("row", "lead", "put at", "same", "fill", "put free", "fill free", "room", "end"): out += self.rows[line[0]].format(*[self.blocks.get(one, one) if isinstance(one, str) and one in COMPARE else self.text(one) for one in line[1:]]).split("\n"); continue
            out += self.blocks[line[0]].format(*[self.blocks.get(one, one) if isinstance(one, str) and one in COMPARE else self.text(one) for one in line[1:]]).split("\n")
        return out


class Batch:
    """Some functions in one program: what they really give, and what `holds` says about them."""
    def __init__(self, language, functions, top):
        self.language, self.functions, self.top, self.known = language, functions, top, {}; blocks = language.NUMBERS; run = top + "/run"; plain = "".join(self.one(f"f{i}", lines, "", True) for i, lines in enumerate(functions)); entries = blocks.get("between all", ", ").join(blocks["entry"].format(f"f{i}") for i in range(len(functions)))
        language.project(run, {language.MAIN: blocks["program"].replace("@functions@", plain).replace("@all@", entries)}); why = language.build(run)
        if why: raise base.Wrong(f"numbers don't compile, so a block is wrong: {why[:2000]}")
        number, out, err = base.call([*language.command(run), "all"], 300); self.ends = [self.read(line.split()) for line in out.splitlines()]; self.loud = [len(words) > 3 and words[3] != "0" for words in map(str.split, out.splitlines())]
        if number != 0 or len(self.ends) != len(functions): raise base.Wrong(f"the numbers end with {number} at function {len(self.ends)} of {len(functions)}, so a block does something that isn't allowed: {err[-500:]}\n{self.one('f', functions[min(len(self.ends), len(functions) - 1)], '')}")
        texts, self.asked = [], []  # (the function's name, which one it is, what's asked about it)
        for i, (lines, ends) in enumerate(zip(functions, self.ends)):
            low, high = [one for one in ends if one == one][:2] or (1, 0)
            for kind, a, b in ("right", low, high), ("low", low + 1, high), ("high", low, high - 1):
                if a > b: continue
                texts.append(self.one(f"f{i}_{kind}", lines, "".join(blocks["comment"].format(one) + "\n" for one in ["uses nothing"] * (kind == "right") + [f"gives {a}..={b}"]))); self.asked.append((f"f{i}_{kind}", i, ["uses"] * (kind == "right") + [("gives", f"{a}..={b}")]))
                texts.append(blocks["takes"].format(f"t{i}_{kind}", f"{a}..={b}") + blocks["asks"].format(f"c{i}_{kind}", f"t{i}_{kind}", f"f{i}_{kind}")); self.asked.append((f"c{i}_{kind}", i, [(f"calls t{i}_{kind}", f"{a}..={b}")]))
        self.what = language.project(top + "/check", {language.MAIN: blocks["lines"].replace("@functions@", "".join(texts))})
    def read(self, words):
        """The smallest answer, the biggest, with how many inputs there was none, and with how many something came out on the way although there was an answer, such as the message of a panic that's caught. Where no answer is an error that somebody can catch, nothing is wrong about that. Where the language says nothing about it any more, like C, such an input breaks each line."""
        low, high, *out = map(int, words); return ([low, high] if low <= high else []) + [judge.NOTHING] * bool(out and out[0] and self.language.NUMBERS.get("undefined"))
    def one(self, name, lines, comment, is_run=False): blocks = self.language.NUMBERS; writer = Writer(blocks, name, is_run); body = writer.lines(lines); return "".join(writer.helpers) + blocks["function"].format(comment, name, "\n    ".join(body)) + "\n"
    def examples(self, answers):
        """What really comes out with each example: {(function, its text): numbers, or why it's none}. An example counts for all that it doesn't name."""
        shown, runs = {}, []
        for name, i, asked in self.asked:
            line = asked[-1][1]
            for at in {each["at"] for one in answers.about(name) for each in one.get("types", []) if each["verdict"] == "mistake"}:
                given, why = judge.numbers_of(at, lambda name: "-128..=127" if name in ("a", "b") else None)
                if why: shown[name, at] = why; continue
                some = [-128, -127, -100, -10, -3, -1, 0, 1, 2, 3, 9, 10, 77, 100, 126, 127] if not given else range(-128, 128)
                runs += [(name, at, line, i, a, b, len(given) == 2) for a in ([given["a"]] if "a" in given else some) for b in ([given["b"]] if "b" in given else some)]
        todo = [*dict.fromkeys(one for run in runs if (one := run[3:6]) not in self.known)]  # the same always gives the same
        for part in range(0, len(todo), 2000):
            number, out, err = base.call([*self.language.command(self.top + "/run"), "at", *[str(one) for run in todo[part:part + 2000] for one in run]], 60); got = [int(one) if one != "x" else judge.NOTHING if self.language.NUMBERS.get("undefined") else None for one in out.split()]
            if number != 0 or len(got) != len(todo[part:part + 2000]): raise base.Wrong(f"running the examples ends with {number}: {err[-500:]}")
            self.known.update(zip(todo[part:], got))
        for (name, at, line, i, a, b, is_whole), value in zip(runs, [self.known[run[3:6]] for run in runs]):
            if not is_whole and (value is None or judge.fits(line, value)): shown[name, at] = f"it leaves out what comes in, and with a = {a}, b = {b} it gives {value}"
            elif not isinstance(shown.get((name, at)), str): shown.setdefault((name, at), []).append(value)
        return shown
    def judge(self, holds=None, cache=None):
        """What's wrong with the answers as a whole, and what's wrong about each function."""
        answers = judge.ask(self.top + "/check", self.what, cache or self.top + "/cache", holds); shown = self.examples(answers); wrong, count = [[[] for _ in self.functions], [collections.Counter() for _ in self.functions]]
        for name, i, asked in self.asked:
            found = judge.judge(answers, name, asked, ([(value, False) for value in self.ends[i]] or [(None, False)]) + [(None, True)] * self.loud[i], {at: got for (who, at), got in shown.items() if who == name}); count[i].update(found.count); wrong[i] += [(f"{kind}, asked about `{name.split('_')[1]}`, {'a call' if name[0] == 'c' else 'a line'}", why) for kind, why in found.wrong]
        return answers.faults, wrong, count


def chances(count):
    """A wrong `ok` only shows at a line that's wrong, and only where `holds` dares to say `ok`. So what counts is how many wrong lines there were, and that as often as it says `ok` to a right one. The same the other way round for a wrong `mistake`."""
    found = 0
    for kind in "gives", "calls": right, wrong = [{what.split(": ")[1]: n for what, n in count.items() if what.startswith(f"{kind} {one}: ")} for one in ("right", "wrong")]; found += sum(right.values()) and sum(wrong.values()) * right.get("ok", 0) / sum(right.values())
    return found


class Round:
    """One program with so many functions. Each different fault gets as small as it goes in so many rounds."""
    def __init__(self, language, pick, many, top, make=function): self.language, self.top, self.functions = language, top, [make(pick, lambda what: what in language.NUMBERS) for _ in range(many)]; self.batch = Batch(language, self.functions, top)
    def tally(self, holds=None, cache=None):
        faults, wrong, count = self.batch.judge(holds, cache); found = [("the answer as a whole", one, None) for one in faults]; left = [(why[0][0], "; and also ".join(each if not at else f"{kind}: {each}" for at, (kind, each) in enumerate(why)), lines) for why, lines in zip(wrong, self.functions) if why]
        whole = sum(count, collections.Counter()); rows = {}
        for lines, each in zip(self.functions, count):
            if lines[0][0] == "with": row = rows.setdefault(self.language.NUMBERS["rows"][lines[0][1]]["name"], {"functions": 0, "decided": 0, "of": 0}); row["functions"] += 1; row["decided"] += sum(n for what, n in each.items() if what.endswith((": ok", ": mistake"))); row["of"] += sum(n for what, n in each.items() if what.startswith(("gives ", "calls ")))
        return {"functions": len(self.functions), "count": dict(whole), "rows": rows, "wrong": {f"{what}: {text_of(self.language, lines) if lines else why[:200]}": why for what, why, lines in found + (self.smallest(left[:3]) + left[3:] if holds is None else left)}}  # the first three as small as it goes, and the others as they are
    def rated(self, holds, cache): tally = self.tally(holds, cache); return {"all": (len(tally["wrong"]), chances(tally["count"]))}
    def smallest(self, left):
        found = []
        for _ in range(30):
            if not left: break
            tries = [(at, lines) for at, (_, _, all_) in enumerate(left) for lines in less(all_) if is_whole(lines)][:300]; better = {}
            if tries:
                for (at, lines), whys in zip(tries, Batch(self.language, [lines for _, lines in tries], self.top + "/less").judge()[1]):
                    for why in whys:
                        if why[0] == left[at][0]: better.setdefault(at, (*why, lines))
            found += [one for at, one in enumerate(left) if at not in better]; left = list(better.values())
        return found + left


class Part(base.Part):
    """The number of functions that ran with all their inputs and got an answer is counted here."""
    name = "numbers"
    def units(self): return [f"{i}" for i in range(self.sizes["sums"])]
    def make(self, unit, top, say=None): return Round(self.language, base.dice(self.seed, "numbers", unit), self.sizes["numbers"], top)
    def mark(self, tally, is_small=False):
        mark, count = judge.Mark(self.name, is_small), tally["count"]; mark.wrong = [f"{self.name}, {what}\n    {why}" for what, why in tally["wrong"].items()]; mark.least("functions", tally["functions"], 1000)
        quiet = {what: n for what, n in count.items() if what.startswith("quiet: ")}; mark.share("harmless ones kept", quiet.get("quiet: kept", 0), sum(quiet.values()), 50, 500); said = []
        for key, wants in ("gives right", "ok"), ("gives wrong", "mistake"), ("calls right", "ok"), ("calls wrong", "mistake"): got, of = count.get(f"{key}: {wants}", 0), sum(n for what, n in count.items() if what.startswith(key + ": ")); said.append(f"{got} of {of} `{key}` said to be {wants} ({100 * got // max(1, of)} %)")
        n = chances(count); mark.got += [*said, f"{n:.0f} chances to see a wrong `ok`"]; mark.chances("to see a wrong `ok`", n, enough.SUMS, tally["functions"] >= mark.enough(1000))
        self.rests(mark, tally); return mark
    def rests(self, mark, tally): mark.rests = [f"{tally['functions']} functions that only calculate, each run with all its 65,536 inputs: two numbers from -128 to 127"]


class Memory(Part):
    """The same, and the numbers go through rows in memory on their way: a place is only known by its number, two names lead to the same row, a part of it gets copied or moved. `NUMBERS["rows"]` has the kinds."""
    name = "memory"
    def units(self): return super().units() if self.language.NUMBERS.get("rows") else []
    def make(self, unit, top, say=None): return Round(self.language, base.dice(self.seed, "memory", unit), self.sizes["numbers"], top, lambda pick, has: in_memory(pick, has, self.language.NUMBERS["rows"]))
    def rests(self, mark, tally):
        if not self.language.NUMBERS.get("rows"): mark.blind["rows"] = "`NUMBERS` says nothing about rows in memory"
        for name, row in tally["rows"].items():
            mark.rests.append(f"{row['functions']} functions with {name}, and {row['decided']} of {row['of']} answers decided")
            if not row["decided"]: mark.rests[-1] += ", so this tests nothing"
def text_of(language, lines): writer = Writer(language.NUMBERS, "f"); body = writer.lines(lines); return "".join(writer.helpers) + language.NUMBERS["function"].format("", "f", "\n    ".join(body))
