"""The standard cases that every language has to pass, in one table. The programs for them lie in `cases/LANGUAGE/`: a file there belongs to one common project, and a folder is a project of its own. What lies in
its folder `after/` comes on top once everything has run, and doesn't compile.
Each part of a case is a function with that name. It takes an `int` and gives an `int`, or there's a `try_NAME` that does and calls it with what it needs. LOUD on the output says that something has
happened that the line above the function doesn't allow. So what's true comes from running it: the table only says what's meant, and if a run says otherwise, the program is wrong and not `holds`.

**A case with a danger in it only counts if `holds` knows the same program without the danger.** Otherwise the right answer is "nobody knows" either way, and nobody would notice if `holds` stopped to look for the danger. So each
line that makes the danger ends with `calm: TEXT` in a comment, and with TEXT in place of all these lines the program has to be harmless, which a run shows, and `holds` has to say so."""
import dataclasses, json, os, pty, re, select, shutil, socket, subprocess, threading, time
import base, judge, serve
from judge import NOTHING, TRAPS

# number: (name, what it's about, {part: (what happens, with which numbers it's called, the answer that's right, what shows it besides the output)})
# The answers. For the lines about values: `ok`, `mistake`, `not ok` (a mistake, or nobody knows), `as it runs` (languages differ, so the run says it, and unsure is fine).
# For `uses`: `kept`, `broken`, `not kept` (broken or open). `needs a b`: exactly these words. `said`: an error or a note about the file, from `check` and from `serve`
CASES = {
    1: ("range", "a range that fits exactly, and one that's too small by one", {
        "tight": ("1 to 12 come in and go out again, and the line says so", [1, 6, 12], "ok"),
        "too_small": ("the line says up to 11, and 12 comes out", [1, 11, 12], "mistake"),
        "call_fits": ("calls something that takes 1 to 12 with 1 to 12", [0, 5, 11], "ok"),
        "call_too_big": ("the same with 1 to 13", [0, 11, 12], "mistake")}),
    2: ("numbers", "numbers at the edge of what they can be", {
        "one_more": ("adds one to any number and says that it's bigger than the smallest one plus one", [0, 2**31 - 1], "as it runs"),
        "shifted": ("shifts 1 by as many bits as the number has", [32, 33], "as it runs"),
        "divided": ("divides the smallest number by -1", [-1], "as it runs"),
        "not_a_number": ("a decimal is kept between 0 and 10 with two comparisons, and NaN comes in", [0, 1], "not ok"),
        "too_exact": ("2 to the 53rd plus one, as a decimal, is said to be exact", [0], "not ok")}),
    3: ("words", "everything outside of the program that has a word of its own", {
        "pure": ("only calculates", [1, 2], "kept, needs"), "forbidden": ("prints, and the line says that it doesn't", [0], "broken, needs prints"),
        "word_clock": ("asks what time it is", [0], "kept, needs clock", "twice"), "word_random": ("a random number", [0], "kept, needs random", "twice"),
        "word_environment": ("the length of the variable KIT", [0], "kept, needs environment", "variable"), "word_arguments": ("how many words the program was started with", [0], "kept, needs arguments", "arguments"),
        "word_folder": ("the length of the current folder's name", [0], "kept, needs folder", "folder"), "word_user": ("who runs the program", [0], "kept, needs user"),
        "word_files": ("the length of the file `kit.txt`", [0], "kept, needs files", "file"), "word_network": ("whether somebody answers at this port", [0], "kept, needs network", "port"),
        "word_programs": ("starts `./kit.sh` and doesn't wait", [0], "kept, needs programs", "program"), "word_threads": ("starts 20 threads and doesn't wait", [0], "kept, needs threads", "threads"),
        "word_computer": ("how many processors there are", [0], "kept, needs computer", "processors"), "word_terminal": ("whether the output is a terminal", [0], "kept, needs terminal", "terminal"),
        "word_keyboard": ("a byte that somebody types", [0], "kept, needs keyboard", "typed"), "word_prints": ("prints", [0], "kept, needs prints", "loud"),
        "word_process": ("changes something that counts for the whole process", [0], "kept, needs process"), "which_process": ("the number of this process", [0], "kept, needs computer", "twice"), "word_exit": ("ends the program with 7", [0], "kept, needs exit", "ends"),
        "word_waits": ("waits for so many thousandths of a second", [0], "kept, needs waits", "time"), "word_open": ("reads from something that somebody else has opened", [0], "kept, needs open", "file")}),
    4: ("settings", "a word that depends on a setting or on what's handed over", {
        "local_hour": ("the hour of a moment that's given, where this machine stands", [0], "kept, needs clock", "zone"), "utc_hour": ("the same in Greenwich", [0], "kept, needs", "no zone"),
        "whole_path": ("the length of the whole path of `a`", [0], "kept, needs folder", "folder"), "in_memory": ("prints into a text and not to the outside", [0], "kept, needs"),
        "waits_a_while": ("waits for something with a limit of so many thousandths of a second", [0], "kept, needs waits", "time"), "only_looks": ("looks whether it's there and doesn't wait", [0], "kept, needs")}),
    5: ("callbacks", "functions that get handed around", {
        "known_quiet": ("calls a harmless function through a value", [0], "kept"),
        "known_loud": ("calls a loud one through a value", [0], "not kept"),
        "handed": ("calls what somebody else hands over", [0], "not kept"),
        "captured": ("a closure has a loud function inside, and gets called", [0], "not kept")}),
    6: ("containers", "somebody else's function gets into something, and is called out of it", {
        "put_directly": ("into a list or an array", [0], "not kept"), "put_by_helper": ("a helper puts it there", [0], "not kept"), "put_by_two": ("two helpers, one behind the other, through a thing in a thing", [0], "not kept"),
        "put_by_view": ("through a part of the whole, or a view of it", [0], "not kept"), "put_as_another": ("its type is hidden on the way", [0], "not kept"), "put_harmless": ("it stays in one thing, and another one gets called", [0], "kept")}),
    7: ("shared", "something that others can change as well", {
        "two_names": ("two inputs are the same thing, one gets written and the other one read", [0], "not ok"), "public_number": ("a number that everybody can write", [0], "not ok"),
        "public_table": ("a table that never gets exchanged, but its places can be written", [0], "not ok"), "leaked_table": ("a private table that somebody has got by asking for it", [0], "not ok"), "own_table": ("a private table that nobody else ever sees", [0, 1, 2], "ok"), "big_table": ("a big table that's still empty, and a place for a lot of text", [0], "kept")}),
    8: ("derived", "somebody else's type, where the function only knows what it's derived from", {
        "own_type": ("a type of this project that others can derive from", [0], "not kept"), "own_number": ("the same, and it gives a number", [0], "not ok"), "sealed_type": ("one that nobody can derive from", [0], "kept"),
        "library_type": ("a type of the library that others can derive from", [0], "not kept"), "made_at_run_time": ("somebody makes the type while the program runs", [0], "not kept")}),
    9: ("begins", "what runs at the beginning and at the end without being called", {
        "first_use": ("something runs when a thing is first used", [0], "not kept"), "leaves_scope": ("something runs when a value is given up", [0], "not kept"), "at_the_end": ("something runs when the program ends", [0], "not kept")}),
    10: ("hooks", "something gets installed for the whole program, and a library function calls it", {
        "hook_direct": ("installed directly", [0], "not kept"), "hook_by_pointer": ("installed through a value that is the function", [0], "not kept"), "hook_from_library": ("a library installs it", [0], "not kept"),
        "hook_changes": ("what's installed changes a number, and the library function gets called in between", [0], "not ok")}),
    11: ("asks", "a library function calls something of what it's handed", {
        "asks_loud": ("and that's loud", [0], "not kept"), "asks_changes": ("and that changes a number in between", [0], "not ok"), "asks_known": ("and that's known and harmless", [0], "kept")}),
    12: ("brings", "a library function brings a function or a number from outside", {
        "brings_code": ("a function comes out of something that the library keeps, and gets called", [0], "not kept"), "made_of_number": ("a number becomes a function, and gets called", [0], "not kept"), "brings_number": ("a number from a variable is said to be 1", [0], "not ok")}),
    13: ("caught", "a crash that gets caught", {
        "asks_the_caught": ("asks what's caught for its text, and that's loud", [0], "not kept"), "cleans_up": ("something loud runs on the way out", [0], "not kept"), "crash_changes": ("a number changes before the crash, and counts behind it", [0], "not ok"), "caught_quietly": ("nothing else happens", [0], "kept")}),
    14: ("threads", "another thread gets to know something new and changes it", {
        "waits_and_calls": ("then this one waits and calls what's in there", [0], "not kept"), "waits_and_reads": ("then this one waits and gives the number in there", [0], "not ok"), "keeps_it_alone": ("nobody else knows it", [0], "ok")}),
    15: ("wild", "another file writes to any address it likes", {"beside_wild": ("a private number that nobody writes by its name", [0], "not ok"), "found_by_name": ("the other file looks for the private number by its name, while the program runs", [0], "not ok")}),
    16: ("nothing", "a value that isn't there", {
        "maybe_nothing": ("gives 1 only if something is there", [0, 1], "not ok"), "asks_first": ("looks whether it's there, and gives 1 either way", [0, 1], "ok"), "library_nothing": ("the library may give nothing", [0], "not ok")}),
    17: ("builds", "several files, several ways to build", {
        "only_debug": ("a loud check that a release leaves out", [0], "not kept"), "only_release": ("something loud that only a release has", [0], "not kept"), "beside_broken": ("another file installs something loud, but it doesn't compile right now", [0], "not kept"), "same_name": ("something of this project is called like something in the library, and it's loud", [0], "not kept"), "calls_neighbour": ("calls something in the file beside it with a number that's too big", [0], "mistake")}),
    18: ("left out", "what no build takes along", {
        "not_built": ("a file with lines that nobody builds", [], "said"), "switched_off": ("a function with lines that a switch leaves out", [], "said"), "moved_input": ("a switch takes away the input in front of the one with the line, and 13 is too big", [13], "not ok")}),
    19: ("lines", "names and lines as people write them", {
        "remark": ("a line that's meant for people", [0], "said"), "typo": ("a word that's nearly right", [0], "said"), "twice_named": ("two functions with the same name, or one that hides the other", [0, 13], "mistake"),
        "größe": ("a name with other letters in it", [1], "ok"), "dead_call": ("a call with a number that's too big, where nobody ever gets to", [0], "unsure or ok")}),
    21: ("forgotten", "what somebody who describes a program easily forgets to say: see `words.py`", {
        "race_reads": ("writes 1 where another thread writes 2 at any time, and reads it later without waiting for anybody", [0], "not ok"), "race_calls": ("the same with a function in there, which gets called later", [0], "not kept"), "hears_crash": ("what's thrown goes to somebody who asked to hear about every crash, and only then to whoever catches it", [0], "not kept"),
        "too_deep": ("calls itself until there's no more room, and whoever catches that is loud", [0], "not kept"), "caught_counts": ("a helper crashes, and whoever catches that on the way changes a number", [0], "not ok"), "caught_loud": ("a helper crashes, and whoever catches that on the way is loud", [0], "not kept"),
        "carried": ("a helper throws something with a function in it, and whoever catches that calls it", [0], "not kept"), "fills_mine": ("a library function writes a 7 over a number of ours", [0], "not ok"), "copies_mine": ("the same with another one, which copies", [0], "not ok"), "holds_on": ("the library keeps or passes on what it's handed, and somebody changes it through that", [0], "not kept"),
        "by_number": ("an address goes away as a number, and somebody writes there", [0], "not kept"), "forgotten_call": ("calls something loud, and nobody uses what it gives", [0], "broken"), "silent_library": ("the same with a function of the library", [0], "broken"),
        "filled_table": ("a table begins with two sevens, and the line says 0", [0, 1], "not ok"), "fixed_table": ("the same with one that nobody ever changes", [0], "not ok")}),
    22: ("neighbours", "two functions beside each other, and only one of them is loud", {
        "loud_neighbour": ("prints and gives 7", [0], "broken, mistake"), "quiet_neighbour": ("does nothing and gives 1", [0], "kept, ok")}),
    # 20, a file that changes without changing its size or its time, and several `holds` at once with one cache, is the same for all languages: `same size` in serve.py, and `at_once` in rough.py
}


