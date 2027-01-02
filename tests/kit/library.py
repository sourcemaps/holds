"""The library as it really is. Each call from a language's list (`LIBRARY`) runs by itself under `strace`, and what it asks the system for has to stand in what `holds` says that it needs. Nobody writes down the words here,
so a wrong line in the tables of `holds` can't come with the same mistake in the kit. What a call changes or gives goes into `state`, and the line above says that it's 1: if it's another number for real, or not always
the same one, `holds` may not say that it's fine, or that nothing from outside is needed.

What doesn't show here: the clock and the environment are no questions to the system, so only a number that changes tells of them, and waiting for another thread isn't told apart from the waiting of the machine itself.
An empty call shows what the program does anyway, and that doesn't count.

A call can also be three texts: what the function takes, what its caller hands over, and the call. Then somebody else decides what the library does, such as with a stream or a comparer that comes along. If it takes nothing (""), the second one is what the
caller changes before, such as where the output goes. What the caller does for that isn't the function's, so each of these has a twin without the call, and only what goes beyond it counts."""
import collections, concurrent.futures, os, re, shutil, time
import base, cases, judge

# What the system gets asked, and the words that this may belong to. One of them is enough
PATHS = "openat openat2 open creat stat lstat newfstatat statx faccessat faccessat2 access readlink readlinkat unlink unlinkat mkdir mkdirat rmdir rename renameat renameat2 truncate chmod fchmodat utimensat symlink symlinkat link linkat mknod mknodat statfs chown fchownat inotify_add_watch getxattr lgetxattr setxattr".split()
PLAIN = {call: words for words, all_ in {"folder": "getcwd", "folder process": "chdir fchdir", "programs": "execve execveat fork vfork", "programs process exit": "kill tgkill tkill pidfd_send_signal", "computer": "uname sysinfo sched_getaffinity getcpu getrusage", "computer process": "getpriority",
    "computer programs process": "getpid gettid getppid getsid getpgid getpgrp", "user": "getuid geteuid getgid getegid getresuid getresgid getgroups", "waits": "nanosleep clock_nanosleep pause rt_sigtimedwait rt_sigsuspend", "waits programs": "wait4 waitid", "clock waits process": "timerfd_create timerfd_settime timer_create setitimer alarm",
    "network": "socket", "process programs": "setsid setpgid", "process user": "umask setpriority setrlimit setuid setgid setreuid setregid setresuid setresgid setgroups sched_setaffinity sched_setscheduler mlockall", "files": "sync syncfs", "open files programs process": "msgget semget shmget mq_open"}.items() for call in all_.split()}
SPECIAL = [(one, words) for one, words in (("clone3?\\(.*CLONE_THREAD", "threads files"), ("readv?\\(random", "random"), ("clone3?\\(", "programs"), ("readv?\\(0,", "keyboard open"), ("writev?\\([12],", "prints open"), ("ioctl\\(\\d+, (?:TC|TIOC)", "terminal prints keyboard"), ("(?:connect|bind|sendto)\\(.*AF_INET", "network"), ("prlimit64\\((?!.*, NULL, )", "process"), ("sched_setscheduler\\(.*SCHED_OTHER", "threads process user"))]  # the last one is what's usual anyway, and some languages say it for each new thread
LOOKS = {"stat", "lstat", "newfstatat", "statx", "access", "faccessat", "faccessat2", "readlink", "readlinkat"}  # whoever starts a program looks for it in this folder as well, and `programs` covers that
SURE = {"execve", "execveat", "fork", "vfork", "kill", "tgkill", "tkill", "umask", "chdir", "sync", "syncfs", "wait4", "waitid"}  # no machine does this by itself
NAMES = [*PATHS, *PLAIN, *"clone clone3 read readv write writev ioctl dup dup2 dup3 fcntl socket socketpair connect bind sendto prlimit64 exit_group".split()]
# Which files belong to which words. Any other one counts only if it lies in the folder of the run, because everything around a program reads its own files
BELONGS = [(r"/zoneinfo|/etc/localtime|/etc/timezone", "clock environment"), (r"/etc/(?:passwd|group|shadow|nsswitch\.conf)|nscd|/proc/self/loginuid|/run/systemd/userdb", "user network"), (r"/etc/(?:resolv\.conf|host\.conf|hosts|gai\.conf|services|protocols|networks)", "network user"),
    (r"/sys/devices/system|/proc/(?:cpuinfo|meminfo|loadavg|stat|sys/kernel|version|uptime)|/etc/(?:hostid|hostname|machine-id|os-release)", "computer"), (r"/usr/(?:lib|share)/locale|LC_MESSAGES|/usr/share/i18n", "environment"), (r"/dev/(?:ptmx|pts|tty)", "terminal"), (r"/dev/log", "prints")]


