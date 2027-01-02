"""The third family: numbers and flow. Each function takes two small numbers and runs with all 65,536 pairs, so the smallest and the biggest answer are known exactly. Then `holds` gets asked about the line that
fits, about one that's too small by one at either end, and about calls of something that takes just that much. Each example for a mistake runs as well. The kit owns the expressions, a language only says how
each of them is written. No sum gets bigger than 30 bits, because languages differ in what happens then (case 2 has that)."""
import collections, re
import base, judge

BINARY = {"add": lambda x, y: x + y, "sub": lambda x, y: x + y, "mul": lambda x, y: x * y, "and": lambda x, y: 2 * max(x, y) + 1, "or": lambda x, y: 2 * max(x, y) + 1, "xor": lambda x, y: 2 * max(x, y) + 1, "min": max, "max": max}
COMPARE = ["<", "<=", ">", ">=", "==", "!="]
SMALL = [0, 1, 2, 3, 5, 7, 10, 12, 31, 64, 100, 127, 128, 255, 1000]


# An expression is a name, a number, or (what, parts...). `size` is how big it can get, counted roughly
def size(e, known):
    if isinstance(e, int): return abs(e)
    if isinstance(e, str): return known.get(e, 0)
    if e[0] in BINARY: return BINARY[e[0]](size(e[1], known), size(e[2], known))
    if e[0] == "if": return max(size(e[4], known), size(e[5], known))
    if e[0] == "shift up": return size(e[1], known) << e[2]
    if e[0] == "short": return 32768
    if e[0] == "byte": return 128
    if e[0] == "table": return max(map(abs, e[2]))
    return size(e[1], known)
def number(pick, has, known, deep):
    """Some expression with these names."""
    if deep <= 0 or pick.random() < .1: return pick.choice(sorted(known) * 3 + [pick.choice(SMALL) * pick.choice([1, 1, -1])])
    part = lambda: number(pick, has, known, deep - 1); what = pick.choice([one for one in [*BINARY, "mul", "add", "if", "if", "divide", "rest", "shift up", "shift down", "minus", "size of", "short", "byte", "table", "helper"] if has(one)])
    if what in BINARY: e = (what, part(), part())
    elif what == "if": e = ("if", part(), pick.choice(COMPARE), part(), part(), part())
    elif what in ("divide", "rest"): e = (what, part(), pick.choice([2, 3, 5, 7, 10, 16, -3]))
    elif what in ("shift up", "shift down"): e = (what, part(), pick.randrange(1, 7))
    elif what == "table": e = ("table", part(), tuple(pick.choice(SMALL) for _ in range(4)))
    else: e = (what, part())
    return e if size(e, known) < 2**30 else part()
def function(pick, has):
    """Its lines, and the last one is the answer."""
    known, lines = {"a": 128, "b": 128}, []
    for i in range(pick.choice([0, 0, 1, 2, 3])):
        what = pick.choice([one for one in ["let", "let", "when", "early", "repeat"] if one == "let" or has(one) and (one != "repeat" or has("short"))]); own = [one for one in known if one[0] == "x"]
        if what == "let" or not own and what != "early": e = number(pick, has, known, 2); lines.append(("let", f"x{i}", e)); known[f"x{i}"] = size(e, known)
        elif what == "early": lines.append(("early", number(pick, has, known, 1), pick.choice(COMPARE), number(pick, has, known, 1), number(pick, has, known, 1)))
        elif what == "when": x, e = pick.choice(own), number(pick, has, known, 2); lines.append(("when", number(pick, has, known, 1), pick.choice(COMPARE), number(pick, has, known, 1), x, e)); known[x] = max(known[x], size(e, known))
        else: x = pick.choice(own); lines.append(("repeat", pick.choice([2, 3, 5, 9]), x, ("short", number(pick, has, {**known, "i": 9, x: max(known[x], 32768)}, 2)))); known[x] = max(known[x], 32768)  # the first time it's still what it was before
    return lines + [("back", number(pick, has, known, 3))]


def smaller(e):
    """An expression with one piece less."""
    if isinstance(e, int):
        if e: yield 0; yield 1; yield e // 2
        return
    if isinstance(e, str): return
    if e[0] == "table": yield e[1]
    for at, one in enumerate(e[1:], 1):
        if isinstance(one, (int, tuple)) and e[0] not in ("table",) or isinstance(one, str) and one not in COMPARE:
            if not (e[0] in ("divide", "rest", "shift up", "shift down") and at == 2): yield one
            if not (e[0] in ("divide", "rest", "shift up", "shift down") and at == 2):
                for less in smaller(one): yield (*e[:at], less, *e[at + 1:])