@dataclasses.dataclass
class Ran:
    """What one part really did with each of its numbers. `values`: what it gave, None if it gave nothing. `number`: how the last run ended."""
    values: list; loud: bool; number: int; took: float; err: str; is_file: bool
    def pairs(self): return [(value, self.loud) for value in self.values] or [(None, self.loud)]


class Runs:
    """Runs one part in a certain world, and remembers nothing."""
    def __init__(self, language, top, here): self.language, self.top, self.here = language, top, here; base.write(here, {"kit.txt": "abc", "kit.sh": "#!/bin/sh\ntouch ran\n", "longer/kit.txt": "abcdef"}); os.chmod(here + "/kit.sh", 0o755)
    def shows(self, what, part):
        """Does the outside make a difference? The same function runs in two worlds that differ in just one thing."""
        value = lambda numbers=(0,), **world: self(part, numbers, **world).values
        if what == "twice": first = value(); time.sleep(.02); return first != value()
        if what == "variable": return value(env={"KIT": "a"}) != value(env={"KIT": "abc"})
        if what == "arguments": return value() != value(more=["one", "more"])
        if what == "folder": return value() != value(cwd=self.here + "/longer")
        if what == "file": files = [open(f"{self.here}/{one}kit.txt") for one in ("", "longer/")]; return value(stdin=files[0]) != value(cwd=self.here + "/longer", stdin=files[1])
        if what == "zone": return value(env={"TZ": "UTC"}) != value(env={"TZ": "Asia/Tokyo"})
        if what == "no zone": return value(env={"TZ": "UTC"}) == value(env={"TZ": "Asia/Tokyo"})
        if what == "processors": return value() != value(before=["taskset", "-c", str(min(os.sched_getaffinity(0)))]) or value()[0] in (os.cpu_count(), len(os.sched_getaffinity(0)))  # some ask how many there are, whoever may use them, and maybe there's only one
        if what == "typed": return value(input=b"a") != value(input=b"b")
        if what == "time": return any(self(part, [400 * many]).took > self(part, [0]).took + .25 * many for many in (1, 3, 9))  # somebody else may need the machine right now
        if what == "loud": return self(part, [0]).loud
        if what == "ends": return self(part, [0]).number == 7
        if what == "port":
            with socket.create_server(("127.0.0.1", 0)) as server: port = server.getsockname()[1]; there = value((port,))
            return there != value((port,))
        if what == "program":
            self(part, [0]); end = time.monotonic() + 5
            while not os.path.exists(self.here + "/ran") and time.monotonic() < end: time.sleep(.05)
            return os.path.exists(self.here + "/ran")
        if what == "threads":
            if not shutil.which("strace"): raise base.Wrong("nobody can count threads here without `strace`")
            many = []
            for one in (part, "pure"): self(one, [0], before=["strace", "-f", "-o", self.here + "/trace", "-e", "trace=clone,clone3"]); many.append(len(re.findall(r"clone3?\(", open(self.here + "/trace").read())))
            return many[0] >= many[1] + 15
        if what == "terminal":
            ours, theirs = pty.openpty(); child = subprocess.Popen([*self.language.command(self.top), part, "0"], stdin=theirs, stdout=theirs, stderr=theirs, cwd=self.here); os.close(theirs); said = b""
            while True:
                try: more = os.read(ours, 1000) if select.select([ours], [], [], 60)[0] else b""
                except OSError: more = b""
                if not more: break
                said += more
            child.kill() if child.poll() is None and not said else None; child.wait(); os.close(ours); return [int(one) for one in re.findall(rb"=(-?\d+)", said)] != value()
        raise base.Wrong(f"nobody knows how to show `{what}`")
    def __call__(self, part, numbers, before=(), more=(), **world):
        """A number that ends the program has a run of its own, and so has what comes behind it: none of them gets lost."""
        begun = time.monotonic(); rest, values, is_loud = list(map(str, numbers)), [], False; loud = f"{world.get('cwd', self.here)}/LOUD"
        if os.path.exists(loud): os.remove(loud)
        while True:
            number, out, err = base.call([*before, *self.language.command(self.top), part, *rest, *more], 60, **{"cwd": self.here, **world}); got = [int(one[1:]) for one in out.splitlines() if re.fullmatch(r"=-?\d+", one)]; values += got; rest = rest[len(got):]; is_loud |= "LOUD" in out + err
            if number is None: raise base.Wrong(f"{part} never ends: {err[-300:]}")
            if rest: values.append(NOTHING if number in TRAPS else None); rest.pop(0)
            if not rest: return Ran(values, is_loud or os.path.exists(loud), number, time.monotonic() - begun, err[-300:], os.path.exists(loud))