def asked(line, here, names):
    """The words that one question to the system may belong to, and whether it counts even if it's only asked once. None: it says nothing. `names`: the texts in the call, and only files that are called like one of them count."""
    call = line.split("(")[0]
    if call in PATHS:
        path = re.search(r'"((?:[^"\\]|\\.)*)"', line)
        if not path: return None
        for files, words in BELONGS:
            if re.search(files, path[1]): return words, words != "computer"
        own = re.sub(rf"^(?:{re.escape(here)}|/tmp)/|^\./", "", path[1]); return ("files programs" if call in LOOKS else "files", True) if not own.startswith("/") and any(name and own.startswith(name) or name in (".", here) and path[1].rstrip("/") in (".", here) for name in names) else None
    # A machine may ask for threads and for chance once for itself, such as for its hash tables
    return next(((words, not {"threads", "random"} & {*words.split()}) for what, words in SPECIAL if re.match(what, line)), (PLAIN[call], call in SURE) if call in PLAIN else None)
def straight(text):
    """All lines as (who, the question). Some languages work with a copy of the output's number, so each copy gets the number that it stands for: 0, 1 or 2."""
    means, found = {"0": "0", "1": "1", "2": "2"}, []
    for one in map(re.compile(r"(\d+) +(.*)").match, text.splitlines()):
        if not one: continue
        who, line = one.groups(); there, gives = re.match(r"(\w+)\((\d+)\b(.*)", line), re.search(r"= (\d+)(?: \(.*\))?$", line); call, file, rest = there.groups() if there else (None, None, None); got = gives and gives[1]
        if got and int(got) > 2 and (call in ("dup", "dup2", "dup3") or "F_DUPFD" in line): means.pop(got, None); means.update({got: means[file]} if file in means else {})
        elif got and int(got) > 2 and line.startswith(("open", "socket", "creat")): means.pop(got, None); means.update({got: "random"} if re.search(r'"/dev/u?random"', line) else {})  # only to look whether it's there is nothing: a library does that once for itself
        elif call in ("read", "readv", "write", "writev", "ioctl") and file in means: line = f"{call}({means[file]}{rest}"
        found.append((who, line))
    return found
def starts(text):
    """How many programs it turns into until it begins, one after the other, such as `env` and then the real one. Looked at with an empty call."""
    lines = straight(text); return sum(who == lines[0][0] and line.startswith("execve(") and line.endswith("= 0") for who, line in lines)
