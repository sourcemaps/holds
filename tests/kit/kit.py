"""The test kit for all languages: does the handler for a language ever say that something is fine that isn't?   See README.md.
usage: kit.py LANGUAGE [seed=N]                      a few minutes: is anything wrong at first sight?
       kit.py LANGUAGE long into=FOLDER [minutes=N] [workers=N]  works on a long run: takes what nobody has taken yet, with 4 workers for 4 minutes if you say nothing. Start it again until nothing is left, and more of them side by side if the machine has room
       kit.py LANGUAGE judge=FOLDER                  puts all of a long run together. Only this one can say PASSED
And for looking closer: [long] only=PART,PART [unit=NAME,NAME] [why=1], and the sizes: rounds many sums numbers programs hooks steps stories torn      The parts: self cases serve torn eight everyday hooks numbers ways dice
It ends with 0: passed, or nothing wrong in anything else, 1: `holds` is wrong somewhere, 2: the kit or the language's file is, or the long run isn't whole, 3: nothing wrong, but too little tested or decided to say that it has passed."""
import concurrent.futures, importlib, os, random, signal, subprocess, sys, time
sys.path[:0] = [os.path.dirname(os.path.abspath(__file__)), os.path.dirname(os.path.abspath(__file__)) + "/lang"]
import base, own, parts

# How much of each part: in a short run, and in a long one
SIZES = {"steps": (5, 100), "stories": (1, 6), "torn": (24, 200), "hooks": (8, 10**6), "rounds": (1, 40), "many": (60, 60), "sums": (1, 30), "numbers": (40, 40), "programs": (1, 0)}


def main():
    if len(sys.argv) < 2 or sys.argv[1].startswith("-"): sys.exit(__doc__)
    name, is_long = sys.argv[1], "long" in sys.argv; flags = dict(one.split("=", 1) for one in sys.argv[2:] if "=" in one); only, unit, into, judges, is_why = [flags.pop(one, None) for one in ("only", "unit", "into", "judge", "why")]; minutes, workers = float(flags.pop("minutes", 4)), int(flags.pop("workers", 4)); begun = time.monotonic(); os.environ.pop("NOBODY_HAS_THIS", None)
    if strange := [one for one in sys.argv[2:] if one != "long" and "=" not in one] + [one for one in flags if one not in SIZES and one != "seed"]: sys.exit(f"nobody knows {', '.join(strange)}\n{__doc__}")
    def say(text): print(text, flush=True)
    try:
        if (into or judges) and (only or unit or [one for one in flags if one != "seed"]): raise base.Wrong("a long run that counts has everything in it, so it takes no other sizes or parts")
        if is_long and not into and not only: raise base.Wrong("a whole long run goes into a folder, in parts: say `into=FOLDER`")
        if judges and "seed" not in flags: flags["seed"] = parts.seed_of(judges)
        if into and "seed" not in flags: flags["seed"] = parts.seed_of(into, random.randrange(10**6))
        seed = int(flags.pop("seed", random.randrange(10**6))); is_long |= bool(judges)
        language = importlib.import_module(name); base.is_whole(language); short = getattr(language, "SHORT", {}); sizes = {one: int(flags[one]) if one in flags else both[1] if is_long else short.get(one, both[0]) for one, both in SIZES.items()}
        if strange := [one for one in (only or "").split(",") if one and one not in own.EVERY]: raise base.Wrong(f"there's no part {', '.join(strange)}")
        all_ = {one: make(language, name, seed, sizes) for one, make in own.EVERY.items() if (one in only.split(",") if only else is_long or one != "self")}; say(f"{name}, seed {seed}, {'long' if is_long else 'short'}, {base.HOLDS[0]}")
        if into or judges: folder = parts.Folder(into or judges, parts.about(language, name, seed, sizes), [(one, part.units()) for one, part in all_.items()])
        if into:
            if workers > 1: several(workers, folder, [name, "long", f"into={into}", f"minutes={minutes}", f"seed={seed}", "workers=1"])
            else: work(folder, all_, minutes * 60 + begun, say)
            if workers > 1 or "KIT_ONE_OF" not in os.environ: left = folder.left(); say(f"{len(left)} of {len(folder.all)} units left, such as {', '.join(left[:3])}" if left else f"nothing is left. Now: kit.py {name} judge={folder.path}")
            sys.exit(0)
        if judges: tallies, took = folder.tallies(); say(f"{len(folder.all)} units took {sum(took.values()):.0f} s in all: {', '.join(f'{one} {seconds:.0f}' for one, seconds in took.items())}")
        marks = []
        with base.folder() as top, concurrent.futures.ThreadPoolExecutor(1 if is_long else 4) as pool:
            for one, part in all_.items():
                if judges: mark = part.mark(tallies[one])
                else: units = [each for each in part.units() if not unit or each in unit.split(",")]; mark = part.mark(base.merged([*pool.map(lambda both: done(part, both[1], f"{top}/{one}/{both[0]}", say), enumerate(units))]))
                marks.append(mark); [say(f"WRONG {why[:4000]}") for why in mark.wrong]; [say(f"    {line}") for line in mark.lines]; [say(f"    {what}: {n}") for what, n in getattr(mark, "why", []) if is_why]; say(f"-- {mark.text()}" + f" ({time.monotonic() - begun:.0f} s)" * (not judges))
    except base.Wrong as why: say(f"THE KIT IS WRONG, or {name}.py: {why}" if not judges else f"NOT PASSED: {why}"); sys.exit(2)
    results = [mark.result() for mark in marks]; say(f"\n{name}, seed {seed}\n" + "\n".join("  " + mark.text() for mark in marks))
    if "WRONG" in results: say("NOT PASSED: `holds` is wrong"); sys.exit(1)
    if judges and {*results} == {"fine"} and len(marks) == len(own.EVERY): say("PASSED"); sys.exit(0)
    if judges: say("NOT PASSED: nothing wrong, but too little tested or decided"); sys.exit(3)
    say("Nothing wrong so far. Only a whole long run can say PASSED"); sys.exit(3 if "BLIND" in results else 0)