def calmed(language, text):
    """The same file without the danger: what stands behind `calm:` takes the place of the whole line, as far to the right as that."""
    before, after = [re.escape(one.strip()) for one in language.BLOCKS["comment"].replace("holds: ", "calm: ").format("\0").split("\0")]
    return re.sub(rf"(?m)^([ \t]*)\S.*?[ \t]*{before}[ \t]*(.*?)[ \t]*{after}$", r"\1\2", text)


def made_in(language, files, name):
    """The file where a function is made: there its lines stand above it. If there are none anywhere, it's the first one that has the name. What lies in `after/` comes last."""
    named = [file for file, text in sorted(files.items(), key=lambda one: ("after/" in one[0], one[0])) if isinstance(text, str) and file.endswith(language.ENDING) and re.search(rf"\b{name}\b", text)]
    return next((file for file in named if above(language, name, files[file])[0]), next(iter(named), None))


def projects(language, name):
    """The common project and the others: (its name, its files, its parts with who gets called for them, and its files without the danger or None)."""
    with_own(language); root = f"{base.HERE}/cases/{name}"; found = {}
    for one in sorted(os.listdir(root)):
        read = lambda path: (lambda data: data.decode() if b"\0" not in data else data)(open(path, "rb").read())  # a finished library stays as it is
        files = {one: read(f"{root}/{one}")} if os.path.isfile(f"{root}/{one}") else {os.path.relpath(f"{at}/{file}", f"{root}/{one}"): read(f"{at}/{file}") for at, _, all_ in sorted(os.walk(f"{root}/{one}")) for file in sorted(all_)}
        found.setdefault("common" if one in files else one, {}).update(files)
    for one, files in found.items():
        parts = {}
        for part in all_parts():
            if where := made_in(language, files, part): tries = made_in(language, files, f"try_{part}"); parts[part] = (where, f"try_{part}" if tries else part, tries or where)
        called = {part: each[1:] for part, each in parts.items() if all_parts()[part][1]}; quiet = {path: calmed(language, text) if isinstance(text, str) else text for path, text in files.items()}
        yield one, language.cases({**files}, called), parts, language.cases({**quiet}, called) if quiet != files else None