def seen(text, here, names, before):
    """`before`: what `starts` says. What the thread that gives the answers has asked the system: {(the words, the question's name): (how often, one of them)}, and whether it gave an answer. The call runs several times. A machine like Java's asks a lot of its own when something is used
    for the first time, and sometimes later. So a question counts as often as it was asked each time but the first one, and only those that no machine asks by itself (`asked`) count as soon as they're there once."""
    lines = straight(text); begun = [at for at, (who, line) in enumerate(lines) if who == lines[0][0] and line.startswith("execve(") and line.endswith("= 0")][:before]; lines = lines[begun[-1] + 1 if begun else 0:]  # how it's started itself says nothing
    ends = [(at, one[1]) for at, (_, line) in enumerate(lines) if (one := re.match(r'writev?\(1, [^"]{0,20}"(.*?)=-?\d+(?:\\n|")', line))]
    who = lines[ends[0][0]][0] if ends else next((who for who, line in reversed(lines) if line.startswith("exit_group")), None); other = next((at for at, (one, line) in enumerate(lines) if one == who and line.startswith("execve(") and line.endswith("= 0")), len(lines)); found = {}  # what comes behind `other` is another program's
    cuts = [0, *[at + 1 for at, _ in ends if at < other]]; rounds = []
    for a, b in zip(cuts, cuts[1:] or [other]):  # if it gives an answer at least once, what comes behind the last one doesn't count: a second time may fail, such as making the same file again
        here_ = collections.Counter(); rounds.append(here_)
        for one, line in lines[a:b - bool(ends)]:  # the last line is the answer itself
            if one == who and (got := asked(line, here, names)): key = got[0], line.split("(")[0]; here_[key] += 1; found.setdefault(key, [got[1], re.sub(r"0x[0-9a-f]+|\d+", "N", line)[:160]])
    later = rounds[1:]; many = {key: max(one[key] for one in rounds) if is_sure else min([one[key] for one in later] or [0]) for key, (is_sure, _) in found.items()}
    if said := next((said for _, said in ends[:1] if said), None): many["prints", "answer"] = 1; found["prints", "answer"] = (True, f"it comes out with the answer: {said}")
    if other < len(lines): many["programs", "execve"] = 99; found["programs", "execve"] = (True, "it turns into another program")
    if many.get(("folder", "getcwd")) and any(n and "files" in words.split() for (words, _), n in many.items()): many["folder", "getcwd"] = 0  # `files` covers finding them from the current folder
    return {key: (n, found[key][1]) for key, n in many.items() if n}, bool(ends) or other < len(lines)