def done(part, unit, top, say):
    """One unit, from nothing to its tally."""
    try: return part.make(unit, top, say).tally()
    finally: base.gone(top)


def tried(part, unit, top):
    """If the kit itself is wrong there, that's what gets written down, and whoever judges says so."""
    try: return done(part, unit, top, lambda text: None)
    except base.Wrong as why: return {"bad": str(why)}


def several(workers, folder, args):
    """Each worker is a process of its own. Whoever stops this one stops them as well, and then they leave their units to the next one."""
    folder.begin(); all_ = []
    def stop(*_): sys.exit(143)
    for one in signal.SIGTERM, signal.SIGINT, signal.SIGHUP: signal.signal(one, stop)
    try:
        for _ in range(workers): all_.append(subprocess.Popen([sys.executable, os.path.abspath(__file__), *args], env={**os.environ, "KIT_ONE_OF": "1"}, start_new_session=True))
        bad = [one.returncode for one in all_ if one.wait()]
    finally: [one.terminate() for one in all_ if one.poll() is None]; [one.wait() for one in all_]
    if bad: raise base.Wrong(f"{len(bad)} of {workers} workers ended with {bad}")


def work(folder, all_, end, say):
    """Does one unit after the other. Whoever gets stopped in the middle leaves its unit to the next one."""
    folder.begin(); longest = 0; top = None
    def stop(*_):
        folder.give_back()
        if os.getpid() != os.getpgrp(): sys.exit(143)
        # A worker of `several` has a group of its own. What runs in there would go on for minutes, such as a whole self-test, so it ends here
        signal.signal(signal.SIGTERM, signal.SIG_IGN); os.killpg(0, signal.SIGTERM); time.sleep(.5); top and base.gone(top); os.killpg(0, signal.SIGKILL)
    for one in signal.SIGTERM, signal.SIGINT, signal.SIGHUP: signal.signal(one, stop)
    try:
        with base.folder() as top:
            while time.monotonic() + longest / 2 < end and (got := folder.take()):
                here = time.monotonic(); part, unit = got; tally = tried(all_[part], unit, f"{top}/unit"); took = time.monotonic() - here; longest = max(longest, took); folder.put(part, unit, tally, took); say(f"{part} {unit}: {took:.0f} s" + f", {len(tally.get('wrong', []))} WRONG" * bool(tally.get("wrong")) + f", THE KIT IS WRONG: {str(tally.get('bad'))[:600]}" * ("bad" in tally))
    finally: folder.give_back()


if __name__ == "__main__": main()