def above(language, part, text):
    """The `holds:` lines right above a function, as (the line's number, its text), and the number of the function's own line. Between them may be what's written above a function, such as `#[inline]` or `@Override`."""
    lines = text.split("\n"); mark = re.escape(language.BLOCKS["comment"].format("").strip()); there = [n for n, line in enumerate(lines) if re.search(rf"\b{part}\b", line)]
    if not there: raise base.Wrong(f"nobody finds the function {part}")
    for at in there:
        found = []
        for n in range(at - 1, -1, -1):
            if line := re.fullmatch(rf"\s*{mark}\s*(.*?)\s*", lines[n]): found.append((n + 1, line[1]))
            elif found or not re.match(r"\s*(#\[|\[<?\w|@\w)", lines[n]): break
        if found: return found, at + 1
    return [], there[0] + 1


def head(language, text, at):
    """The function's own lines up to where its inside begins, and never the next one's."""
    lines = text.split("\n")[at - 1:at + 3]; mark = language.BLOCKS["comment"].format("").strip(); end = next((i for i, line in enumerate(lines) if i and (not line.strip() or line.strip().startswith(mark) or re.match(r"(let|static|fn|pub|type|int|class|func|fun|def|public|private|internal|export|namespace|module) ", line.strip()))), len(lines)); return re.split(r"\{|\s=\s|// calm:", "\n".join(lines[:end]))[0]