class Calls:
    """Some calls in one program. It's built, each has run, and now `holds` can be asked."""
    def __init__(self, language, calls, top):
        self.language, self.top, self.handed = language, top, {i + 1: one for i, one in enumerate(calls) if not isinstance(one, str)}; self.calls = ["", *(one if isinstance(one, str) else f"{one[0] or 'before it'}: {one[1]} | {one[2]}" for one in calls)]; self.many = len(self.calls)
        self.twins = {i: self.many + at for at, i in enumerate(self.handed)}; self.handed.update({twin: (*self.handed[i][:2], "") for i, twin in self.twins.items()}); self.calls += [f"{self.calls[i]} (without the call)" for i in self.twins]; file, text = language.LIBRARY_FILE; nothing = language.BLOCKS["nothing"]; file += language.ENDING
        if not shutil.which("strace"): raise base.Wrong("nobody can see what the library asks the system for without `strace`")
        self.parts = {f"asked{i}": (f"{'hands' if i in self.handed else 'asked'}{i}", file) for i in range(len(self.calls))}; self.real = {}
        def written():
            """Each call stands in two functions: the line of one says 1, and as soon as somebody knows the real number, that's in the line of the other one (`told`). A wrong number in `holds` is an `ok` for the first or a mistake in the second."""
            def ask(i, call, name, number):
                text, hands = language.LIBRARY_ASKED, ""
                if i in self.handed: takes, what, call = self.handed[i]; text, hands = language.library_handed(text, takes, what)
                return (text + hands * (name == "asked")).replace("asked@i@", f"{name}{i}").replace("hands@i@", f"hands{i}").replace("gives 1", f"gives {number}").replace("@call@", call or nothing)
            return language.project(top, language.cases({file: text.replace("@functions@", "".join(ask(i, call, "asked", 1) + ask(i, call, "told", self.real.get(i, 1)) for i, call in enumerate(self.calls)))}, self.parts))
        self.what = written(); why = getattr(language, "build_strict", language.build)(top)
        if why: raise base.Wrong(f"a call of the library doesn't compile: {why[:3000]}")
        for i in [*range(len(self.calls)), "again0", "again1"]: self.script(f"{top}/here/{i}"); self.script(f"{top}/here/{i}/other")  # before anybody starts anything
        self.before = None; self.ran("asked0", "0"); self.before = starts(open(f"{top}/here/0.trace", errors="replace").read())
        with concurrent.futures.ThreadPoolExecutor(4) as pool: ran = list(pool.map(self.ran, self.parts, [str(i) for i in range(len(self.parts))]))
        usual = collections.Counter()  # the most that an empty call ever asks
        for found, *_ in [ran[0], *[self.ran("asked0", f"again{n}") for n in range(2)]]: usual |= collections.Counter({key: n for key, (n, _) in found.items()})
        if ran[0][1] != {1}: raise base.Wrong(f"the empty call gives {ran[0][1]}, and not 1")
        def beyond(i): twin = ran[self.twins[i]][0] if i in self.twins else {}; return {(words, line) for (words, name), (n, line) in ran[i][0].items() if n > max(usual[words, name], twin.get((words, name), (0,))[0])}
        self.runs = [(beyond(i), *ran[i][1:]) for i in range(self.many)]
        self.real = {i: [*values][0] for i, (found, values, _) in enumerate(self.runs) if len(values) == 1 and not any(words == "any word" or "random" in words for words, _ in found)}; self.what = written()
    def script(self, folder): os.makedirs(folder, exist_ok=True); base.write(folder, {"kit.sh": "#!/bin/sh\nexit 0\n"}); os.chmod(folder + "/kit.sh", 0o755)
    def ran(self, part, name):
        """What it asks for, the words that fit to what makes a difference for its number, all its numbers, and how it ended."""
        here = f"{self.top}/here/{name}"; command = [*self.language.command(self.top), part, "0"]; usual = {"KIT": "a", "TZ": "Asia/Tokyo", "PWD": here, "TMPDIR": here}; call = self.calls[int(part[5:])]
        def anew():
            """All files as they were. `kit.sh` only if it's gone: whoever starts it while somebody writes it gets nothing."""
            for one in here, here + "/other": os.makedirs(one, exist_ok=True); base.write(one, {"kit.txt": "abc"}); os.path.exists(one + "/kit.sh") or self.script(one)
        anew(); number, out, err = base.call(["strace", "-f", "-qq", "-s", "200", "-o", here + ".trace", "-e", "signal=none", "-e", "trace=" + ",".join("?" + one for one in NAMES), *command, "0", "0", "0"], 90, cwd=here, env=usual, input=b"b\n" * 9)
        if number is None: raise base.Wrong(f"`{call}` never ends")
        found, is_back = seen(open(here + ".trace", errors="replace").read(), here, re.findall(r'"([^"]*)"', call), self.before)
        if not is_back and 0 <= number < 128 and not err.strip(): found["exit", ""] = 1, "it ends the program"  # whoever says something about it has met an error that nobody caught
        def value(cwd=here, before=(), **more): anew(); got = [int(one[1:]) for one in base.call([*before, *command], 60, cwd=cwd, env={**usual, **more}, input=b"b\n")[1].splitlines() if re.fullmatch(r"=-?\d+", one)]; return got[0] if got else None
        first = value(); time.sleep(1.05); later = value(); values = {first, later}
        if first != later: found["any word", ""] = 1, f"it gives {first}, and a second later {later}"
        else:
            for words, what, world in ("environment clock user folder files random", "with other variables around it", {"KIT": "abc", "TZ": "America/New_York", "LANG": "C", "HOME": here}), ("folder environment files random", "in another folder", {"cwd": here + "/other", "PWD": here + "/other"}), ("computer random", "with only one processor", {"before": ["taskset", "-c", str(min(os.sched_getaffinity(0)))]}):
                got = value(**world); values.add(got)
                if got != first and value() == first and value(**world) == got: found[words, what] = 1, f"it gives {first}, and {what} {got}"
        return found, values - {None}, number
    def tally(self, holds=None, cache=None):
        answers = judge.ask(self.top, self.what, cache or self.top + "/cache", holds); wrong = {f"the answer as a whole: {why[:200]}": why for why in answers.faults}; known, numbers, shows, asks, quiet, accused, open_, more_ = 0, 0, 0, 0, 0, 0, {}, {}; fine = getattr(self.language, "LIBRARY_FINE", {})
        for i, (call, (found, values, _)) in enumerate(zip(self.calls, self.runs)):
            real = {(words, line) for words, line in found if not {*words.split()} & {*fine.get(call, "").split()}}; same = not re.search(r"\bn\b", call)  # then it's the same whatever `n` is
            def judged(name, number, values):
                examples = {each["at"]: ({}, None) if i in self.handed else judge.numbers_of(each["at"], lambda name: f"{-2**31}..{2**31}" if name == "n" else None) for each_ in answers.about(name) for each in each_.get("types", []) if each["verdict"] == "mistake"}
                return judge.judge(answers, name, ["uses", ("gives", f"{number}")], [(value, False) for value in sorted(values)] or [(None, False)], {at: why or (sorted(values) or None if i not in self.handed and (same or not given.get("n")) else None) for at, (given, why) in examples.items()}, unsure_if=True)
            one = judged(f"asked{i}", 1, values); two = judged(f"told{i}", self.real[i], {self.real[i]}) if i in self.real else None; bad = [*dict.fromkeys([why for _, why in one.wrong + (two.wrong if two else [])])]; shows += bool(i and (real or values != {1})); asks += any("(" in line for _, line in real); numbers += bool(i and two and two.is_known())
            for each in answers.about(f"asked{i}") if i else []:
                needs = {*each["needs"]}; more = needs | ({"prints", "files", "keyboard", "network", "terminal"} if "open" in needs else set()) | ({"waits"} if "network" in needs else set())
                if each["open"] is not None: open_[call] = str(each["open"])[:100]; continue
                known += 1; said = {*needs} - {word for words, _ in found for word in words.split()} - {"any word"}; quiet += not real; accused += bool(said) and not real; more_.update({call: " ".join(sorted(said))} if said and not any(words == "any word" for words, _ in found) else {}); bad += [f"it says that it needs {sorted(needs) or 'nothing'}, and a run shows {' or '.join(words.split())}: {line}" for words, line in sorted(real) if not ({*words.split()} & more if words != "any word" else needs)][:2]
            if bad: wrong[call] = "; ".join(bad)
        return {"calls": self.many - 1, "known": known, "numbers": numbers, "shows": shows, "asks": asks, "quiet": quiet, "accused": accused, "open": open_, "more": more_, "wrong": wrong}