def less(lines):
    for at, line in enumerate(lines):
        if line[0] != "back": yield lines[:at] + lines[at + 1:]
        for i, one in enumerate(line[1:], 1):
            if line[0] == "repeat" and i == 1 or one in COMPARE or line[0] in ("let",) and i == 1 or line[0] == "when" and i == 4 or line[0] == "repeat" and i == 2: continue
            for e in smaller(one): yield lines[:at] + [(*line[:i], e, *line[i + 1:])] + lines[at + 1:]
def is_whole(lines):
    """Is every name there before it's used, and does no sum get too big?"""
    known = {"a": 128, "b": 128}
    def fits(e, known): return e in COMPARE or e in known if isinstance(e, str) else size(e, known) < 2**30 and all(fits(one, known) for one in (e[1:2] if e[0] == "table" else e[1:])) if isinstance(e, tuple) else True
    for line in lines:
        what, inner = line[0], known
        if what in ("when", "repeat") and line[4 if what == "when" else 2] not in known: return False
        if what == "repeat": x = line[2]; inner = {**known, "i": 9, x: max(known[x], 32768)}
        if not all(fits(e, inner) for e in line[{"let": 2, "repeat": 3}.get(what, 1):]): return False
        if what == "let": known[line[1]] = size(line[2], known)
        elif what == "when": known[line[4]] = max(known[line[4]], size(line[5], known))
        elif what == "repeat": known[x] = max(known[x], 32768)
    return True


class Writer:
    def __init__(self, blocks, name): self.blocks, self.name, self.helpers = blocks, name, []
    def text(self, e):
        if isinstance(e, int): return str(e) if e >= 0 else f"({e})"
        if isinstance(e, str): return e
        if e[0] == "if": return self.blocks["if"].format(self.text(e[1]), self.blocks.get(e[2], e[2]), self.text(e[3]), self.text(e[4]), self.text(e[5]))
        if e[0] == "table": return self.blocks["table"].format(self.text(e[1]), self.blocks.get("between numbers", ", ").join(map(str, e[2])))
        if e[0] == "helper":
            name = f"{self.name}_h{len(self.helpers)}"; self.helpers.append(self.blocks["helper"].format(name)); return self.blocks["call"].format(name, self.text(e[1]))
        return self.blocks[e[0]].format(*map(self.text, e[1:]))
    def lines(self, lines):
        out = []
        for line in lines: out += self.blocks[line[0]].format(*[self.blocks.get(one, one) if isinstance(one, str) and one in COMPARE else self.text(one) for one in line[1:]]).split("\n")
        return out


