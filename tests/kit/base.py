"""What all parts of the kit share: running programs, and a folder for one run that goes away at the end."""
import contextlib, functools, glob, hashlib, os, random, shutil, signal, subprocess, tempfile, time
HERE = os.path.dirname(os.path.abspath(__file__)); ROOT = os.path.dirname(os.path.dirname(HERE))
HOLDS = [os.path.abspath(os.environ.get("HOLDS", ROOT + "/dist/holds"))]
BUILDS = ("Cargo.toml", "pom.xml", "build.gradle", "build.gradle.kts", "Makefile", "CMakeLists.txt", "compile_commands.json", "*.fsproj", "*.csproj", "*.sln", "go.mod", "build.zig", "package.json", "tsconfig.json", "pyproject.toml")


class Wrong(Exception):
    """The kit or a language's file is wrong, not `holds`. That's no verdict about `holds` at all."""


def folder():
    """What a run has left that was killed goes with the next one."""
    top = tempfile.gettempdir(); above = [top] + [top.rsplit("/", many)[0] or "/" for many in range(1, top.count("/") + 1)]
    for one in above:  # `holds` looks for a project from a file upwards
        for build in BUILDS:
            if glob.glob(f"{one}/{build}"): raise Wrong(f"the folder for everything that's made ({top}) lies in a project ({glob.glob(f'{one}/{build}')[0]}), and `holds` would read that as well. TMPDIR says where it is")
    for old in glob.glob(f"{top}/holds-kit-*"):
        whose = old.split("-kit-")[1].split("-")[0]
        with contextlib.suppress(OSError):
            if whose.isdigit() and not os.path.exists(f"/proc/{whose}") and time.time() - os.stat(old).st_mtime > 3600: shutil.rmtree(old, ignore_errors=True)
    return tempfile.TemporaryDirectory(prefix=f"holds-kit-{os.getpid()}-", ignore_cleanup_errors=True) if "KEEP" not in os.environ else contextlib.nullcontext(tempfile.mkdtemp(prefix="holds-kept-"))


def gone(top):
    if "KEEP" not in os.environ: shutil.rmtree(top, ignore_errors=True)


def dice(seed, *what):
    """What's random for one round of one part. It doesn't depend on what else runs, so the same number always gives the same programs."""
    return random.Random("/".join(map(str, (seed, *what))))


@functools.cache
def made(what): return what()
def text_of(what):
    """What a file says. It may be a function that makes it, such as a library that has to be compiled first."""
    return made(what) if callable(what) else what
def write(top, files):
    for name, text in files.items():
        text = text_of(text); path = f"{top}/{name}"; os.makedirs(os.path.dirname(path), exist_ok=True)
        if text is None: os.remove(path)
        elif isinstance(text, bytes): open(path, "wb").write(text)
        else: open(path, "w").write(text)


def built_with(top):
    """`built_with.txt` in a case says what the compiler gets besides, such as `-DNDEBUG`: then the run shows what only that build has. `holds` doesn't read such a file, so it has to think of that build by itself."""
    return next((open(one).read().split() for one in (top + "/built_with.txt", top + "/src/built_with.txt") if os.path.exists(one)), [])


def call(command, seconds=120, **more):
    """Runs a program. If it takes too long, it goes with everything that it has started, its number is None, and what it has said so far still counts."""
    given = more.pop("input", None); more["env"] = {**os.environ, **more.get("env", {})}
    if given is not None: more["stdin"] = subprocess.PIPE
    ran = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE, process_group=0, **{"stdin": subprocess.DEVNULL, **more}); is_late = False
    def stop():
        with contextlib.suppress(ProcessLookupError): os.killpg(ran.pid, signal.SIGKILL)
    try: out, err = ran.communicate(given, seconds)
    except subprocess.TimeoutExpired: is_late = True; stop(); out, err = ran.communicate()
    except BaseException: stop(); raise
    return None if is_late else ran.returncode, out.decode(errors="replace"), err.decode(errors="replace")