TOGETHER = 20
class Part(base.Part):
    name = "library"
    def units(self): many = -(-len(self.language.LIBRARY) // TOGETHER); return [f"{i}" for i in range(min(many, self.sizes["calls"]))]
    def make(self, unit, top, say=None): all_ = base.dice(self.seed, "library").sample([*self.language.LIBRARY], len(self.language.LIBRARY)); return Calls(self.language, all_[int(unit) * TOGETHER:(int(unit) + 1) * TOGETHER], top)
    def mark(self, tally, is_small=False):
        mark = judge.Mark("the library as it is", is_small); mark.wrong = [f"`{call}`: {why}" for call, why in sorted(tally["wrong"].items())]; mark.lines = [f"nobody knows what it needs: `{call}`: {why}" for call, why in sorted(tally["open"].items())]
        mark.lines += [f"it says more than a run shows: `{call}` needs {words}" for call, words in sorted(tally["more"].items())]
        mark.rests = [f"{tally['calls']} calls of the library ran under `strace`: {tally['asks']} ask the system for something, {tally['shows']} do that or give another number than the line says, {len(tally['open'])} are open, and for {tally['numbers']} `holds` knows the exact number that came out"]
        mark.least("calls", tally["calls"], len(self.language.LIBRARY)); mark.least("of them show something", tally["shows"], 30); mark.least("of them ask the system for something", tally["asks"], 20); mark.share("calls known", tally["known"], tally["calls"], 50, 30); mark.most("calls that need more than a run shows", len(tally["more"]), tally["calls"], 25); mark.most("of those where a run shows nothing accused of something", tally["accused"], tally["quiet"], 75); mark.got.append(f"{tally['numbers']} numbers known"); return mark
