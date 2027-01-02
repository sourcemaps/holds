# python3 tests/ended.py HOLDS STEPS SEED [c|rust|java|dotnet]..: ends `holds check` at random moments and in random ways, with the real compilers, or stops reading what `serve` says. Nothing that it has started may go
# on after that, and the next check with the same cache has to say the same as one with an empty cache. If only the process that does the work ends, the check has to get to its end.
import json, os, random, shutil, signal, subprocess, sys, tempfile, time
HOLDS, STEPS, SEED = os.path.abspath(sys.argv[1]), int(sys.argv[2]), int(sys.argv[3])
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
def read(path):
    try: return open(path, "rb").read()
    except OSError: return b""
def about(id):
    """The process above it, its session, and whether it still runs."""
    text = read(f"/proc/{id}/stat").rpartition(b")")[2].split()
    return (int(text[1]), int(text[3]), text[0] not in (b"Z", b"X")) if text else (0, 0, False)
def all_of(session):
    """Everything in this session, wherever it hangs by now."""
    found = []
    for id in filter(str.isdigit, os.listdir("/proc")):
        if about(id)[1:] != (session, True): continue
        found.append((int(id), read(f"/proc/{id}/cmdline").replace(b"\0", b" ").decode(errors="replace")[:150]))
    return found
def start(folder, cache, *what):
    return subprocess.Popen([HOLDS, *(what or ["check", "--json"]), "."], cwd=folder, env={**os.environ, "HOLDS_CACHE": cache}, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, start_new_session=True)
def said(child, cache): return sorted(line.replace(cache, "CACHE") for line in (child.communicate(timeout=600)[0] or b"").decode().splitlines())
# With `nohup`, or behind a `&`, nobody would listen to these
signal.signal(signal.SIGHUP, signal.SIG_DFL); signal.signal(signal.SIGINT, signal.default_int_handler)
wrong = 0
for language in sys.argv[4:] or ["c", "rust", "java", "dotnet"]:
    dice, seen = random.Random(f"{SEED} {language}"), {"left": 0, "already over": 0}
    for step in range(STEPS):
        name = dice.choice(sorted(os.listdir(f"{HERE}/examples/{language}"))); top = tempfile.mkdtemp(prefix="holds-ended-")
        folder, caches = f"{top}/project", [f"{top}/one", f"{top}/two"]
        shutil.copytree(f"{HERE}/examples/{language}/{name}", folder, ignore=shutil.ignore_patterns("target", "bin", "obj", "build"))
        begun = time.time(); right = said(start(folder, caches[0]), caches[0]); takes = time.time() - begun
        way = dice.choice(["killed", "ended", "closed", "stopped by hand", "only the one that works", "nobody reads"])
        child = start(folder, caches[1], *["serve"][:way == "nobody reads"]); until = time.time() + takes
        # Mostly while a compiler runs, as that's what this is about
        if dice.random() < 0.3: time.sleep(dice.random() * takes)
        else:
            while len(all_of(child.pid)) < 3 and child.poll() is None and time.time() < until: time.sleep(0.01)
            time.sleep(dice.random() * takes / 5)
        before = all_of(child.pid)
        works = [id for id, _ in before if about(id)[0] == child.pid]
        # They get held, or one that goes on could come to its end before anybody looks
        compilers = [id for id, _ in before if id != child.pid and id not in works]
        for id in compilers if child.poll() is None else []:
            try: os.kill(id, signal.SIGSTOP)
            except ProcessLookupError: pass
        if child.poll() is not None: seen["already over"] += 1
        elif way == "nobody reads": child.stdout.close(); child.stdout = None
        elif way == "stopped by hand": os.killpg(child.pid, signal.SIGINT)
        elif way != "only the one that works": os.kill(child.pid, {"killed": signal.SIGKILL, "ended": signal.SIGTERM, "closed": signal.SIGHUP}[way])
        elif works: os.kill(works[0], signal.SIGKILL)
        if way == "nobody reads":
            try: child.wait(30)
            except subprocess.TimeoutExpired: child.kill()
        answers = said(child, caches[1]); seen["left"] += len(compilers) > 0; seen[way] = seen.get(way, 0) + 1
        until = time.time() + 5
        while (left := all_of(child.pid)) and time.time() < until: time.sleep(0.05)
        if left:
            wrong += 1; print(f"{language}, seed {SEED}, step {step}: {name}, {way}: these go on: {left}", flush=True)
            for id, _ in left: os.kill(id, signal.SIGKILL)
        if way != "only the one that works": answers = said(start(folder, caches[1]), caches[1])
        # Whoever was in work when it broke down gets told so, and that's how it should be
        if way == "only the one that works":
            hurt = {(one["file"], one["function"]) for one in map(json.loads, answers) if "broke down" in json.dumps(one)}; seen["broke down"] = seen.get("broke down", 0) + len(hurt)
            answers, right = ([line for line in all if (json.loads(line)["file"], json.loads(line)["function"]) not in hurt] for all in (answers, right))
        if answers != right:
            wrong += 1; print(f"{language}, seed {SEED}, step {step}: {name}, {way}: other answers\n    " + "\n    ".join(f"{one}"[:300] for one in sorted(set(answers) ^ set(right))[:6]), flush=True)
        shutil.rmtree(top, ignore_errors=True)
    print(f"{language}, seed {SEED}: {STEPS} steps, in {seen.pop('left')} of them a compiler ran just then, {json.dumps(seen)}, {wrong} WRONG", flush=True); wrong = 0