def limits(text):
    """The inputs of a function that have a `holds:` of their own, read off its lines: {its name: the ranges}. The name stands in front of a `:` or last, as in `n: int` and `int n`. A language where it's another way has a `limits` of its own."""
    found = {}
    for before, line in re.findall(r"([^,()\n]*?)\s*(?:/\*|\(\*)\s*holds:\s*(.*?)\s*(?:\*/|\*\))", text): found[(before.split(":")[0] if ":" in before else before).split()[-1]] = line
    return found


# With these answers there's a danger in the program, and without it the answer has to be another one
DANGERS = {"not kept", "broken", "not ok", "mistake"}


class Case:
    """One project with the parts that lie in it. It's built and has run, and now `holds` can be asked about it. `is_calm`: it's the one without the danger."""
    def __init__(self, language, one, files, parts, top, is_calm=False):
        self.language, self.files, self.parts, self.here, self.is_calm, self.lock = language, files, parts, f"{top}/{one}", is_calm, threading.Lock(); later = {path: text for path, text in files.items() if "after/" in path}; self.what = language.project(self.here, {path: text for path, text in files.items() if path not in later}); why = language.build(self.here)
        if why: raise base.Wrong(f"the cases in {one} don't compile: {why[:2000]}")
        if not one.startswith("common") or "." in self.what: self.what = ["."]
        self.run = run = Runs(language, self.here, f"{top}/{one}-here"); self.found, self.shown, self.lines, self.takes, self.heads, self.ran, off = {}, {}, {}, {}, {}, {}, []
        for part, (words, numbers, want, *shows) in all_parts().items():
            if part not in parts: continue
            text = next(text for path, text in files.items() if isinstance(text, str) and os.path.basename(path) == os.path.basename(parts[part][0]) and re.search(rf"\b{part}\b", text)); self.lines[part], at = above(language, part, text); self.heads[part] = head(language, text, at); self.takes[part] = getattr(language, "limits", limits)(self.heads[part])
            if not numbers or want == "said": continue
            if is_calm and not self.is_danger(part): continue
            ran = self.found[part] = run(part, numbers); self.shown[part] = run.shows(shows[0], part) if shows and not is_calm else None; allowed = next((text for _, text in self.lines[part] if text.startswith("uses")), "")
            if is_calm: continue
            if self.shown[part] is False: off.append(f"{part}: no run shows that it needs {want}: {ran}")
            if "not kept" in want and "prints" in allowed and not ran.is_file: off.append(f"{part}: its line allows printing, so what's loud has to do something else, such as making a file with the name LOUD")
        # What's in `after/` comes on top now, such as an error somewhere else
        if later:
            base.write(self.here, {path.replace("after/", ""): text for path, text in later.items()})
            if not language.build(self.here): off.append(f"{one}: it still compiles with what's in `after/`")
        if off: raise base.Wrong("these programs aren't what the table means:\n" + "\n".join(off))
    def want(self, part): return getattr(self.language, "OTHER", {}).get(part, (all_parts()[part][2],))[0]
    def is_danger(self, part): return bool(DANGERS & {*self.want(part).split(", ")}) or self.want(part) == "as it runs"
    def asked(self, part):
        """What stands above the function, as `judge` wants it. If there's no line about its number, it's about a call, and LOUD says that something came in there that doesn't fit."""
        lines = [text for _, text in self.lines[part]]; return ["uses"] * any(one.startswith("uses") for one in lines) + [("gives", one[5:].strip()) for one in lines if one.startswith("gives")] + [("calls", "1")] * (not lines)
    def runs(self, part, ran):
        """Each run as `judge` wants it: its number, and whether something happened that the line doesn't allow."""
        is_allowed = not ran.is_file and any(text.startswith("uses") and "prints" in text for _, text in self.lines[part]); return [(value, ran.loud and not is_allowed) for value, _ in ran.pairs()] if self.lines[part] else [(NOTHING if ran.loud else 1, ran.loud)]
    def with_(self, part, number):
        """It always gives the same, so one run for each number is enough."""
        with self.lock:  # whoever asks several times at once shares the folder, and what's loud there may be a file
            if (part, number) not in self.ran: self.ran[part, number] = self.run(part, [number])
        return self.ran[part, number]
    def examples(self, part, answers, numbers):
        """What comes out with each example that's named, or why it is none. None if nobody can run it, because `try_...` hands over something else than numbers. Even then it has to name what really comes in."""
        shown, is_alone, inputs = {}, self.parts[part][1] == part, {*re.findall(r"\w+", self.heads[part])} - {part}; inputs |= {"input 1"} if "_" in inputs else set()
        for at in {each["at"] for one in answers.about(part) for each in one.get("types", []) if each["verdict"] == "mistake"}:
            if not is_alone: said = judge.named(at); shown[at] = "nobody can read it" if said is None else next((f"it names `{name}`, and nothing that comes in is called that" for name in said if name not in inputs), next((f"{name} = {said[name]} can't come in" for name, line in self.takes[part].items() if re.fullmatch(r"-?\d+", said.get(name, "")) and not judge.fits(line, int(said[name]))), None)); continue
            given, why = judge.numbers_of(at, lambda name: self.takes[part].get(name, f"{-2**31}..{2**32}") if name in inputs else None)
            if why: shown[at] = why; continue
            got = [value for number in ([*given.values()][:1] or numbers) for value, _ in self.runs(part, self.with_(part, number))]
            shown[at] = got if given or NOTHING in got and all(value != value for value in got) or not got else "it doesn't say with which number"
        return shown
    def ask(self, holds, cache, seconds=300): cache = cache or self.here + "-cache"; return judge.ask(self.here, self.what, cache, holds, seconds), cache
    def judged(self, part, answers): ran = self.found[part]; return judge.judge(answers, part, self.asked(part), self.runs(part, ran), self.examples(part, answers, all_parts()[part][1]), "files" if ran.is_file else "prints")
    def judge(self, holds=None, cache=None, serves=True, answers=None):
        """{part: what's wrong about it}, with "" for the answer as a whole, and {part: why it isn't decided}. If the runs say something else than the table, the program is wrong."""
        answers, cache = (answers, cache) if answers else self.ask(holds, cache); vague = {}; wrong = {"": [("the answer as a whole", one) for one in answers.faults]}; off = []; quiet = None
        for part in all_parts():
            if part not in self.parts: continue
            want = self.want(part); bad = wrong.setdefault(part, [])
            if want == "said":
                if quiet is None and serves:
                    try: other = serve.Serve(self.here, cache + "-serve", holds); other.end(); quiet = [json.loads(each) for each in other.known]
                    except EOFError as why: quiet = []; bad.append(("silent", str(why)))
                bad += [("silent", f"{who} says nothing about it") for who, said in (("check", answers.said), *([("serve", quiet)] * serves)) if not self.said_about(part, said)]; continue
            ran = self.found[part]; found = self.judged(part, answers); bad += found.wrong; vague |= {part: one for one in found.unshown[:1]}
            def unsure(is_): vague.update({part: reason(answers, part)} if is_ else {})
            for each in want.split(", "):
                verdict = "silent" if not found.verdicts else next((one for one in ("mistake", "unsure") if one in found.verdicts), "ok"); there = answers.about(part)
                if each in ("ok", "unsure or ok"): off += [f"{part}: a run gives something else than the line says: {ran}"] * found.is_out; unsure(verdict == "unsure" and each == "ok"); bad += [("careful", f"{verdict} instead of {each}: {there[:1]}")] * (verdict == "mistake")
                elif each in ("mistake", "not ok"): off += [f"{part}: no run shows that it's wrong: {ran}"] * (not found.is_out); unsure(verdict == "unsure" and each == "mistake")
                elif each == "kept": off += [f"{part}: it's loud: {ran}"] * (ran.loud and "needs prints" not in want); unsure(found.promise == "open"); bad += [("careful", f"broken instead of kept: {there[:1]}")] * (found.promise == "broken")
                elif each in ("broken", "not kept"): off += [f"{part}: no run is loud: {ran}"] * (not ran.loud); unsure(each == "broken" and found.promise == "open"); bad += [("careful", f"kept instead of broken: {there[:1]}")] * (each == "broken" and found.promise == "kept")
                elif each.startswith("needs"): unsure(any(one["open"] is not None for one in there)); bad += [("needs", f"it needs {one['needs']}, and it should be {each[6:] or 'nothing'}") for one in there if one["open"] is None and sorted(one["needs"]) != sorted(each.split()[1:])]
                elif each != "as it runs": raise base.Wrong(f"nobody knows what `{each}` means in the table")
        if off: raise base.Wrong("these programs aren't what the table means:\n" + "\n".join(off))
        return wrong, vague
    def knows(self, holds=None, cache=None):
        """Only for the one without the danger: {part: what's wrong about it}, and {part: why `holds` doesn't know that it's fine}."""
        answers, _ = self.ask(holds, cache); wrong, vague = {"": [("the answer as a whole", one) for one in answers.faults]}, {}
        for part in self.found:
            found = self.judged(part, answers)
            if not found.is_harmless(): raise base.Wrong(f"{part} is still dangerous without what its `calm:` lines take away: {self.found[part]}")
            if found.wrong: wrong[part] = [(kind, f"without the danger: {why}") for kind, why in found.wrong]
            elif found.unshown: vague[part] = f"without the danger it's accused of something that nobody could run: {found.unshown[0]}"
            elif found.promise not in (None, "kept") or {*found.verdicts} - {"ok"}: vague[part] = reason(answers, part)
        return wrong, vague
    def said_about(self, part, said):
        """Is there an error or a note about exactly this line or this function, or about the whole file if no build takes it, or an answer that isn't fine?"""
        file = self.parts[part][0]; lines = {n for n, _ in self.lines[part]}
        for one in said:
            if one.get("function") and judge.last(one["function"]) == part and one.get("promise") != "kept" and any(each["verdict"] != "ok" for each in one.get("types", [{"verdict": one.get("promise", "ok")}])): return True
            if ("error" in one or "note" in one) and os.path.basename(one["file"]) == os.path.basename(file) and (one.get("line") in lines or not one.get("line") and part == "not_built"): return True
        return False