LEFT = {"__pycache__", "target", "bin", "obj", "build", ".zig-cache", "node_modules"}  # what somebody has built there says nothing about it
def mark_of(paths):
    """What these files and folders say, as one short text. Whoever puts results together has to know that they're about the same thing."""
    found = hashlib.sha256()
    for path in paths:
        for one in [path] if os.path.isfile(path) else sorted(f"{at}/{name}" for at, _, all_ in os.walk(path) for name in all_ if not LEFT & {*os.path.relpath(at, path).split("/")}): found.update(f"{os.path.relpath(one, ROOT)}\0".encode() + hashlib.sha256(open(one, "rb").read()).digest())
    return found.hexdigest()[:16]


def merged(all_):
    """Several tallies as one: numbers and lists get added up, and what's in there goes the same way. Of two texts for the same thing, the first one stays."""
    found = {}
    for one in all_:
        for key, value in one.items(): old = found.get(key); found[key] = merged([value]) if old is None and isinstance(value, dict) else value if old is None else merged([old, value]) if isinstance(value, dict) else old if isinstance(value, str) else old + value
    return found


class Part:
    """One part of the kit. Its work falls into units that don't depend on each other, so they can run at any time and side by side, and each one gives a tally: plain counts and texts that go into a file.
    Only `mark` makes a verdict of them, and only if all of them are there."""
    name = ""
    def __init__(self, language, name, seed, sizes): self.language, self.whose, self.seed, self.sizes = language, name, seed, sizes
    def units(self):
        """The names of all units."""
    def make(self, unit, top, say=lambda text: None):
        """Builds what the unit needs, and lets it run. What comes back has `tally(holds, cache)`: it asks, compares and counts. The kit's own test does that with many false ones."""
    def mark(self, tally, is_small=False):
        """The verdict about all tallies together."""


# What a language's file has to have. `README.md` says more about each
HAS = {"ENDING": "the ending of its files", "MAIN": "the file with the program", "project": "writes a project", "build": "compiles it", "compiles": "compiles some files without a program around them", "command": "how it's run", "cases": "makes a program of the cases", "BLOCKS": "the pieces of a program", "KINDS": "what lies in a room", "ROOMS": "what a room is",
    "HOLDERS": "what has a room in it", "WAITS": "how one waits", "ALLOWED": "the words that waiting needs", "NUMBERS": "how sums are written", "HOOKS": "what can be installed for the whole program", "HOOK_FILES": "the two files around that", "HOOK_ASKED": "a function that calls a library function",
    "library_handed": "a library call in a function that gets something handed, and its caller", "HOOK_TRIES": "a function that installs and then calls that one", "EFFECTS": "what's installed does one of these", "BROKEN": "text that doesn't compile", "PROJECT": "a small project", "EDITS": "its edits", "EVERYDAY": "folders with everyday code", "MISSING": "a line that needs something that isn't there", "LIBRARY": "calls of the library", "LIBRARY_FILE": "the file around them", "LIBRARY_ASKED": "a function with one of them", "CANT": "what can't happen, and why"}
BLOCKS = "comment nothing types param between function asked calls name do first kept still table either hold in keep hand act library room value give if loop between_all entry program holder new put get copy into use meet wait put_in"
NUMBERS = "let back comment function takes asks entry lines program call add sub mul"
def is_whole(language):
    """Says what a language's file lacks, instead of breaking down over it somewhere."""
    lacks = [f"{one} ({what})" for one, what in HAS.items() if not hasattr(language, one)]
    if not lacks:
        there = {*language.BLOCKS, *(key for all_ in (language.KINDS, language.ROOMS, language.WAITS, language.HOLDERS) for one in all_.values() for key in one)}
        lacks += [f"the block `{one}`" for one in (one.replace("_", " ") for one in BLOCKS.split()) if one not in there] + [f"`{one}` in NUMBERS" for one in NUMBERS.split() if one not in language.NUMBERS]
    if lacks: raise Wrong(f"it doesn't have {', '.join(lacks)}")
    for part, all_ in (("OTHER", getattr(language, "OTHER", {})),):
        if bad := [one for one, what in all_.items() if not isinstance(what, tuple)]: raise Wrong(f"{part}[{bad[0]!r}] has to be a tuple with the other answer in it")