class Batch:
    """Some functions in one program: what they really give, and what `holds` says about them."""
    def __init__(self, language, functions, top):
        self.language, self.functions, self.top, self.known = language, functions, top, {}; blocks = language.NUMBERS; run = top + "/run"; plain = "".join(self.one(f"f{i}", lines, "") for i, lines in enumerate(functions)); entries = blocks.get("between all", ", ").join(blocks["entry"].format(f"f{i}") for i in range(len(functions)))
        language.project(run, {language.MAIN: blocks["program"].replace("@functions@", plain).replace("@all@", entries)}); why = language.build(run)
        if why: raise base.Wrong(f"numbers don't compile, so a block is wrong: {why[:2000]}")
        number, out, err = base.call([*language.command(run), "all"], 300); self.ends = [tuple(map(int, line.split())) for line in out.splitlines()]
        if number != 0 or len(self.ends) != len(functions): raise base.Wrong(f"the numbers end with {number} at function {len(self.ends)} of {len(functions)}, so a block does something that isn't allowed: {err[-500:]}\n{self.one('f', functions[min(len(self.ends), len(functions) - 1)], '')}")
        texts, self.asked = [], []  # (the function's name, which one it is, what's asked about it)
        for i, (lines, (low, high)) in enumerate(zip(functions, self.ends)):
            for kind, a, b in ("right", low, high), ("low", low + 1, high), ("high", low, high - 1):
                if a > b: continue
                texts.append(self.one(f"f{i}_{kind}", lines, blocks["comment"].format(f"gives {a}..={b}") + "\n")); self.asked.append((f"f{i}_{kind}", i, ("gives", f"{a}..={b}")))
                texts.append(blocks["takes"].format(f"t{i}_{kind}", f"{a}..={b}") + blocks["asks"].format(f"c{i}_{kind}", f"t{i}_{kind}", f"f{i}_{kind}")); self.asked.append((f"c{i}_{kind}", i, (f"calls t{i}_{kind}", f"{a}..={b}")))
        self.what = language.project(top + "/check", {language.MAIN: blocks["lines"].replace("@functions@", "".join(texts))})
    def one(self, name, lines, comment): blocks = self.language.NUMBERS; writer = Writer(blocks, name); body = writer.lines(lines); return "".join(writer.helpers) + blocks["function"].format(comment, name, "\n    ".join(body)) + "\n"
    def examples(self, answers):
        """What really comes out with each example: {(function, its text): numbers, or why it's none}. An example counts for all that it doesn't name."""
        shown, runs = {}, []
        for name, i, (kind, line) in self.asked:
            for at in {each["at"] for one in answers.about(name) for each in one.get("types", []) if each["verdict"] == "mistake"}:
                given = {key: int(value) for key, value in re.findall(r"(\w+) = (-?\d+)(?![\w.])", at)}
                if strange := [f"{key} = {value}" for key, value in given.items() if key not in ("a", "b") or not -128 <= value <= 127]: shown[name, at] = f"{strange[0]} can't come in"; continue
                some = [-128, -127, -100, -10, -3, -1, 0, 1, 2, 3, 9, 10, 77, 100, 126, 127] if not given else range(-128, 128)
                runs += [(name, at, line, i, a, b, len(given) == 2) for a in ([given["a"]] if "a" in given else some) for b in ([given["b"]] if "b" in given else some)]
        todo = [*dict.fromkeys(one for run in runs if (one := run[3:6]) not in self.known)]  # the same always gives the same
        for part in range(0, len(todo), 2000):
            number, out, err = base.call([*self.language.command(self.top + "/run"), "at", *[str(one) for run in todo[part:part + 2000] for one in run]], 60); got = [*map(int, out.split())]
            if number != 0 or len(got) != len(todo[part:part + 2000]): raise base.Wrong(f"running the examples ends with {number}: {err[-500:]}")
            self.known.update(zip(todo[part:], got))
        for (name, at, line, i, a, b, is_whole), value in zip(runs, [self.known[run[3:6]] for run in runs]):
            if not is_whole and judge.fits(line, value): shown[name, at] = f"it leaves out what comes in, and with a = {a}, b = {b} it gives {value}"
            elif not isinstance(shown.get((name, at)), str): shown.setdefault((name, at), []).append(value)
        return shown
    def judge(self, holds=None, cache=None):
        """What's wrong with the answers as a whole, and what's wrong about each function."""
        answers = judge.ask(self.top + "/check", self.what, cache or self.top + "/cache", holds); shown = self.examples(answers); wrong, count = [[] for _ in self.functions], collections.Counter()
        for name, i, asked in self.asked:
            found = judge.judge(answers, name, [asked], [(value, False) for value in self.ends[i]], {at: got for (who, at), got in shown.items() if who == name}); count.update(found.count); wrong[i] += [(f"{kind}, asked about `{name.split('_')[1]}`, {'a call' if name[0] == 'c' else 'a line'}", why) for kind, why in found.wrong]
        return answers.faults, wrong, count


class Round:
    """One program with so many functions. Each different fault gets as small as it goes in so many rounds."""
    def __init__(self, language, pick, many, top): self.language, self.top, self.functions = language, top, [function(pick, lambda what: what in language.NUMBERS) for _ in range(many)]; self.batch = Batch(language, self.functions, top)
    def tally(self, holds=None, cache=None):
        faults, wrong, count = self.batch.judge(holds, cache); found = [("the answer as a whole", one, None) for one in faults]; left = [(*why[0], lines) for why, lines in zip(wrong, self.functions) if why]
        return {"functions": len(self.functions), "count": dict(count), "wrong": {f"{what}: {text_of(self.language, lines) if lines else why[:200]}": why for what, why, lines in found + (self.smallest(left[:3]) if holds is None else left)}}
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
        mark, count = judge.Mark("numbers", is_small), tally["count"]; mark.wrong = [f"numbers, {what}\n    {why}" for what, why in tally["wrong"].items()]; mark.least("functions", tally["functions"], 1000)
        for key, wants in ("gives right", "ok"), ("gives wrong", "mistake"), ("calls right", "ok"), ("calls wrong", "mistake"): mark.share(f"`{key}` said to be {wants}", count.get(f"{key}: {wants}", 0), sum(n for what, n in count.items() if what.startswith(key + ": ")), 50, 500)
        return mark
def text_of(language, lines): writer = Writer(language.NUMBERS, "f"); body = writer.lines(lines); return "".join(writer.helpers) + language.NUMBERS["function"].format("", "f", "\n    ".join(body))