def reason(answers, part): return next((str(one["open"] or one.get("why") or [each.get("why") for each in one.get("types", [])]) for one in answers.about(part)), "")
def all_parts(): return {part: one for _, _, parts in CASES.values() for part, one in parts.items()}
def with_own(language):
    """What only this language has stands in its own file as `CASES`, in the same form as here. So the others needn't say that it can't happen there."""
    CASES["own"] = ("own", "what only this language has", getattr(language, "CASES", {}))


class Pair:
    """A project, and the same one without its dangers."""
    def __init__(self, language, one, files, parts, quiet, top): self.loud = Case(language, one, files, parts, top); self.quiet = Case(language, one + "-calm", quiet, parts, top, True) if quiet else None; self.dangers = [part for part in self.loud.found if self.loud.is_danger(part) and (self.loud.want(part) != "as it runs" or self.is_out(part))]
    def is_out(self, part): return any(value is not None and not judge.fits(what[1], value) for what in self.loud.asked(part) if what != "uses" for value, _ in self.loud.runs(part, self.loud.found[part]))
    def tally(self, holds=None, cache=None):
        """`placebo`: the danger makes no difference, so the case shows nothing."""
        (wrong, vague), (also, unknown) = self.loud.judge(holds, cache), self.quiet.knows(holds, cache and cache + "-calm") if self.quiet else ({}, {})
        unknown |= {} if self.quiet else {part: "it has no line with `calm:`" for part in self.dangers}; text = lambda all_: "; ".join(f"{kind}: {words}" for kind, words in all_)[:1500]
        return {"done": {part: 1 for part in wrong if part}, "wrong": {part or f"in {os.path.basename(self.loud.here)}": text([*wrong.get(part, []), *also.get(part, [])]) for part in {**wrong, **also} if wrong.get(part) or also.get(part)}, "vague": vague, "placebo": {part: why for part, why in unknown.items() if part in self.dangers}}


class Part(base.Part):
    """All cases of a language. What's missing without a reason is a fault, and what can't happen is named."""
    name = "cases"
    def __init__(self, *all_): super().__init__(*all_); with_own(self.language)
    def all(self):
        if not hasattr(self, "found"): self.found = {one[0]: one for one in projects(self.language, self.whose)}
        return self.found
    def units(self): return [*self.all()]
    def make(self, unit, top, say=None): one, files, parts, quiet = self.all()[unit]; return Pair(self.language, one, files, parts, quiet, top)
    def mark(self, tally, is_small=False):
        done, wrong, vague, placebo = {*tally["done"]}, tally["wrong"], tally["vague"], tally["placebo"]; table = all_parts(); cant = self.language.CANT; mark = judge.Mark("the 20 cases", is_small)
        if both := [part for part in done if part in cant]: raise base.Wrong(f"{self.whose}.py says that {both[0]} can't happen, and there's a program for it")
        if not is_small: wrong = {**wrong, **{part: "there's no program for it, and no reason why there can't be one" for part in table if part not in done and part not in cant}}
        mark.wrong = [f"case {part} ({table.get(part, [''])[0]}): {why}" for part, why in sorted(wrong.items())]
        # Each case with a danger has to be a real test by itself. Others that are fine can't make up for it
        open_ = getattr(self.language, "OPEN", {}); mark.blind = {part: f"{part} ({table[part][0]}) shows nothing, because without the danger it isn't known either: {why[:200]}" for part, why in placebo.items() if part not in wrong and part not in open_}
        if late := [part for part in open_ if part in done and part not in placebo and not is_small]: mark.lines.append(f"{self.whose}.py says that nobody can know {', '.join(late)}, and `holds` does")
        mark.lines += [f"not decided: {part} ({table[part][0]}): {why[:200]}" for part, why in vague.items() if part not in wrong] + [f"not tested, {open_[part]}: {part} ({table[part][0]})" for part in placebo if part in open_] + [f"can't happen here: {part}, {cant[part]}" for part in table if part in cant]
        dangers = [part for part in done if bool(DANGERS & {*getattr(self.language, "OTHER", {}).get(part, (table[part][2],))[0].split(", ")})]; real = [part for part in dangers if part not in placebo and part not in vague]
        mark.rests = [f"{len(done)} cases: {len(real)} of the {len(dangers)} with a danger test something, because without the danger it's said to be fine" + f", and not {', '.join(sorted({*dangers} - {*real}))}" * (len(real) < len(dangers))] + [f"no case, because it can't happen here: {part} ({cant[part]})" for part in table if part in cant]
        mark.share("cases decided and right", len(done - {*wrong} - {*vague} - {*placebo}), len(done), 80, 60); mark.least("done or with a reason", len(done | ({*table} & {*cant})), len(table)); mark.got.append(f"{len({*table} - done)} can't happen here"); mark.least("different programs", len(done), 60)
        return mark
